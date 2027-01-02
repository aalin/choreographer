//! Running an agent for one turn, whoever it works for.

use crate::agent::{
    Agent, AgentEvent, Launch, LeftOut, NotReady, Reached, Reader, Role, Unusable, is_piece,
    own_line,
};
use crate::changed::Watch;
use crate::config::{ProjectConfig, Provider};
use crate::images::Attached;
use crate::lines::{Lines, Next};
use crate::own;
use crate::process::{self, Process, Started};
use crate::server::{Server, State};
use crate::steer::{self, Reading};
use crate::store::{HandOver, Owner, RunId};
use crate::tokens::Counted;
use crate::turns::{self, Access, Doing, Lock, NoTurn, Turns};
use crate::writing::{Step, Writing};
use crate::{Error, Result, text};
use choreographer_client::{Paths, start};
use choreographer_core::activity::{CallState, Entry, Log, What};
use choreographer_core::assignment::RunEnd;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{Event, Speaker, Verdict, WorkerCall};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracing::warn;

pub const OUTPUT: &str = "output.jsonl";
pub(crate) const ERRORS: &str = "errors.log";
/// How long an agent may take to end after it was interrupted.
pub(crate) const GRACE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_secs(1);
const FAMILY_INTERVAL: Duration = Duration::from_secs(5);

/// Where the changes of a worker are during its run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Changes {
    /// The worktree is being prepared, so its files can belong to other work.
    #[default]
    Unknown,
    /// In the files of this worktree.
    Files(PathBuf),
    /// In a commit, while the finished work is checked.
    Saved { base: String, commit: String },
}

/// A run that has not ended yet.
pub struct Active {
    pub run: RunId,
    pub project: ProjectId,
    /// The worktree that a worker uses.
    pub slot: Option<usize>,
    /// The run merges approved work.
    pub merging: bool,
    /// The run finds out whether finished work still fits. It uses the same worktree as a merge.
    pub checking: bool,
    pub role: Role,
    /// Proves that a call comes from this run's agent.
    pub token: String,
    pub process: Option<Process>,
    pub stop: Option<Stop>,
    /// The process is being stopped already.
    pub stopping: bool,
    /// The work was paused during this run, and the history says so already.
    pub was_paused: bool,
    /// Whether a worker has read what this run began with.
    pub reading: Reading,
    pub report: Option<WorkerCall>,
    pub verdict: Option<Verdict>,
    /// The newest message that a turn of the planner began with.
    pub read: Option<i64>,
    /// The size of the planner's context in its newest step, if the agent reports it.
    pub context_size: Option<u64>,
    /// What the planner has written of its handover, if this run is only for that.
    pub handover: Option<String>,
    /// The last message of the architect, which is its answer.
    pub advice: Option<String>,
    /// What this run of the architect decides about. Otherwise it gives advice.
    pub hand_over: Option<HandOver>,
    /// What the planner writes and does now.
    pub writing: Writing,
    /// What happened in this run.
    pub log: Log,
    /// When something was last added to it, in milliseconds since the Unix epoch.
    pub changed: i64,
    pub changes: Changes,
}

impl Active {
    pub fn new(run: RunId, project: ProjectId, slot: Option<usize>, token: String) -> Self {
        Self {
            run,
            project,
            slot,
            merging: false,
            checking: false,
            role: Role::Worker,
            token,
            process: None,
            stop: None,
            stopping: false,
            was_paused: false,
            reading: Reading::default(),
            report: None,
            verdict: None,
            read: None,
            context_size: None,
            handover: None,
            advice: None,
            hand_over: None,
            writing: Writing::default(),
            log: Log::default(),
            changed: now(),
            changes: Changes::default(),
        }
    }

    /// The agent did what the run is for.
    fn has_reported(&self) -> bool {
        self.report.is_some() || self.verdict.is_some()
    }
}

/// Why a run has to end early.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// It continues later.
    Interrupt,
    /// It continues at once with a message.
    Message,
    Cancel,
    Limit(String),
}

/// What every run needs, whatever its agent does.
pub struct Context {
    pub owner: Owner,
    pub role: Role,
    pub run: RunId,
    pub project: ProjectId,
    /// The user's checkout.
    pub path: PathBuf,
    pub config: ProjectConfig,
    pub agent: Agent,
    pub token: String,
    pub mark: String,
    pub images: Attached,
    /// Numbers what the agent and we do in this run.
    pub reader: Mutex<Reader>,
}

/// How the last turn of the agent's process ended, if it has.
#[derive(Default)]
struct Turn {
    finished: bool,
    error: Option<String>,
    /// It failed because a usage limit is reached.
    at_limit: bool,
    /// It failed because the program cannot be used.
    unusable: Option<Unusable>,
}

