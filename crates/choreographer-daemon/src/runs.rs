//! Running assignments: choosing them, supervising the agent and saving the result.

use crate::agent::{self, AgentEvent, Launch};
use crate::config::{Claude, ProjectConfig};
use crate::process::{self, Process};
use crate::server::Server;
use crate::store::{RunId, StoredAssignment};
use crate::worktree::Slot;
use crate::{Error, Result};
use choreographer_client::Paths;
use choreographer_core::assignment::{AssignmentId, Outcome, RunEnd};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{Event, WorkerCall};
use serde_json::json;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{info, warn};

pub const OUTPUT: &str = "output.jsonl";
const ERRORS: &str = "errors.log";
/// How long an agent may take to end its turn after it was interrupted.
const GRACE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_secs(1);
const FAMILY_INTERVAL: Duration = Duration::from_secs(5);

/// A run that has not ended yet.
pub struct Active {
    pub run: RunId,
    pub project: ProjectId,
    pub slot: usize,
    /// Proves that a call comes from this run's agent.
    pub token: String,
    pub process: Option<Process>,
    pub stop: Option<Stop>,
    /// The process is being stopped already.
    pub stopping: bool,
    pub report: Option<WorkerCall>,
}

/// Why a run has to end early.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// It continues later.
    Interrupt,
    Cancel,
    Limit(String),
}

/// Everything a run needs, so that it does not have to ask the shared state.
pub struct Job {
    pub run: RunId,
    pub assignment: StoredAssignment,
    pub project: PathBuf,
    pub config: ProjectConfig,
    pub claude: Claude,
    pub max_build_output: u64,
    pub slot: PathBuf,
    pub token: String,
}

impl Job {
    fn id(&self) -> AssignmentId {
        self.assignment.shown.id
    }

    fn slot(&self) -> Slot<'_> {
        Slot {
            project: &self.project,
            directory: self.slot.clone(),
        }
    }
}

/// How the agent's process ended its turn.
#[derive(Default)]
struct Turn {
    finished: bool,
    error: Option<String>,
    cost_usd: Option<f64>,
}

