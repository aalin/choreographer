//! Work on assignments: preparing a worktree, running the worker and saving the result.

use crate::process;
use crate::server::Server;
use crate::store::StoredAssignment;
use crate::supervise::{Context, ERRORS, GRACE, Stop, tail};
use crate::worktree::Slot;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, Outcome, RunEnd};
use choreographer_core::protocol::WorkerCall;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// Everything that the work needs, so that it does not have to ask the shared state.
pub struct Job {
    pub context: Context,
    pub assignment: StoredAssignment,
    pub max_build_output: u64,
    pub slot: PathBuf,
}

impl Job {
    fn id(&self) -> AssignmentId {
        self.assignment.shown.id
    }

    fn slot(&self) -> Slot<'_> {
        Slot {
            project: &self.context.path,
            directory: self.slot.clone(),
        }
    }
}

impl Server {
    pub(crate) fn run(&self, job: &Job) {
        let id = job.id();
        info!(assignment = id.0, run = job.context.run.0, "run started");
        let mut cost = None;
        let worked = self.work(job, &mut cost);
        let stopped = self.stopped(&job.context);
        let mut report = self.state().runs[&job.context.owner].report.clone();
        let mut end = match (stopped, &report, worked) {
            (Some(RunEnd::Cancelled), ..) => RunEnd::Cancelled,
            // A result counts, even if the process had to be stopped afterwards.
            (_, Some(WorkerCall::SubmitWork { .. }), _) => RunEnd::Submitted,
            (_, Some(WorkerCall::AskQuestion { .. }), _) => RunEnd::Asked,
            (Some(stopped), ..) => stopped,
            (None, None, Ok(end)) => end,
            (None, None, Err(error)) => RunEnd::Failed(error.0),
        };
        if let Err(error) = self.save(job, &end, &mut report) {
            end = RunEnd::Failed(format!("The work could not be saved: {error}"));
        }
        info!(
            assignment = id.0,
            run = job.context.run.0,
            ?end,
            "run ended"
        );
        if let Err(error) = self.state().end_run(id, &end, report.as_ref(), cost) {
            warn!(%error, assignment = id.0, "could not record the end of a run");
        }
        self.reconcile();
    }

    /// Commits the work and frees the slot.
    fn save(&self, job: &Job, end: &RunEnd, report: &mut Option<WorkerCall>) -> Result<()> {
        let slot = job.slot();
        if let (RunEnd::Submitted, Some(WorkerCall::SubmitWork { outcome, summary })) =
            (end, report)
        {
            let title = &job.assignment.shown.title;
            let message = format!(
                "{title}\n\n{summary}\n\nChoreographer-Assignment: {}",
                job.id().0
            );
            let base = self.state().store.assignment(job.id())?.base;
            let base = base.ok_or_else(|| Error("the work has no starting point".into()))?;
            // Trust the files more than the report.
            if slot.finish(&base, &message)? {
                *outcome = Outcome::Changed;
            } else if *outcome == Outcome::Changed {
                *outcome = Outcome::NoChange;
            }
        }
        slot.release()
    }

    fn work(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let id = job.id();
        let (workspace, limit) = (&job.context.config.workspace, job.max_build_output);
        if job.assignment.base.is_some() {
            job.slot().resume(id, workspace, limit)?;
        } else {
            let base = job.slot().start(id, workspace, limit)?;
            self.setup(job)?;
            // Only now, so that an interrupted setup starts from the beginning.
            self.state().store.set_base(id, &base)?;
        }
        let prompt = prompt(&job.assignment, &self.state().store.answers(id)?);
        let session = job.assignment.session.as_deref();
        self.converse(&job.context, session, &job.slot, &prompt, cost)
    }

    fn setup(&self, job: &Job) -> Result<()> {
        for text in &job.context.config.workspace.setup {
            self.state().activity(job.id(), format!("$ {text}"));
            let mut command = Command::new("sh");
            command.args(["-c", text]).current_dir(&job.slot);
            let mut last = String::new();
            let show = |line: &str| {
                last = line.to_owned();
                false
            };
            let status = self.supervise(&job.context, command, "", "setup.log", show)?;
            if !status.is_some_and(|status| status.success()) {
                let errors = tail(
                    &self
                        .paths
                        .runs()
                        .join(job.context.run.0.to_string())
                        .join(ERRORS),
                )
                .unwrap_or(last);
                return Err(Error(format!(
                    "The setup command `{text}` failed: {errors}"
                )));
            }
        }
        Ok(())
    }

    /// Brings the runs in line with what the projects want: stops those that have to end, and
    /// starts new ones where there is room. Safe to call at any time.
    pub(crate) fn reconcile(&self) {
        let mut state = self.state();
        match state.runs_to_stop() {
            Ok(processes) => {
                for process in processes {
                    thread::spawn(move || {
                        if let Err(error) = process::stop(&process, GRACE) {
                            warn!(%error, pid = process.pid, "could not stop an agent");
                        }
                    });
                }
            }
            Err(error) => warn!(%error, "could not check which runs have to stop"),
        }
        loop {
            match state.start_planner(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run_planner(&job));
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start a planner");
                    break;
                }
            }
        }
        loop {
            match state.start_next(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run(&job));
                }
                Ok(None) => return,
                Err(error) => return warn!(%error, "could not start work"),
            }
        }
    }

    /// Ends all runs and waits for them. They continue when the daemon runs again.
    pub(crate) fn stop_all(&self) {
        let ids: Vec<_> = {
            let mut state = self.state();
            state.closing = true;
            state.runs.keys().copied().collect()
        };
        ids.into_iter()
            .for_each(|id| self.stop(id, Stop::Interrupt));
        let deadline = Instant::now() + GRACE * 3;
        while !self.state().runs.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// What the agent reads. A new session needs everything that is known about the task.
fn prompt(assignment: &StoredAssignment, answers: &[(String, String)]) -> String {
    if assignment.session.is_some() {
        return assignment.prompt.clone();
    }
    let mut parts = vec![
        assignment.shown.title.clone(),
        assignment.description.clone(),
    ];
    for (question, answer) in answers {
        parts.push(format!("Earlier question: {question}\nAnswer: {answer}"));
    }
    parts.push(assignment.prompt.clone());
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}