impl Server {
    /// Runs an agent for one prompt, and shows what the calls of a worker changed.
    pub(crate) fn converse(
        &self,
        context: &Context,
        session: Option<&str>,
        directory: &Path,
        prompt: &str,
        cost: &mut Option<f64>,
    ) -> Result<RunEnd> {
        if context.role != Role::Worker {
            return self.take_turn(context, session, directory, prompt, cost, None);
        }
        self.state()
            .set_changes(context.owner, Changes::Files(directory.to_owned()));
        let watch = Watch::default();
        let files = self.paths.snapshots().join(context.run.0.to_string());
        let end = thread::scope(|scope| {
            let keep = |entry: &Entry| self.update_note(context, entry);
            let watching = &watch;
            scope.spawn(move || watching.follow(directory, files, &keep));
            let _ending = watch.ends_here();
            watch.wait_for_start();
            self.take_turn(context, session, directory, prompt, cost, Some(&watch))
        });
        self.show_notes(context, &watch);
        // From here on, the worktree is used for saving and checking the work.
        self.state().set_changes(context.owner, Changes::Unknown);
        end
    }

    /// An entry gets the same number when the output is read again only if everything before it
    /// was read. So these are shown between two lines of the agent.
    fn show_notes(&self, context: &Context, watch: &Watch) {
        for text in watch.notes() {
            self.note(context, What::Note { text });
        }
    }

    /// Runs an agent for one prompt. It can add turns of its own, and the last one counts. A turn
    /// that ends normally is incomplete until the caller finds that the agent reported something.
    fn take_turn(
        &self,
        context: &Context,
        session: Option<&str>,
        directory: &Path,
        prompt: &str,
        cost: &mut Option<f64>,
        watch: Option<&Watch>,
    ) -> Result<RunEnd> {
        let files = self.run_directory(context.run)?;
        let (agent, owner) = (&context.agent, context.owner);
        // A reviewer starts anew each time, and the assignment's session is the worker's.
        let remember = |session: Option<&str>| match context.role {
            role if role.is_judge() => Ok(()),
            _ => (self.state().store).set_session(owner, agent.provider, session),
        };
        let new_session = agent.new_session();
        let mut variables = BLOCK_PUSH.to_vec();
        variables.push((process::MARK, &context.mark));
        // Only workers can run commands.
        let access = (context.role == Role::Worker)
            .then(|| Access::create(&self.paths, &files, &context.config))
            .and_then(|access| {
                let failed = |error| warn!(%error, "the commands of a worker do not take turns");
                access.map_err(failed).ok()
            });
        let waiting = access
            .as_ref()
            .map(|access| access.waiting.to_string_lossy());
        let path = access
            .as_ref()
            .map(|access| self.search_path(context, access));
        if let Some(waiting) = &waiting {
            variables.push((turns::WAITING, waiting));
        }
        // Claude replaces it, so it has a script instead.
        if let Some(path) = path.as_ref().filter(|_| agent.provider == Provider::Codex) {
            variables.push(("PATH", path));
        }
        let left_out = LeftOut::find(agent.provider, directory, &context.path);
        if let Some(text) = left_out.note() {
            self.note(context, What::Note { text });
        }
        let launch = Launch {
            role: context.role,
            session: session.or(new_session.as_deref()),
            resume: session.is_some(),
            directory,
            files: &files,
            server: &own::program()?,
            token: &context.token,
            home: self.paths.override_variable(),
            variables: &variables,
            cost_usd: context.config.limits.cost_usd,
            images: &context.images,
            left_out: &left_out,
        };
        // Saved before the agent starts, so that a crash cannot lose the session. If the agent
        // never got to create it, the next attempt notices that below.
        remember(launch.session)?;
        let mut turn = Turn::default();
        // Without a session, a run counts as one that had no agent and cost nothing.
        let record = |session: Option<&str>| {
            if let Err(error) = self.state().store.set_run_session(context.run, session) {
                warn!(%error, run = context.run.0, "could not record the agent of a run");
            }
        };
        let mut has_agent = false;
        // The session is kept only if the model has answered in it. A program that could not be used
        // may not have created it.
        let give_up = |why: &Unusable, has_answered: bool| {
            if !launch.resume && !has_answered {
                remember(None)?;
            }
            self.state().cannot_use(context.project, agent, why)?;
            Ok(RunEnd::LimitReached)
        };
        let mut command = match agent.command(&launch) {
            Ok(command) => command,
            Err(NotReady::Unusable(why)) => return give_up(&why, false),
            Err(NotReady::Failed(error)) => return Err(error),
        };
        // The daemon may have been started by a command that had a turn.
        command.env_remove(turns::HELD);
        if let Some(access) = &access {
            command.env(turns::WAITING, &access.waiting);
            command.env(turns::command::ENV_FILE, &access.script);
        }
        let mut counted = Counted::default();
        let mut reached = None;
        let mut has_answered = false;
        let status = self.start_and_supervise(context, command, prompt, OUTPUT, |line| {
            if !has_agent {
                has_agent = true;
                record(launch.session);
            }
            let events = context.reader().read(line, Some(now()));
            let events = self.keep_opened(owner, context.run, context.project, events);
            for event in events {
                self.state().happened(context, &event);
                if steer::is_reaction(agent.provider, &event) {
                    has_answered = true;
                    if self.state().reacted(owner) {
                        self.reconcile();
                    }
                }
                counted.add(&event);
                if let Some(watch) = watch {
                    watch.saw(&event);
                }
                match event {
                    AgentEvent::Session(session) => {
                        record(Some(&session));
                        if let Err(error) = remember(Some(&session)) {
                            warn!(%error, "could not store the session of an agent");
                        }
                    }
                    AgentEvent::Started => {
                        // After a report nothing is left to do, so a new turn gets no more time.
                        if !self.state().runs[&context.owner].has_reported() {
                            turn = Turn::default();
                        }
                    }
                    AgentEvent::LimitReached(limit) => {
                        reached = Some(limit);
                        // The limit of one model can be that of a subagent, while this agent goes
                        // on with another one.
                        if !limit.is_for_model {
                            self.keep_limit(agent, limit);
                        }
                    }
                    AgentEvent::Finished {
                        error,
                        is_refused,
                        unusable,
                        cost_usd,
                        ..
                    } => {
                        turn = Turn {
                            finished: true,
                            error,
                            at_limit: is_refused && self.is_at_limit(agent, reached),
                            unusable,
                        };
                        // A total that only grows. A smaller one means that the agent does not
                        // know it.
                        if cost_usd > *cost {
                            *cost = cost_usd;
                        }
                    }
                    AgentEvent::Model(_)
                    | AgentEvent::ContextSize(_)
                    | AgentEvent::Step(_)
                    | AgentEvent::StepTokens { .. }
                    | AgentEvent::SessionTokens(_)
                    | AgentEvent::Did(_)
                    | AgentEvent::Opened(_)
                    | AgentEvent::Writes(_)
                    | AgentEvent::Background(_)
                    | AgentEvent::Limits(_) => {}
                }
            }
            if let Some(watch) = watch {
                self.show_notes(context, watch);
            }
            turn.finished
        });
        // Also if something went wrong, because the tokens are used.
        if let Err(error) = self.state().store.set_tokens(context.run, &counted) {
            warn!(%error, run = context.run.0, "could not store the tokens of a run");
        }
        let status = match status {
            Ok(status) => status,
            Err(NotReady::Unusable(why)) => return give_up(&why, false),
            Err(NotReady::Failed(error)) => return Err(error),
        };
        // Without a status the run was stopped before the agent started.
        let Some(status) = status else {
            return Ok(RunEnd::Interrupted);
        };
        let errors = tail(&files.join(ERRORS));
        if launch.resume && errors.as_ref().is_some_and(|e| agent.lost_session(e)) {
            remember(None)?;
            self.state().store.set_run_session(context.run, None)?;
            return Ok(RunEnd::Crashed);
        }
        let unusable = match has_agent {
            true => turn.unusable.take().filter(|_| !turn.at_limit),
            // The end of the text can be too short to have the reason.
            false => fs::read_to_string(files.join(ERRORS))
                .ok()
                .and_then(|errors| agent.unusable(&text::clean(&errors))),
        };
        if let Some(why) = unusable {
            return give_up(&why, has_answered);
        }
        Ok(match &turn.error {
            Some(_) if turn.at_limit => RunEnd::LimitReached,
            Some(error) => RunEnd::Failed(agent.explain(error.clone())),
            None if turn.finished => RunEnd::Incomplete,
            // Shells and agents report a signal as 128 plus its number.
            None if status.signal().is_some() || status.code() > Some(128) => RunEnd::Crashed,
            None => RunEnd::Failed(
                errors.unwrap_or_else(|| format!("The agent ended without a result ({status})")),
            ),
        })
    }