impl Server {
    pub(crate) fn run(&self, job: &Job) {
        let id = job.id();
        info!(assignment = id.0, run = job.run.0, "run started");
        let mut turn = Turn::default();
        let worked = self.work(job, &mut turn);
        let (stop, mut report) = {
            let state = self.state();
            let active = &state.runs[&id];
            (active.stop.clone(), active.report.clone())
        };
        let mut end = match (stop, &report, worked) {
            (Some(Stop::Cancel), ..) => RunEnd::Cancelled,
            // A result counts, even if the process had to be stopped afterwards.
            (_, Some(WorkerCall::SubmitWork { .. }), _) => RunEnd::Submitted,
            (_, Some(WorkerCall::AskQuestion { .. }), _) => RunEnd::Asked,
            (Some(Stop::Interrupt), ..) => RunEnd::Interrupted,
            (Some(Stop::Limit(limit)), ..) => RunEnd::Failed(limit),
            (None, None, Ok(end)) => end,
            (None, None, Err(error)) => RunEnd::Failed(error.0),
        };
        if let Err(error) = self.save(job, &end, &mut report) {
            end = RunEnd::Failed(format!("The work could not be saved: {error}"));
        }
        info!(assignment = id.0, run = job.run.0, ?end, "run ended");
        if let Err(error) = self
            .state()
            .end_run(id, &end, report.as_ref(), turn.cost_usd)
        {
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

    fn work(&self, job: &Job, turn: &mut Turn) -> Result<RunEnd> {
        let directory = self.paths.runs().join(job.run.0.to_string());
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&directory)?;
        let (id, workspace, limit) = (job.id(), &job.config.workspace, job.max_build_output);
        if job.assignment.base.is_some() {
            job.slot().resume(id, workspace, limit)?;
        } else {
            let base = job.slot().start(id, workspace, limit)?;
            self.setup(job, &directory)?;
            // Only now, so that an interrupted setup starts from the beginning.
            self.state().store.set_base(id, &base)?;
        }
        self.turn(job, &directory, turn)
    }

    fn setup(&self, job: &Job, directory: &Path) -> Result<()> {
        for text in &job.config.workspace.setup {
            self.state().activity(job.id(), format!("$ {text}"));
            let mut command = Command::new("sh");
            command.args(["-c", text]).current_dir(&job.slot);
            let mut last = String::new();
            let show = |line: &str| {
                last = line.to_owned();
                false
            };
            let status = self.supervise(job, command, "", directory, "setup.log", show)?;
            if !status.is_some_and(|status| status.success()) {
                let errors = tail(&directory.join(ERRORS)).unwrap_or(last);
                return Err(Error(format!(
                    "The setup command `{text}` failed: {errors}"
                )));
            }
        }
        Ok(())
    }

    fn turn(&self, job: &Job, directory: &Path, turn: &mut Turn) -> Result<RunEnd> {
        let id = job.id();
        let mcp_config = directory.join("mcp.json");
        self.write_mcp_config(job, &mcp_config)?;
        let new_session = uuid::Uuid::new_v4().to_string();
        let session = job.assignment.session.as_deref();
        let launch = Launch {
            session: session.unwrap_or(&new_session),
            resume: session.is_some(),
            directory: &job.slot,
            mcp_config: &mcp_config,
            cost_usd: job.config.limits.cost_usd,
        };
        // Saved before the agent starts, so that a crash cannot lose the session. If the agent
        // never got to create it, the next attempt notices that below.
        self.state().store.set_session(id, launch.session)?;
        let prompt = prompt(&job.assignment, &self.state().store.answers(id)?);
        let command = agent::command(&job.claude, &launch);
        let status = self.supervise(job, command, &prompt, directory, OUTPUT, |line| {
            for event in agent::parse(line) {
                self.state().activity(id, event.line());
                if let AgentEvent::Finished {
                    error, cost_usd, ..
                } = event
                {
                    *turn = Turn {
                        finished: true,
                        error,
                        cost_usd,
                    };
                }
            }
            turn.finished
        })?;
        // Without a status the run was stopped before the agent started.
        let Some(status) = status else {
            return Ok(RunEnd::Interrupted);
        };
        let errors = tail(&directory.join(ERRORS));
        if launch.resume
            && errors
                .as_ref()
                .is_some_and(|e| e.contains("No conversation found"))
        {
            self.state().store.clear_session(id)?;
            return Ok(RunEnd::Crashed);
        }
        Ok(match &turn.error {
            Some(error) => RunEnd::Failed(error.clone()),
            None if turn.finished => RunEnd::Incomplete,
            // Shells and agents report a signal as 128 plus its number.
            None if status.signal().is_some() || status.code() > Some(128) => RunEnd::Crashed,
            None => RunEnd::Failed(
                errors.unwrap_or_else(|| format!("The agent ended without a result ({status})")),
            ),
        })
    }

    /// Tells the agent how to reach us. The file holds the run's token, so it is private.
    fn write_mcp_config(&self, job: &Job, file: &Path) -> Result<()> {
        let mut env = json!({ choreographer_client::TOKEN_VARIABLE: job.token });
        if let Some((name, home)) = self.paths.override_variable() {
            env[name] = json!(home);
        }
        let server = json!({
            "command": std::env::current_exe()?,
            "args": ["mcp"],
            "env": env,
        });
        let config = json!({ "mcpServers": { agent::SERVER: server } });
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(file)?;
        Ok(write!(file, "{config}")?)
    }

    /// Runs a command until it ends or the run is stopped, and cleans up what it leaves
    /// behind. `on_line` returns whether the process should end now by itself.
    fn supervise(
        &self,
        job: &Job,
        mut command: Command,
        input: &str,
        directory: &Path,
        output: &str,
        mut on_line: impl FnMut(&str) -> bool,
    ) -> Result<Option<ExitStatus>> {
        let append = |name| {
            let mut options = OpenOptions::new();
            options
                .create(true)
                .append(true)
                .mode(0o600)
                .open(directory.join(name))
        };
        let mut log: File = append(output)?;
        command
            .envs(&job.config.workspace.env)
            .envs(BLOCK_PUSH)
            .env(process::MARK, mark(&self.paths, job.run))
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(append(ERRORS)?);
        if self.state().runs[&job.id()].stop.is_some() {
            return Ok(None);
        }
        let program = command.get_program().to_string_lossy().into_owned();
        let mut child = command
            .spawn()
            .map_err(|error| Error(format!("could not start `{program}`: {error}")))?;
        let process = process::identify(child.id())?;
        if let Some(process) = &process {
            self.state().set_process(job.id(), process)?;
            // The run may have been stopped while the process was starting.
            self.reconcile();
        }
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let input = input.to_owned();
        thread::spawn(move || stdin.write_all(input.as_bytes()));

        let (sender, lines) = channel();
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        thread::spawn(move || {
            for line in stdout.split(b'\n').map_while(std::result::Result::ok) {
                let line = String::from_utf8_lossy(&line).into_owned();
                if sender.send(line).is_err() {
                    return;
                }
            }
        });

        let limits = &job.config.limits;
        let started = Instant::now();
        let mut last_output = started;
        let mut finished: Option<Instant> = None;
        let mut family = HashSet::new();
        let mut looked: Option<Instant> = None;
        loop {
            match lines.recv_timeout(TICK) {
                Ok(line) => {
                    writeln!(log, "{line}")?;
                    last_output = Instant::now();
                    if on_line(&line) {
                        finished.get_or_insert(last_output);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                // Something that the agent started may keep its output open.
                Err(RecvTimeoutError::Timeout) if child.try_wait()?.is_some() => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Some(process) = &process
                && looked.is_none_or(|looked| looked.elapsed() > FAMILY_INTERVAL)
            {
                // Processes that detach lose their parent, so remember them early.
                family.extend(process::tree(process)?);
                looked = Some(Instant::now());
            }
            let over =
                |minutes: f64, since: Instant| since.elapsed().as_secs_f64() > minutes * 60.0;
            if over(limits.idle_minutes, last_output) {
                let minutes = limits.idle_minutes;
                self.stop(
                    job.id(),
                    Stop::Limit(format!("No output for {minutes} minutes")),
                );
            } else if let Some(minutes) = limits.run_minutes.filter(|m| over(*m, started)) {
                self.stop(
                    job.id(),
                    Stop::Limit(format!("Longer than {minutes} minutes")),
                );
            } else if finished.is_some_and(|finished| finished.elapsed() > GRACE) {
                // The turn is over, but the agent waits for something in the background.
                if let Some(process) = &process {
                    process::stop(process, GRACE)?;
                }
            }
        }
        let status = child.wait()?;
        family.extend(process::marked(&mark(&self.paths, job.run))?);
        process::terminate(&family.into_iter().collect::<Vec<_>>())?;
        Ok(Some(status))
    }

    pub(crate) fn stop(&self, id: AssignmentId, stop: Stop) {
        if let Some(active) = self.state().runs.get_mut(&id) {
            active.stop.get_or_insert(stop);
        }
        self.reconcile();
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

impl crate::server::State {
    pub(crate) fn activity(&self, assignment: AssignmentId, line: String) {
        if let Some(active) = self.runs.get(&assignment) {
            self.publish(active.project, Event::Activity { assignment, line });
        }
    }
}

/// Identifies a run among all installations on this computer. Without spaces, because `ps`
/// separates variables with them.
pub(crate) fn mark(paths: &Paths, run: RunId) -> String {
    let directory = paths.runs().join(run.0.to_string());
    directory.to_string_lossy().replace(' ', "_")
}

/// Makes git treat every push address as invalid. A rule against the command `git push` would
/// miss variants such as `git -C <dir> push`.
const BLOCK_PUSH: [(&str, &str); 3] = [
    ("GIT_CONFIG_COUNT", "1"),
    (
        "GIT_CONFIG_KEY_0",
        "url.choreographer-blocks-pushing:.pushInsteadOf",
    ),
    ("GIT_CONFIG_VALUE_0", ""),
];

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

/// The end of a log file, if there is anything in it.
fn tail(file: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(file).ok()?.read_to_string(&mut text).ok()?;
    let lines: Vec<_> = text.trim().lines().collect();
    let last = lines[lines.len().saturating_sub(5)..].join("\n");
    (!last.is_empty()).then_some(last)
}
