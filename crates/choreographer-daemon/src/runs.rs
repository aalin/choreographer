//! Work on assignments: preparing a worktree, running the worker and saving the result.

use crate::agent::Role;
use crate::config::ProjectConfig;
use crate::process;
use crate::repository;
use crate::server::Server;
use crate::store::{StoredAssignment, StoredProject};
use crate::supervise::{Context, ERRORS, GRACE, Stop, tail};
use crate::worktree::{self, Merge, Slot};
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, Check, Outcome, Review, RunEnd};
use choreographer_core::protocol::WorkerCall;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// How much of a check's output is kept.
const CHECK_LINES: usize = 60;

/// A longer diff needs a human, because an agent would have to read it all at once.
const MAX_DIFF: usize = 200_000;

/// How often an agent can send work back before the user has to look at it.
const MAX_ROUNDS: usize = 3;

const NEW_ON_MAIN: &str = "The new commits do not fit the integrated work. They were merged into your \
    files, but not committed.";

const OUTDATED: &str = "Your work was approved, but other work was merged in the meantime and yours \
    does not fit it any more. Your changes were applied again on top of the new state.";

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
            // A result counts, even if the process had to be stopped afterwards. Saving it finds
            // out whether it needs a review.
            (_, Some(WorkerCall::SubmitWork { .. }), _) => RunEnd::Submitted,
            (_, Some(WorkerCall::AskQuestion { .. }), _) => RunEnd::Asked,
            (Some(stopped), ..) => stopped,
            (None, None, Ok(end)) => end,
            (None, None, Err(error)) => RunEnd::Failed(error.0),
        };
        if let Err(error) = self.save(job, &mut end, &mut report) {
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

    /// Commits the work, checks it and frees the slot.
    fn save(&self, job: &Job, end: &mut RunEnd, report: &mut Option<WorkerCall>) -> Result<()> {
        let saved = match (&*end, report) {
            (RunEnd::Submitted, Some(WorkerCall::SubmitWork { outcome, summary })) => self
                .freeze(job, outcome, summary)
                .map(|changed| *end = changed),
            _ => Ok(()),
        };
        job.slot().release()?;
        saved
    }

    /// Turns the work into the commit that is reviewed, and returns how the run ended.
    fn freeze(&self, job: &Job, outcome: &mut Outcome, summary: &str) -> Result<RunEnd> {
        let slot = job.slot();
        let title = &job.assignment.shown.title;
        let message = format!(
            "{title}\n\n{summary}\n\nChoreographer-Task: {}",
            job.assignment.task.0
        );
        let base = self.state().store.assignment(job.id())?.base;
        let base = base.ok_or_else(|| Error("the work has no starting point".into()))?;
        // Trust the files more than the report.
        let merges = job.assignment.merges.as_deref();
        let Some(commit) = slot.finish(&base, merges, &message)? else {
            if *outcome == Outcome::Changed {
                *outcome = Outcome::NoChange;
            }
            return Ok(RunEnd::Submitted);
        };
        *outcome = Outcome::Changed;
        let checks = self.check(job)?;
        // What the checks left behind was not made by the worker.
        slot.discard()?;
        let Some(checks) = checks else {
            return Ok(self.stopped(&job.context).unwrap_or(RunEnd::Interrupted));
        };
        self.state().store.set_work(job.id(), &commit, &checks)?;
        let by_agent = self.agent_may_review(job, &base, &commit)?;
        Ok(RunEnd::ForReview { by_agent })
    }

    /// Whether the work can be merged without the user. The planner only suggests it.
    fn agent_may_review(&self, job: &Job, base: &str, commit: &str) -> Result<bool> {
        let path = &job.context.path;
        let files = worktree::changed_files(path, base, commit)?;
        let suggested = {
            let state = self.state();
            let (_, graph) = state.store.graph(job.context.project)?;
            let task = graph.task(job.assignment.task);
            task.is_some_and(|task| task.agent_review)
        };
        Ok(suggested
            && !job.context.config.review.needs_human(&files)
            && worktree::diff(path, base, commit)?.len() <= MAX_DIFF)
    }

    pub(crate) fn run_review(&self, job: &Job) {
        let id = job.id();
        let mut cost = None;
        let reviewed = self.agent_review(job, &mut cost);
        let end = match (self.stopped(&job.context), reviewed) {
            (Some(stopped), _) => stopped,
            (None, Ok(end)) => end,
            (None, Err(error)) => RunEnd::Failed(error.0),
        };
        info!(assignment = id.0, ?end, "review ended");
        if let Err(error) = self.state().end_run(id, &end, None, cost) {
            warn!(%error, assignment = id.0, "could not record the end of a review");
        }
        self.reconcile();
    }

    fn agent_review(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let (id, context) = (job.id(), &job.context);
        let (review, requests) = {
            let state = self.state();
            (state.review(id)?, state.store.agent_requests(id)?)
        };
        let workspace = &context.config.workspace;
        job.slot()
            .show(&review.commit, workspace, job.max_build_output)?;
        let prompt = review_prompt(&job.assignment, &review, &requests);
        let end = self.converse(context, None, &job.slot, &prompt, cost)?;
        let verdict = self.state().runs[&context.owner].verdict.clone();
        let Some(verdict) = verdict else {
            return Ok(end);
        };
        if self.stopped(context).is_none() {
            let store = &mut self.state().store;
            store.agent_review(id, &review.commit, &verdict)?;
        }
        Ok(if verdict.approved {
            RunEnd::Accepted
        } else if requests.len() + 1 >= MAX_ROUNDS {
            RunEnd::Failed(format!(
                "the reviewer still wants changes after {MAX_ROUNDS} rounds:\n{}",
                verdict.comment
            ))
        } else {
            RunEnd::ChangesRequested(verdict.comment)
        })
    }

    /// Runs the project's checks in the slot. Returns nothing if the run was stopped.
    fn check(&self, job: &Job) -> Result<Option<Vec<Check>>> {
        let mut checks = Vec::new();
        for text in &job.context.config.checks.commands {
            self.state().activity(job.id(), format!("$ {text}"));
            let mut command = Command::new("sh");
            let script = format!("exec 2>&1\n{text}");
            command.args(["-c", &script]).current_dir(&job.slot);
            let mut output = VecDeque::new();
            let keep = |line: &str| {
                output.push_back(line.to_owned());
                if output.len() > CHECK_LINES {
                    output.pop_front();
                }
                false
            };
            let status = self.supervise(&job.context, command, "", "checks.log", keep)?;
            let Some(status) = status.filter(|_| self.stopped(&job.context).is_none()) else {
                return Ok(None);
            };
            checks.push(Check {
                command: text.clone(),
                passed: status.success(),
                output: Vec::from(output).join("\n"),
            });
        }
        Ok(Some(checks))
    }

    pub(crate) fn run_merge(&self, job: &Job) {
        let id = job.id();
        let merged = self.merge(job);
        let end = match (merged, self.stopped(&job.context)) {
            // It cannot be taken back any more.
            (Ok(RunEnd::Merged), _) => RunEnd::Merged,
            (_, Some(stopped)) => stopped,
            (Ok(end), None) => end,
            (Err(error), None) => RunEnd::Failed(error.0),
        };
        info!(assignment = id.0, ?end, "merge ended");
        if end == RunEnd::Merged
            && let Err(error) = worktree::delete_work_branch(&job.context.path, id)
        {
            warn!(%error, "could not delete a merged branch");
        }
        if let Err(error) = self.state().end_run(id, &end, None, None) {
            warn!(%error, assignment = id.0, "could not record the end of a merge");
        }
        self.reconcile();
    }

    /// Brings approved work into the integration branch. Safe to repeat after a crash.
    fn merge(&self, job: &Job) -> Result<RunEnd> {
        let (slot, context) = (job.slot(), &job.context);
        let work = &job.assignment;
        let commit = work.commit.as_deref();
        let commit = commit.ok_or_else(|| Error("there is no finished work".into()))?;
        let workspace = &context.config.workspace;
        let tip = slot.show_integration(workspace, job.max_build_output)?;
        if slot.contains(commit)? {
            return Ok(RunEnd::Merged);
        }
        let outdated = if work.merges.as_deref() == Some(commit) {
            NEW_ON_MAIN
        } else {
            OUTDATED
        };
        let message = format!(
            "Merge \"{}\"\n\nChoreographer-Task: {}",
            work.shown.title, work.task.0
        );
        let merged = match slot.merge(commit, &message)? {
            Merge::Commit(merged) => merged,
            Merge::Conflict(files) => {
                return Ok(RunEnd::Outdated(format!(
                    "{outdated}\n\nThese files have conflict markers now: {}\n\nResolve the \
                     conflicts so that both changes keep their purpose. Then check the result \
                     and call submit_work again.",
                    files.join(", ")
                )));
            }
        };
        // Without other work in between, this is what was checked before the review.
        if merged != commit && !context.config.checks.commands.is_empty() {
            self.setup(job)?;
            let Some(checks) = self.check(job)? else {
                return Ok(RunEnd::Interrupted);
            };
            // The reviewer accepted what had already failed.
            let accepted = |check: &Check| {
                (work.checks.iter()).any(|c| !c.passed && c.command == check.command)
            };
            if let Some(check) = checks
                .iter()
                .find(|check| !check.passed && !accepted(check))
            {
                return Ok(RunEnd::Outdated(format!(
                    "{outdated}\n\nThere are no conflicts, but `{}` fails now:\n\n{}\n\nFix \
                     this, and call submit_work again.",
                    check.command, check.output
                )));
            }
        }
        worktree::move_integration(&context.path, &tip, &merged)?;
        Ok(RunEnd::Merged)
    }

    fn work(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let id = job.id();
        let (workspace, limit) = (&job.context.config.workspace, job.max_build_output);
        let commit = job.assignment.commit.as_deref();
        if let Some(commit) = commit.filter(|_| job.assignment.outdated) {
            let merges = job.assignment.merges.as_deref();
            let base = job.slot().replay(id, commit, merges, workspace, limit)?;
            if job.assignment.base.is_none() {
                self.setup(job)?;
            }
            self.state().store.set_base(id, &base)?;
        } else if job.assignment.base.is_some() {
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
            match state.start_merge(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run_merge(&job));
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start a merge");
                    break;
                }
            }
        }
        loop {
            match state.start_next(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || match job.context.role {
                        Role::Reviewer => server.run_review(&job),
                        _ => server.run(&job),
                    });
                }
                Ok(None) => return,
                Err(error) => return warn!(%error, "could not start work"),
            }
        }
    }

    /// Looks for commits that the user made on the main branch.
    pub(crate) fn follow_main(&self) {
        let projects = {
            let state = self.state();
            let projects = state.open_projects().into_iter();
            let projects = projects.filter_map(|id| state.store.project(id).ok());
            projects.collect::<Vec<_>>()
        };
        for project in projects {
            if let Err(error) = self.follow_main_of(&project) {
                warn!(%error, project = project.id.0, "could not look at the main branch");
            }
        }
    }

    fn follow_main_of(&self, project: &StoredProject) -> Result<()> {
        let config = ProjectConfig::load(&project.path)?;
        let main = repository::main_branch(&project.path, config.main_branch.as_deref())?;
        let Some(main) = main else {
            return Ok(());
        };
        let Some(commit) = worktree::new_on_main(&project.path, &main)? else {
            return Ok(());
        };
        self.state().sync(project.id, &main, &commit)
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

fn review_prompt(assignment: &StoredAssignment, review: &Review, requests: &[String]) -> String {
    let shown = &assignment.shown;
    let mut parts = vec![format!("The task: {}", shown.title)];
    parts.push(assignment.description.clone());
    let summary = shown.summary.as_deref().unwrap_or_default();
    parts.push(format!("The worker reports:\n\n{summary}"));
    for request in requests {
        parts.push(format!("An earlier review requested:\n\n{request}"));
    }
    for check in &review.checks {
        let (command, output) = (&check.command, &check.output);
        parts.push(match check.passed {
            true => format!("The check `{command}` passed."),
            false => format!("The check `{command}` failed:\n\n{output}"),
        });
    }
    parts.push(format!("The changes:\n\n{}", review.diff));
    parts.join("\n\n")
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
    let progress = &assignment.shown.progress;
    if !progress.steps.is_empty() {
        let mut text = String::from("The progress that was reported so far:");
        for (index, step) in progress.steps.iter().enumerate() {
            let mark = if index < progress.done { "x" } else { " " };
            text += &format!("\n- [{mark}] {step}");
        }
        if let Some(note) = progress.notes.last() {
            text += &format!("\nThe last note: {}", note.text);
        }
        parts.push(text);
    }
    parts.push(assignment.prompt.clone());
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}