    fn keep_limit(&self, agent: &Agent, limit: Reached) {
        if let Err(error) = self.state().limit_reached(agent, limit) {
            warn!(%error, "could not store that a limit is reached");
        }
    }

    /// Whether the provider refused a request because a limit is reached, and not only because
    /// there were too many at once. `reached` is what it reported in this run.
    fn is_at_limit(&self, agent: &Agent, reached: Option<Reached>) -> bool {
        if let Some(limit) = reached {
            self.keep_limit(agent, limit);
            return true;
        }
        matches!(self.state().limit_on(agent), Ok(Some(_)))
    }

    /// `PATH` with the programs in front that wait for a turn.
    fn search_path(&self, context: &Context, access: &Access) -> String {
        let own = context.config.workspace.env.get("PATH").cloned();
        let own = own.or_else(|| std::env::var("PATH").ok());
        format!("{}:{}", access.programs.display(), own.unwrap_or_default())
    }

    /// Waits until a command of ours may run. The turn lasts as long as the result is kept. Without
    /// one, the command runs anyway, unless the run was stopped.
    pub(crate) fn turn(&self, context: &Context, command: &str) -> Option<Lock> {
        let mut shown: Option<(bool, Entry)> = None;
        let command = text::target(command);
        let taken = Turns::new(&self.paths).take(true, |for_benchmark| {
            if shown.as_ref().map(|(known, _)| *known) != Some(for_benchmark) {
                self.end_turn_wait(context, shown.take().map(|(_, wait)| wait));
                let wait = self.begin_turn_wait(context, for_benchmark, &command);
                shown = Some((for_benchmark, wait));
            }
            self.state().runs[&context.owner].stop.is_none()
        });
        self.end_turn_wait(context, shown.map(|(_, wait)| wait));
        let (lock, problem) = match taken {
            Ok(turn) => return Some(turn),
            Err(NoTurn::Stopped) => return None,
            Err(NoTurn::TooLong(lock)) => (Some(lock), "it has waited too long".to_owned()),
            Err(NoTurn::Failed(error)) => (None, error.to_string()),
        };
        let text = format!("Runs {command} without a turn: {problem}");
        self.note(context, What::Note { text });
        lock
    }

    /// Shows that a command waits for its turn from now on.
    fn begin_turn_wait(&self, context: &Context, for_benchmark: bool, command: &str) -> Entry {
        let text = turns::waits(for_benchmark, command);
        let now = now();
        let mut entry = context.reader().ours(What::Note { text }, now);
        entry.since = Some(now);
        self.update_note(context, &entry);
        entry
    }

    /// Keeps how long a wait took, if there was one.
    fn end_turn_wait(&self, context: &Context, wait: Option<Entry>) {
        if let Some(mut entry) = wait {
            entry.end(now());
            self.update_note(context, &entry);
        }
    }

    /// Shows something that we do in a run, and keeps it with the output of the agent.
    pub(crate) fn note(&self, context: &Context, what: What) -> Entry {
        let entry = context.reader().ours(what, now());
        self.update_note(context, &entry);
        entry
    }

    /// Shows a new state of our own entry.
    pub(crate) fn update_note(&self, context: &Context, entry: &Entry) {
        let written = self.run_directory(context.run).and_then(|directory| {
            let mut options = OpenOptions::new();
            options.create(true).append(true).mode(0o600);
            let mut log = options.open(directory.join(OUTPUT))?;
            // In one piece, because the output of the agent goes to the same file meanwhile.
            Ok(log.write_all((own_line(entry) + "\n").as_bytes())?)
        });
        if let Err(error) = written {
            warn!(%error, run = context.run.0, "could not keep what happens in a run");
        }
        self.state().did(context.owner, entry.clone());
    }

    /// Why a run ended early, if it did.
    pub(crate) fn stopped(&self, context: &Context) -> Option<RunEnd> {
        let stop = self.state().runs[&context.owner].stop.clone()?;
        Some(match stop {
            Stop::Interrupt | Stop::Message => RunEnd::Interrupted,
            Stop::Cancel => RunEnd::Cancelled,
            Stop::Limit(limit) => RunEnd::Failed(limit),
        })
    }

    /// Where the files of a run are.
    pub(crate) fn run_directory(&self, run: RunId) -> Result<PathBuf> {
        let directory = self.paths.runs().join(run.0.to_string());
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&directory)?;
        Ok(directory)
    }

    /// Runs a command until it ends or the run is stopped, and cleans up what it leaves
    /// behind. `on_line` returns whether the process should end by itself, as things are now.
    pub(crate) fn supervise(
        &self,
        context: &Context,
        command: Command,
        input: &str,
        output: &str,
        on_line: impl FnMut(&str) -> bool,
    ) -> Result<Option<ExitStatus>> {
        let status = self.start_and_supervise(context, command, input, output, on_line);
        status.map_err(|error| match error {
            NotReady::Unusable(why) => Error(context.agent.advice(&why).long),
            NotReady::Failed(error) => error,
        })
    }

    /// The same, but it tells apart whether the program of the agent cannot be used.
    fn start_and_supervise(
        &self,
        context: &Context,
        mut command: Command,
        input: &str,
        output: &str,
        on_line: impl FnMut(&str) -> bool,
    ) -> std::result::Result<Option<ExitStatus>, NotReady> {
        let directory = self.run_directory(context.run)?;
        let append = |name| {
            let mut options = OpenOptions::new();
            options
                .create(true)
                .append(true)
                .mode(0o600)
                .open(directory.join(name))
        };
        let log = append(output)?;
        // What we set on purpose counts more, and has what it needs from the project's.
        let own: HashSet<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .map(|(name, _)| name.to_owned())
            .collect();
        let env = context.config.workspace.env.iter();
        let env = env.filter(|(name, _)| !own.contains(OsStr::new(name)));
        command
            .envs(env)
            .envs(BLOCK_PUSH)
            .env(process::MARK, &context.mark)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(append(ERRORS)?);
        if self.state().runs[&context.owner].stop.is_some() {
            return Ok(None);
        }
        let program = command.get_program().to_string_lossy().into_owned();
        let place = command.get_current_dir().unwrap_or(Path::new("."));
        let place = place.to_owned();
        let child = start::spawn(&mut command).map_err(|error| {
            // Checks and setup commands come here too.
            match program == context.agent.program {
                true => context.agent.not_started(&error, &place),
                false => Error(format!("could not start `{program}`: {error}")).into(),
            }
        })?;
        // Nothing may return between the start and this.
        let mut started = Started::new(child);
        let status = self.follow(context, &mut started, &directory, log, input, on_line);
        if status.is_err() {
            started.clean_up(&context.mark);
        }
        Ok(Some(status?))
    }

    /// The part of [`Self::supervise`] after the start. If it fails, the caller has to clean up.
    fn follow(
        &self,
        context: &Context,
        running: &mut Started,
        directory: &Path,
        mut log: File,
        input: &str,
        mut on_line: impl FnMut(&str) -> bool,
    ) -> Result<ExitStatus> {
        let process = process::identify(running.child.id())?;
        if let Some(process) = &process {
            self.state().set_process(context.owner, process)?;
            // The run may have been stopped while the process was starting.
            self.reconcile();
        }
        let mut stdin = running.child.stdin.take().expect("stdin is piped");
        let input = input.to_owned();
        thread::spawn(move || stdin.write_all(input.as_bytes()));

        let stdout = running.child.stdout.take().expect("stdout is piped");
        let mut lines = Lines::of(stdout)?;

        let limits = &context.config.limits;
        let mut started = Instant::now();
        let mut last_output = started;
        let mut finished: Option<Instant> = None;
        let mut looked: Option<Instant> = None;
        let waiting = directory.join(turns::WAITING_FILE);
        let (mut doing, mut last_tick) = (None, started);
        let mut wait = None;
        loop {
            // Pieces of a text that came quickly are shown together, a little later.
            let shown_later = self.state().show_text(context.owner);
            match lines.next(shown_later.unwrap_or(TICK), || running.has_ended())? {
                Next::Line(line) => {
                    if !is_piece(&line) {
                        log.write_all(format!("{line}\n").as_bytes())?;
                    }
                    last_output = Instant::now();
                    if on_line(&line) {
                        finished.get_or_insert(last_output);
                    } else {
                        finished = None;
                    }
                }
                Next::End => break,
                Next::Silence if shown_later.is_some() => continue,
                Next::Silence => {}
            }
            // What follows can take long, and lines that arrive meanwhile are only read after it. So
            // silence is measured until here.
            let listened = Instant::now();
            if let Some(process) = &process
                && looked.is_none_or(|looked| looked.elapsed() > FAMILY_INTERVAL)
            {
                // Processes that detach lose their parent, so remember them early.
                running.family.extend(process::tree(process)?);
                looked = Some(Instant::now());
            }
            if last_tick.elapsed() >= TICK {
                if turns::is_held(&waiting) {
                    // Waiting for a turn does not count.
                    started += last_tick.elapsed();
                    last_output += last_tick.elapsed();
                }
                let before = doing;
                doing = Doing::of(directory);
                if doing != before {
                    self.end_turn_wait(context, wait.take());
                    let note = |text: &str| {
                        self.note(context, What::Note { text: text.into() });
                    };
                    let mut waits = |for_benchmark| {
                        wait =
                            Some(self.begin_turn_wait(context, for_benchmark, "a heavy command"));
                    };
                    match doing {
                        Some(Doing::Waits) => waits(false),
                        Some(Doing::WaitsForBenchmark) => waits(true),
                        Some(Doing::RunsAlone) => {
                            note("Runs a benchmark alone. Builds, tests and checks wait meanwhile");
                        }
                        Some(Doing::RunsNotAlone) => note("Runs a benchmark, but not alone"),
                        None => {}
                    }
                }
                last_tick = Instant::now();
            }
            let over = |minutes: f64, time: Duration| time.as_secs_f64() > minutes * 60.0;
            // Zero if waiting has moved `last_output` past that moment.
            if over(
                limits.idle_minutes,
                listened.saturating_duration_since(last_output),
            ) {
                let minutes = limits.idle_minutes;
                self.stop(
                    context.owner,
                    Stop::Limit(format!("No output for {minutes} minutes")),
                );
            } else if let Some(minutes) = limits.run_minutes.filter(|m| over(*m, started.elapsed()))
            {
                self.stop(
                    context.owner,
                    Stop::Limit(format!("Longer than {minutes} minutes")),
                );
            } else if finished
                .is_some_and(|finished| finished.elapsed().as_secs_f64() > limits.finish_seconds)
            {
                // The turn is over, but the agent waits for something in the background.
                if let Some(process) = &process {
                    process::stop(process, GRACE)?;
                }
            }
        }
        self.end_turn_wait(context, wait);
        let status = running.wait()?;
        running.family.extend(process::marked(&context.mark)?);
        process::terminate(&Vec::from_iter(running.family.clone()))?;
        Ok(status)
    }

    pub(crate) fn stop(&self, owner: Owner, stop: Stop) {
        if let Some(active) = self.state().runs.get_mut(&owner) {
            active.stop.get_or_insert(stop);
        }
        self.reconcile();
    }
}

impl Context {
    fn reader(&self) -> std::sync::MutexGuard<'_, Reader> {
        self.reader.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Milliseconds since the Unix epoch.
pub(crate) fn now() -> i64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.map_or(0, |time| time.as_millis() as i64)
}

impl State {
    /// Shows what an agent did.
    pub(crate) fn happened(&mut self, context: &Context, event: &AgentEvent) {
        match (context.owner, event) {
            (_, AgentEvent::Limits(report)) => {
                if let Err(error) = self.limits_reported(context.agent.provider, report) {
                    warn!(%error, "could not store the limits of the provider");
                }
            }
            (owner, AgentEvent::Model(model)) => {
                if let Err(error) = self.model_reported(context.run, owner, model) {
                    warn!(%error, run = context.run.0, "could not store the model of a run");
                }
            }
            (
                owner @ (Owner::Planner(_) | Owner::Idea(_) | Owner::Architect(_)),
                AgentEvent::ContextSize(size),
            ) => {
                if let Some(active) = self.runs.get_mut(&owner) {
                    active.context_size = Some(*size);
                }
            }
            // Nobody sees it before it is complete.
            (owner @ Owner::Architect(_), AgentEvent::Did(entry)) => {
                if let What::Message { text } = &entry.what
                    && entry.subagent.is_none()
                    && let Some(active) = self.runs.get_mut(&owner)
                {
                    active.advice = Some(text.clone());
                }
            }
            (Owner::Planner(_), AgentEvent::Did(_) | AgentEvent::Writes(_))
                if self
                    .runs
                    .get(&context.owner)
                    .is_some_and(|run| run.handover.is_some()) =>
            {
                self.hands_over(context.owner, event);
            }
            (Owner::Assignment(_), AgentEvent::Did(entry)) => {
                self.did(context.owner, entry.clone());
            }
            // The idea is closed, and what was written of the last message is stored already.
            (Owner::Idea(_), AgentEvent::Did(_) | AgentEvent::Writes(_))
                if (self.runs.get(&context.owner))
                    .is_some_and(|run| run.stop == Some(Stop::Cancel)) => {}
            // Their messages are one side of a conversation.
            (owner @ (Owner::Planner(_) | Owner::Idea(_)), AgentEvent::Did(entry)) => {
                match &entry.what {
                    // Only what the agent itself writes.
                    What::Message { text } if entry.subagent.is_none() => {
                        if let Err(error) = self.wrote(owner, text) {
                            warn!(%error, ?owner, "could not store a message of an agent");
                        }
                    }
                    What::Call(call) => {
                        if let Owner::Planner(project) = owner
                            && call.state == CallState::Running
                        {
                            let line = entry.line();
                            self.publish(project, Event::PlannerActivity { line });
                        }
                        if let Some(active) = self.runs.get_mut(&owner) {
                            active.log.add(entry.clone());
                        }
                        self.does(owner);
                    }
                    _ => {}
                }
            }
            (owner @ (Owner::Planner(_) | Owner::Idea(_)), AgentEvent::Writes(step)) => {
                if let Err(error) = self.writes(owner, step) {
                    warn!(%error, ?owner, "could not mark a message of an agent");
                }
            }
            _ => {}
        }
    }

    /// Keeps what the planner writes in its handover. Nothing of it is part of the conversation.
    fn hands_over(&mut self, owner: Owner, event: &AgentEvent) {
        let handover = self.runs.get_mut(&owner);
        let handover = handover.and_then(|active| active.handover.as_mut());
        if let (Some(handover), AgentEvent::Did(entry)) = (handover, event)
            && let What::Message { text } = &entry.what
            && entry.subagent.is_none()
        {
            if !handover.is_empty() {
                handover.push_str("\n\n");
            }
            handover.push_str(text.trim());
        }
    }

    /// Adds what an agent wrote to its conversation, and returns the ID of the message.
    fn say_for(&mut self, owner: Owner, text: &str, is_unfinished: bool) -> Result<i64> {
        match owner {
            Owner::Assignment(_) => Err(Error("workers have no conversation".into())),
            Owner::Architect(_) => Err(Error("the architect only answers".into())),
            Owner::Planner(project) => {
                let mut message = self.store.say(project, Speaker::Planner, text)?;
                if is_unfinished {
                    message = self.store.mark_unfinished(message.id)?;
                }
                let id = message.id;
                self.publish(project, Event::Chat { message });
                Ok(id)
            }
            Owner::Idea(idea) => self.say_in_idea(idea, text, is_unfinished),
        }
    }

    /// Stores a whole message of the planner or of an idea's agent, in place of the text that
    /// clients have seen of it.
    fn wrote(&mut self, owner: Owner, text: &str) -> Result<()> {
        let id = self.say_for(owner, text, false)?;
        let Some(active) = self.runs.get_mut(&owner) else {
            return Ok(());
        };
        active.writing.complete(id);
        if !active.writing.rest() {
            self.does(owner);
        }
        Ok(())
    }

    fn writes(&mut self, owner: Owner, step: &Step) -> Result<()> {
        let Some(active) = self.runs.get_mut(&owner) else {
            return Ok(());
        };
        match step {
            Step::New => {
                active.writing.restart();
                if active.writing.is_quiet() {
                    self.does(owner);
                }
            }
            Step::Piece(piece) => active.writing.add(piece),
            Step::Cut => {
                let project = active.project;
                match (owner, active.writing.stored()) {
                    (Owner::Planner(_), Some(id)) => {
                        let message = self.store.mark_unfinished(id)?;
                        self.publish(project, Event::Chat { message });
                    }
                    (Owner::Idea(idea), Some(id)) => self.cut_in_idea(project, idea, id)?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Tells the clients what the planner or an idea's agent does now, if it is something else
    /// than before.
    pub(crate) fn does(&mut self, owner: Owner) {
        let Some(active) = self.runs.get_mut(&owner) else {
            return;
        };
        let running = active.log.running();
        let since = running.and_then(|entry| entry.since).unwrap_or_else(now);
        let running = running.map(Entry::line);
        if active.writing.does(running, since)
            && let Some(now) = active.writing.now()
        {
            let project = active.project;
            match owner {
                Owner::Assignment(_) | Owner::Architect(_) => {}
                Owner::Planner(_) => self.publish(project, Event::PlannerNow { now }),
                Owner::Idea(idea) => self.publish(project, Event::IdeaNow { idea, now }),
            }
        }
    }

    /// Sends the clients what the planner or an idea's agent has written since the last time.
    /// Returns how long to wait if that was only a moment ago.
    pub(crate) fn show_text(&mut self, owner: Owner) -> Option<Duration> {
        let active = self.runs.get_mut(&owner)?;
        let project = active.project;
        match active.writing.update(Instant::now())? {
            Ok((from, text)) => {
                match owner {
                    Owner::Assignment(_) | Owner::Architect(_) => {}
                    Owner::Planner(_) => self.publish(project, Event::PlannerText { from, text }),
                    Owner::Idea(idea) => {
                        self.publish(project, Event::IdeaText { idea, from, text });
                    }
                }
                None
            }
            Err(left) => Some(left),
        }
    }

    /// Keeps what the planner or an idea's agent has written of a message that it will not finish.
    pub(crate) fn keep_unfinished(&mut self, owner: Owner) -> Result<()> {
        let active = self.runs.get_mut(&owner);
        let Some(text) = active.and_then(|active| active.writing.unfinished()) else {
            return Ok(());
        };
        let id = self.say_for(owner, &text, true)?;
        if let Some(active) = self.runs.get_mut(&owner) {
            active.writing.complete(id);
        }
        Ok(())
    }

    /// Keeps the model that an agent uses, and tells the clients if it is new.
    fn model_reported(&mut self, run: RunId, owner: Owner, model: &str) -> Result<()> {
        if !self.store.set_run_model(run, model)? {
            return Ok(());
        }
        match owner {
            Owner::Assignment(id) => {
                let found = self.store.assignment(id)?;
                let assignment = found.shown;
                self.publish(found.project, Event::AssignmentChanged { assignment });
                Ok(())
            }
            Owner::Planner(project) => self.announce(project),
            // Clients do not show it.
            Owner::Idea(_) | Owner::Architect(_) => Ok(()),
        }
    }

    /// Adds something to what a client sees of a run, or gives it a new state.
    fn did(&mut self, owner: Owner, entry: Entry) {
        let (Owner::Assignment(assignment), Some(active)) = (owner, self.runs.get_mut(&owner))
        else {
            return;
        };
        active.log.add(entry.clone());
        active.changed = now();
        let project = active.project;
        let entry = Box::new(entry);
        self.publish(project, Event::Activity { assignment, entry });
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

/// The end of a log file, if there is anything in it.
pub(crate) fn tail(file: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(file).ok()?.read_to_string(&mut text).ok()?;
    let text = text::clean(&text);
    let lines: Vec<_> = text.trim().lines().collect();
    let last = lines[lines.len().saturating_sub(5)..].join("\n");
    (!last.is_empty()).then_some(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{GlobalConfig, Roles};
    use crate::server::tests::state;
    use choreographer_core::usage::RunKind;
    use rustix::process::{Pid, getpgid};
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    /// Starts a child in a process group of its own. Both go on until `alive` is deleted, so they
    /// also end if this test fails, with the temporary directory.
    const AGENT: &str = r#"
        cd "$1"
        set -m
        (while [ -e alive ]; do sleep 0.1; done) > /dev/null 2>&1 &
        echo "$$ $!" > pids.new
        mv pids.new pids
        while [ -e alive ] && [ ! -e go ]; do sleep 0.1; done
        echo line
        while [ -e alive ]; do sleep 0.1; done
    "#;

    /// A run of a worker.
    fn run(directory: &Path) -> (Server, Context) {
        let (paths, mut state) = state(directory);
        // Nothing else may start.
        state.closing = true;
        let project = state.store.project_at(directory).unwrap().id;
        let id = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let run = state.store.start_run(id, RunKind::Work).unwrap();
        let owner = Owner::Assignment(id);
        let active = Active::new(run, project, None, String::new());
        state.runs.insert(owner, active);
        let context = Context {
            owner,
            role: Role::Worker,
            run,
            project,
            path: directory.to_owned(),
            config: ProjectConfig::default(),
            agent: GlobalConfig::default().agent(&Roles::default(), Role::Worker, None),
            token: String::new(),
            mark: mark(&paths, run),
            images: Attached::new(&paths, project, &[]),
            reader: Mutex::new(Reader::new(run.0)),
        };
        let server = Server {
            state: Arc::new(Mutex::new(state)),
            paths: Arc::new(paths),
            stop: channel().0,
        };
        (server, context)
    }

    /// The only entry of the run, as soon as it is like this.
    fn entry_when(server: &Server, context: &Context, is_so: impl Fn(&Entry) -> bool) -> Entry {
        // Only so that a broken test does not hang.
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let log = server.state().runs[&context.owner].log.clone();
            assert!(log.running().is_none(), "a wait is no running command");
            if let [entry] = log.entries()
                && is_so(entry)
            {
                return entry.clone();
            }
            assert!(Instant::now() < deadline, "{:?}", log.entries());
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// The same note without the time of its beginning, and with its duration.
    fn assert_ended(wait: &Entry, ended: &Entry, text: &str) {
        assert_eq!((ended.id, ended.since), (wait.id, None));
        assert!(ended.took.is_some());
        assert_eq!(wait.took, None);
        assert_eq!((&*wait.line(), &*ended.line()), (text, text));
    }

    #[test]
    fn a_wait_for_a_turn_has_a_duration_after_it() {
        for is_stopped in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let (server, context) = run(temp.path());
            let turns = Turns::new(&server.paths);
            let config = GlobalConfig {
                max_heavy_commands: 1,
                ..GlobalConfig::default()
            };
            turns.prepare(&config, Path::new("/missing")).unwrap();
            let other = turns.take(true, |_| false).unwrap();
            let wait = thread::scope(|scope| {
                let turn = scope.spawn(|| server.turn(&context, "./check").is_some());
                let wait = entry_when(&server, &context, |entry| entry.since.is_some());
                if is_stopped {
                    server.stop(context.owner, Stop::Interrupt);
                } else {
                    drop(other);
                }
                assert_eq!(turn.join().unwrap(), !is_stopped);
                wait
            });
            let ended = entry_when(&server, &context, |_| true);
            assert_ended(&wait, &ended, "Waits for its turn to run ./check");
        }
    }

    #[test]
    fn a_wait_of_an_agents_command_has_a_duration_after_it() {
        let temp = tempfile::tempdir().unwrap();
        let (server, context) = run(temp.path());
        let file = server.run_directory(context.run).unwrap();
        let file = File::create(file.join(turns::WAITING_FILE)).unwrap();
        file.lock().unwrap();
        let go = temp.path().join("go");
        let mut command = Command::new("sh");
        command.args(["-c", "while [ ! -e \"$1\" ]; do sleep 0.1; done", "sh"]);
        command.arg(&go);
        thread::scope(|scope| {
            let agent = scope.spawn(|| server.supervise(&context, command, "", "log", |_| false));
            let wait = entry_when(&server, &context, |entry| entry.since.is_some());
            file.unlock().unwrap();
            let ended = entry_when(&server, &context, |entry| entry.since.is_none());
            assert_ended(&wait, &ended, "Waits for its turn to run a heavy command");
            fs::write(&go, "").unwrap();
            assert!(agent.join().unwrap().unwrap().unwrap().success());
        });
    }

    #[test]
    fn an_error_while_supervising_ends_the_agent_and_its_children() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path();
        let (server, context) = run(directory);

        let log = directory.join("log");
        let made = start::output(Command::new("mkfifo").arg(&log)).unwrap();
        assert!(made.status.success(), "{made:?}");
        // Opening only one end of a pipe would wait for the other one.
        let reading_end = OpenOptions::new().read(true).write(true).open(&log);
        let reading_end = reading_end.unwrap();
        fs::write(directory.join("alive"), "").unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", AGENT, "sh"]).arg(directory);

        let (error, started) = thread::scope(|scope| {
            // It must not panic, because the agent would then wait for it.
            let breaks_log = scope.spawn(|| {
                let deadline = Instant::now() + Duration::from_secs(60);
                let pids = directory.join("pids");
                while !pids.exists() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(20));
                }
                let pids = fs::read_to_string(pids).unwrap_or_default();
                let pids = pids.split_whitespace().filter_map(|pid| pid.parse().ok());
                let started: Vec<_> = pids
                    .map(|pid: i32| {
                        let group = Pid::from_raw(pid).map(|pid| getpgid(Some(pid)));
                        (pid, group, process::identify(pid as u32))
                    })
                    .collect();
                drop(reading_end);
                fs::write(directory.join("go"), "").map(|()| started)
            });
            let log = log.to_str().unwrap();
            let result = server.supervise(&context, command, "", log, |_| false);
            (result.unwrap_err(), breaks_log.join().unwrap().unwrap())
        });

        assert!(error.0.contains("Broken pipe"), "{error}");
        assert_eq!(started.len(), 2, "the agent did not start its child");
        for (pid, group, process) in started {
            assert_eq!(group, Some(Ok(Pid::from_raw(pid).unwrap())));
            let process = process.unwrap().expect("it was alive before the error");
            let now = process::identify(pid as u32).unwrap();
            assert_ne!(now, Some(process), "it survived");
        }
    }
}
