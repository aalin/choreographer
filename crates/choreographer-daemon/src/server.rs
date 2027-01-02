//! The daemon process: one instance per user, serving clients over a Unix socket.
//!
//! Each connection has a reading and a writing thread. All state sits behind one lock, so
//! commands are handled one at a time.

use crate::adapted;
use crate::agent::{Agent, AgentEvent, Reader, Role};
use crate::architect;
use crate::config::{GlobalConfig, LastValid, ProjectConfig, ProjectConfigs, Provider, Roles};
use crate::conflicts::Choice;
use crate::decisions;
use crate::idea;
use crate::images::{self, Attached};
use crate::instructions::Looked;
use crate::limited::{self, Clock};
use crate::own;
use crate::pause::one_line;
use crate::peer::Peer;
use crate::planner::{self, HANDS_OVER};
use crate::process::{self, Process};
use crate::repository;
use crate::reuse;
use crate::runs::Job;
use crate::so_far::Look;
use crate::store::{
    By, DecidedBy, Owner, RunId, Store, StoredAssignment, StoredProject, Talk, numbered,
};
use crate::supervise::{Active, Changes, Context, OUTPUT, Stop, mark};
use crate::turns::Turns;
use crate::worktree::{self, OutputLimit, Slot};
use crate::{Error, Result, text};
use choreographer_client::Paths;
use choreographer_core::activity::{Entry, Log, What};
use choreographer_core::approach;
use choreographer_core::assignment::{
    Adapted, Assignment, AssignmentId, AssignmentState, Fit, Misfit, Outcome, Review, RunEnd,
    TaskResult, check_decision, check_results,
};
use choreographer_core::finding::FindingReport;
use choreographer_core::graph::{Author, TaskId, listed};
use choreographer_core::limits::Limits;
use choreographer_core::model::Offered;
use choreographer_core::permission::Permission;
use choreographer_core::progress::ProgressReport;
use choreographer_core::project::{
    Intent, MergedWork, Project, ProjectId, ProjectState, ReadyForMain,
};
use choreographer_core::protocol::{
    AgentCall, ClientSettings, Command, ConnectedCall, ControlCall, Event, Hello, Opened, PROTOCOL,
    Reply, Request, ServerMessage, Standing, Welcome, WorkerCall,
};
use choreographer_core::question;
use choreographer_core::scheduler::{self, Candidate, Slots, Work};
use choreographer_core::search::Kind;
use choreographer_core::to_architect;
use choreographer_core::usage::RunKind;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions, Permissions, TryLockError};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{info, warn};

const HISTORY_LENGTH: usize = 200;
/// How often settings, disk space and waiting work are checked without being asked.
const TICK: Duration = Duration::from_secs(5);
const GREETING_TIMEOUT: Duration = Duration::from_secs(5);
/// A client that does not read its messages for this long is disconnected.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// Runs until a client asks for a shutdown. Returns at once if a daemon is already running.
pub fn run(paths: &Paths) -> Result<()> {
    paths.create()?;
    let Some(_lock) = lock(&paths.lock())? else {
        info!("another daemon is already running");
        return Ok(());
    };
    // Leave the terminal's session, so that closing the terminal does not end the daemon.
    // This fails when a shell runs the daemon in the foreground, where it is not wanted.
    let _ = rustix::process::setsid();

    let mut store = Store::open(&paths.database())?;
    recover(&mut store, paths)?;
    let global = LastValid::from(GlobalConfig::load_with_keys(paths.config())?);
    let turns = Turns::new(paths);
    own::keep(paths);
    let turns = own::program().and_then(|us| turns.prepare(&global.config, &us));
    if let Err(error) = turns {
        warn!(%error, "heavy commands do not take turns");
    }
    let state = State {
        store,
        paths: paths.clone(),
        runs: HashMap::new(),
        starts: 0,
        last_starts: HashMap::new(),
        goes_on: Vec::new(),
        fresh_starts: HashSet::new(),
        announced: HashMap::new(),
        merged: HashMap::new(),
        instructions: HashMap::new(),
        told_own_output: HashSet::new(),
        closing: false,
        global,
        projects: ProjectConfigs::default(),
        connections: HashMap::new(),
        writers: Vec::new(),
        next_connection: 0,
        has_old_images: true,
        clock: limited::clock(),
    };
    let (stop, stopped) = channel();
    let server = Server {
        state: Arc::new(Mutex::new(state)),
        paths: Arc::new(paths.clone()),
        stop,
    };

    // Holding the lock means that a socket found here has no owner.
    let socket = paths.socket();
    match fs::remove_file(&socket) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let listener = UnixListener::bind(&socket)?;
    fs::set_permissions(&socket, Permissions::from_mode(0o600))?;
    info!(pid = std::process::id(), "daemon started");

    let accepting = server.clone();
    thread::spawn(move || accepting.accept(&listener));
    let counting = server.clone();
    thread::spawn(move || counting.count_earlier_runs());
    let limiting = server.clone();
    thread::spawn(move || limiting.limit_seen_images());
    let ticking = server.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(TICK);
            ticking.state().reload(&ticking.paths);
            ticking.state().compare_all_permissions();
            ticking.state().announce_changes();
            ticking.state().remove_images();
            ticking.follow_main();
            ticking.compare_all();
            ticking.reconcile();
        }
    });
    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
    ])?;
    let ending = server.stop.clone();
    thread::spawn(move || {
        for _ in signals.forever() {
            let _ = ending.send(());
        }
    });
    let _ = stopped.recv();
    // New clients must not reach a daemon that is about to end.
    fs::remove_file(&socket)?;
    server.stop_all();
    server.disconnect_all();
    info!("daemon stopped");
    Ok(())
}

/// Cleans up after a daemon that was killed: ends its agents and saves their work.
fn recover(store: &mut Store, paths: &Paths) -> Result<()> {
    for (run, owner, process) in store.unfinished_runs()? {
        if let Some(process) = process {
            // There is no connection to these agents any more, so they cannot go on.
            process::terminate(&process::tree(&process)?)?;
        }
        process::terminate(&process::marked(&mark(paths, run))?)?;
        match owner {
            Owner::Assignment(_) => {
                store.end_run(run, &RunEnd::Crashed, None, None)?;
            }
            Owner::Planner(project) if store.is_handover(run)? => {
                store.end_handover(run, project, &RunEnd::Crashed, None, None)?;
            }
            Owner::Planner(project) => {
                store.end_planner_run(run, project, &RunEnd::Crashed, None, None)?;
            }
            Owner::Idea(idea) => {
                store.end_idea_run(run, idea, &RunEnd::Crashed, None, None)?;
            }
            Owner::Architect(talk) => architect::recover(store, run, talk)?,
        }
        warn!(run = run.0, ?owner, "recovered an interrupted run");
    }
    match fs::remove_dir_all(paths.snapshots()) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            warn!(%error, "could not remove old snapshots");
        }
        _ => {}
    }
    for project in store.projects()? {
        let slots = fs::read_dir(paths.worktrees().join(project.id.0.to_string()));
        for slot in slots.into_iter().flatten().flatten() {
            let slot = Slot {
                project: &project.path,
                directory: slot.path(),
            };
            if let Err(error) = slot.release() {
                warn!(%error, slot = %slot.directory.display(), "could not save the work in a slot");
            }
        }
    }
    Ok(())
}

/// Takes the lock that allows only one daemon. The system releases it when the process ends.
fn lock(path: &Path) -> Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

#[derive(Clone)]
pub(crate) struct Server {
    pub(crate) state: Arc<Mutex<State>>,
    pub(crate) paths: Arc<Paths>,
    pub(crate) stop: Sender<()>,
}

pub(crate) struct State {
    pub(crate) store: Store,
    pub(crate) paths: Paths,
    pub(crate) runs: HashMap<Owner, Active>,
    /// How many workers and reviewers this daemon has started.
    starts: u64,
    /// The value of `starts` at each project's last start, to share slots fairly.
    last_starts: HashMap<ProjectId, u64>,
    /// Work that was interrupted for a message, with its worktree. It starts before anything else.
    pub(crate) goes_on: Vec<(AssignmentId, usize)>,
    /// Projects whose user wants the planner to start fresh, until that has ended.
    pub(crate) fresh_starts: HashSet<ProjectId>,
    /// What clients were told last, to notice changes.
    announced: HashMap<ProjectId, Project>,
    /// What waits for the main branch, and the branches for which this was found out.
    pub(crate) merged: HashMap<ProjectId, (Branches, Option<ReadyForMain>)>,
    /// Whether the merged files have instructions for agents.
    pub(crate) instructions: HashMap<ProjectId, Looked>,
    /// Projects whose user was told that their own build output is above the limit.
    told_own_output: HashSet<ProjectId>,
    /// The daemon is about to end, so nothing may start.
    pub(crate) closing: bool,
    /// Runs that go on keep a copy of what they need, so a change applies to new ones.
    pub(crate) global: LastValid<GlobalConfig>,
    pub(crate) projects: ProjectConfigs,
    connections: HashMap<u64, Connection>,
    writers: Vec<JoinHandle<()>>,
    next_connection: u64,
    /// There may be images that nothing needs any more.
    pub(crate) has_old_images: bool,
    /// For limits that reset.
    pub(crate) clock: Clock,
}

/// The name of the main branch, its newest commit and the newest integrated one.
pub(crate) type Branches = (Option<String>, Option<String>, Option<String>);

struct Connection {
    outbox: Sender<ServerMessage>,
    /// The project that this connection keeps active.
    project: Option<ProjectId>,
    /// The unfinished work whose changes it shows.
    look: Option<Look>,
}

impl Server {
    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("a command handler panicked")
    }

    fn accept(&self, listener: &UnixListener) {
        for stream in listener.incoming() {
            let server = self.clone();
            match stream {
                Ok(stream) => {
                    thread::spawn(move || {
                        if let Err(error) = server.serve(stream) {
                            warn!(%error, "connection failed");
                        }
                    });
                }
                Err(error) => {
                    warn!(%error, "could not accept a connection");
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    fn serve(&self, mut stream: UnixStream) -> Result<()> {
        let mut peer = Peer::of(&stream);
        stream.set_read_timeout(Some(GREETING_TIMEOUT))?;
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        let mut lines = BufReader::new(stream.try_clone()?).lines();
        let Some(line) = lines.next().transpose()? else {
            return Ok(());
        };
        let hello: Hello = parse(&line)?;
        let welcome = Welcome {
            protocol: PROTOCOL,
            version: env!("CARGO_PKG_VERSION").into(),
            pid: std::process::id(),
        };
        write_line(&mut stream, &welcome)?;
        if hello.protocol != PROTOCOL {
            return Ok(());
        }
        stream.set_read_timeout(None)?;

        let connection = self.state().connect(stream);
        let result = lines.try_for_each(|line| {
            let request: Request = parse(&line?)?;
            match self.check_sender(&mut peer, &request.command) {
                Ok(()) => self.handle(connection, request),
                Err(Error(message)) => {
                    let (id, result) = (request.id, Reply::Error { message });
                    let answer = ServerMessage::Response { id, result };
                    self.state().send(connection, answer);
                }
            }
            Ok(())
        });
        self.state().disconnect(connection);
        self.reconcile();
        result
    }

    fn handle(&self, connection: u64, request: Request) {
        if let Command::Connected {
            path,
            call: ConnectedCall::Wait(call),
        } = request.command
        {
            self.begin_wait(connection, request.id, path, call);
            return;
        }
        let shutdown = request.command == Command::Shutdown;
        // They change nothing, and some come often: a search with every key that the user types.
        let only_reads = matches!(
            request.command,
            Command::Search { .. }
                | Command::ReadContext { .. }
                | Command::ListFiles { .. }
                | Command::ReadFile { .. }
                | Command::Connected {
                    call: ConnectedCall::Read(_),
                    ..
                }
        );
        let looks = matches!(
            request.command,
            Command::LookAt {
                assignment: Some(_)
            }
        );
        let (state, result) = match request.command {
            Command::Promote { path, commit } => {
                let result = self.promote(&path, &commit);
                (self.state(), result)
            }
            Command::ReadVersions {
                assignment,
                commit,
                files,
            } => {
                let result = self.versions(assignment, commit, &files);
                (self.state(), result)
            }
            Command::ReadSince { assignment, commit } => {
                let result = self.since(assignment, commit);
                (self.state(), result)
            }
            Command::ReadContext { path, of, session } => {
                let result = self.read_context(&path, &of, session);
                (self.state(), result)
            }
            Command::ListFiles { path, known } => {
                let result = self.list_files(&path, known.as_deref());
                (self.state(), result)
            }
            Command::ReadFile { path, file } => {
                let result = self.read_file(&path, file);
                (self.state(), result)
            }
            Command::Connected {
                path,
                call: ConnectedCall::Read(call),
            } => {
                let result = self.read_call(&path, call);
                (self.state(), result)
            }
            command => {
                let mut state = self.state();
                let result = state.execute(connection, command);
                (state, result)
            }
        };
        let result = result.unwrap_or_else(|error| Reply::Error { message: error.0 });
        let id = request.id;
        state.send(connection, ServerMessage::Response { id, result });
        drop(state);
        if looks {
            self.show_changes(connection);
        }
        if shutdown {
            let _ = self.stop.send(());
        } else if !only_reads {
            self.reconcile();
        }
    }

    /// Delivers what is still in the outboxes, and closes all connections.
    fn disconnect_all(&self) {
        let mut state = self.state();
        for connection in state.connections.values() {
            let _ = connection
                .outbox
                .send(ServerMessage::Event(Box::new(Event::ShuttingDown)));
        }
        state.connections.clear();
        state.store.arrived().notify_all();
        let writers = std::mem::take(&mut state.writers);
        drop(state);
        for writer in writers {
            let _ = writer.join();
        }
    }
}

impl State {
    fn connect(&mut self, stream: UnixStream) -> u64 {
        let id = self.next_connection;
        self.next_connection += 1;
        let (outbox, messages) = channel();
        self.writers.retain(|writer| !writer.is_finished());
        self.writers
            .push(thread::spawn(move || deliver(stream, &messages)));
        let connection = Connection {
            outbox,
            project: None,
            look: None,
        };
        self.connections.insert(id, connection);
        id
    }

    pub(crate) fn disconnect(&mut self, id: u64) {
        let Some(connection) = self.connections.remove(&id) else {
            return;
        };
        // It may have waited for events.
        self.store.arrived().notify_all();
        if let Some(project) = connection.project {
            info!(project = project.0, "client left");
            if let Err(error) = self.announce(project) {
                warn!(%error, "could not announce that a client left");
            }
        }
    }

    pub(crate) fn execute(&mut self, connection: u64, command: Command) -> Result<Reply> {
        match command {
            Command::Open { path } => self.open(connection, &path),
            Command::Status { path } => {
                let projects = match path {
                    Some(path) => vec![self.locate(&path)?],
                    None => self.store.projects()?,
                };
                let projects = projects.iter().map(|project| self.view(project));
                let projects = projects.collect::<Result<_>>()?;
                let theme = self.global.config.theme.clone();
                Ok(Reply::Projects { projects, theme })
            }
            Command::Pause { path } => self.change_intent(&path, Intent::Pause, "Paused"),
            Command::Resume { path } => self.change_intent(&path, Intent::Run, "Resumed"),
            Command::Stop { path } => self.change_intent(&path, Intent::Stop, "Stopped"),
            Command::Trust { path, commands } => {
                let project = self.locate(&path)?;
                if commands != self.project_config(&project.path)?.config.commands() {
                    self.announce(project.id)?;
                    let message = "choreographer.toml has changed. Look at its commands again.";
                    return Err(Error(message.into()));
                }
                self.store.trust(project.id, &commands)?;
                self.log(project.id, "Trusted the commands in choreographer.toml")?;
                self.announce(project.id)?;
                Ok(Reply::Done)
            }
            Command::ConfirmPermission { path, permission } => {
                self.confirm_permission(&path, permission)?;
                Ok(Reply::Done)
            }
            Command::RevokePermission { path, permission } => {
                self.revoke_permission(&path, permission)?;
                Ok(Reply::Done)
            }
            Command::SeePermissions { path, permissions } => {
                self.see_permissions(&path, &permissions)?;
                Ok(Reply::Done)
            }
            Command::Move { from, to } => {
                let to = repository::resolve(&to)?;
                let project = self
                    .store
                    .find_project(&from)?
                    .ok_or_else(|| Error(format!("{} is not a known project", from.display())))?;
                if from.exists() {
                    return Err(Error(format!("{} still exists", from.display())));
                }
                self.store.move_project(project.id, &to)?;
                self.log(project.id, &format!("Moved from {}", from.display()))?;
                self.announce(project.id)?;
                Ok(Reply::Done)
            }
            Command::AddTask {
                path,
                title,
                description,
            } => {
                let title = title.trim();
                if title.is_empty() || title.contains('\n') {
                    return Err(Error("a task needs a title of one line".into()));
                }
                let project = self.locate(&path)?;
                let approaches = self.global.config.approach_first;
                let description = description.trim();
                let store = &mut self.store;
                let id = store.add_task(project.id, title, description, approaches)?;
                self.assignment_changed(id, &format!("Added \"{title}\""))?;
                Ok(Reply::Done)
            }
            Command::Answer {
                assignment,
                question,
                answers,
            } => {
                let store = &mut self.store;
                store.answer(assignment, question, &answers, By::User)?;
                self.assignment_changed(assignment, "Answered")?;
                Ok(Reply::Done)
            }
            Command::ApproveApproach {
                assignment,
                version,
                answers,
            } => {
                let store = &mut self.store;
                store.approve_approach(assignment, version, &answers, By::User)?;
                self.assignment_changed(assignment, "You approved the approach")?;
                Ok(Reply::Done)
            }
            Command::CommentApproach {
                assignment,
                version,
                comment,
                answers,
            } => {
                let store = &mut self.store;
                store.comment_approach(assignment, version, &comment, &answers, By::User)?;
                self.assignment_changed(assignment, "You commented on the approach")?;
                Ok(Reply::Done)
            }
            Command::Cancel { assignment } => {
                self.cancel(assignment)?;
                Ok(Reply::Done)
            }
            Command::RejectWork { assignment, reason } => {
                self.reject_work(assignment, &reason)?;
                Ok(Reply::Done)
            }
            Command::PauseWork { assignment, reason } => {
                self.pause_work(assignment, Author::User, &reason)?;
                Ok(Reply::Done)
            }
            Command::ResumeWork { assignment } => {
                self.resume_work(assignment, Author::User)?;
                Ok(Reply::Done)
            }
            Command::MessageWorker { assignment, text } => {
                self.message_worker(assignment, Author::User, None, &text)?;
                Ok(Reply::Done)
            }
            Command::Retry { assignment } => {
                self.retry(assignment, "Trying again")?;
                Ok(Reply::Done)
            }
            Command::ReadReview { assignment } => {
                let review = self.review(assignment)?;
                Ok(Reply::Review(Box::new(review)))
            }
            Command::LookAt { assignment } => {
                if let Some(id) = assignment {
                    self.store.assignment(id)?;
                }
                if let Some(connection) = self.connections.get_mut(&connection) {
                    connection.look = assignment.map(Look::new);
                }
                Ok(Reply::Done)
            }
            Command::Approve { assignment, commit } => {
                self.store.review(assignment, &commit, None, By::User)?;
                self.assignment_changed(assignment, "Approved")?;
                Ok(Reply::Done)
            }
            Command::RequestChanges {
                assignment,
                commit,
                comment,
            } => {
                let comment = comment.trim();
                if comment.is_empty() {
                    return Err(Error("say what has to change".into()));
                }
                self.store
                    .review(assignment, &commit, Some(comment), By::User)?;
                self.keep_reviewed(assignment, &commit)?;
                // Whether the old state still fits does not matter any more.
                self.stop_check(assignment);
                self.assignment_changed(assignment, "Needs changes")?;
                Ok(Reply::Done)
            }
            Command::Activity { assignment } => {
                let active = self.runs.get(&Owner::Assignment(assignment));
                let since = active.map(|active| active.changed);
                Ok(Reply::Activity {
                    assignment,
                    entries: self.activity(assignment)?.into_entries(),
                    since,
                })
            }
            Command::Tell { path, text, images } => {
                let text = text.trim();
                if text.is_empty() && images.is_empty() {
                    return Err(Error("the message is empty".into()));
                }
                let project = self.locate(&path)?;
                if let Some(question) = to_architect::question(text) {
                    let talk = Talk::Planner(project.id);
                    return self.user_asks_architect(project.id, talk, question, &images);
                }
                let images = self.keep_images(project.id, &images)?;
                let message = self.store.tell(project.id, text, &images)?;
                self.publish(project.id, Event::Chat { message });
                Ok(Reply::Done)
            }
            Command::StartFresh { path } => {
                self.ask_fresh_start(&path)?;
                Ok(Reply::Done)
            }
            Command::StopArchitect { path, idea } => {
                let project = self.locate(&path)?.id;
                self.stop_architect(project, idea)
            }
            Command::TryNow { path } => {
                let project = self.locate(&path)?.id;
                self.try_now(project)?;
                Ok(Reply::Done)
            }
            Command::AskForInstructions { path } => {
                self.ask_for_instructions(&path)?;
                Ok(Reply::Done)
            }
            Command::DismissInstructions { path } => {
                self.dismiss_instructions(&path)?;
                Ok(Reply::Done)
            }
            Command::AnswerPlanner {
                path,
                question,
                answers,
            } => {
                let project = self.locate(&path)?.id;
                let store = &mut self.store;
                let message = store.answer_planner(project, question, &answers, By::User)?;
                self.questions_changed(project, message)?;
                Ok(Reply::Done)
            }
            Command::DismissQuestion { path, question } => {
                let project = self.locate(&path)?.id;
                let message = self.store.dismiss(project, question)?;
                self.questions_changed(project, message)?;
                Ok(Reply::Done)
            }
            Command::StartIdea { path, text, images } => {
                let project = self.locate(&path)?.id;
                self.start_idea(project, &text, &images)
            }
            Command::TellIdea {
                path,
                idea,
                text,
                images,
            } => {
                let project = self.locate(&path)?.id;
                self.tell_idea(project, idea, &text, &images)
            }
            Command::AnswerIdea {
                path,
                idea,
                question,
                answers,
            } => {
                let project = self.locate(&path)?.id;
                self.answer_idea(project, idea, question, &answers, By::User)
            }
            Command::DismissIdeaQuestion {
                path,
                idea,
                question,
            } => {
                let project = self.locate(&path)?.id;
                self.dismiss_in_idea(project, idea, question)
            }
            Command::CloseIdea { path, idea } => {
                let project = self.locate(&path)?.id;
                self.close_idea(project, idea)
            }
            Command::PlanIdea { path, idea, draft } => {
                let project = self.locate(&path)?.id;
                self.plan_idea(project, idea, &draft)
            }
            Command::ReopenIdea { path, idea } => {
                let project = self.locate(&path)?.id;
                self.reopen_idea(project, idea)
            }
            Command::ReadIdea { path, idea } => {
                let project = self.locate(&path)?.id;
                self.read_idea(project, idea)
            }
            Command::Accept { proposal, revision } => {
                self.accept_proposal(proposal, revision, DecidedBy::User)?;
                Ok(Reply::Done)
            }
            Command::Reject { proposal, comment } => {
                self.reject_proposal(proposal, comment.trim(), DecidedBy::User)?;
                Ok(Reply::Done)
            }
            Command::HandOver { proposal, revision } => {
                self.hand_to_architect(proposal, revision)?;
                Ok(Reply::Done)
            }
            Command::HandOverQuestion { path, question } => {
                let project = self.locate(&path)?.id;
                self.hand_question_to_architect(project, question)?;
                Ok(Reply::Done)
            }
            Command::MoveTask { path, task, before } => {
                let project = self.locate(&path)?.id;
                // The planner reads about it in its next turn, but is not woken: every turn
                // costs money, and the user may move many tasks in a row.
                if let Some(moved) = self.store.move_task(project, task, before)? {
                    self.log(project, &format!("You {moved}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::HoldTask { path, task, reason } => {
                let project = self.locate(&path)?.id;
                if let Some(held) = self.store.hold_task(project, task, &reason)? {
                    self.log(project, &format!("You {held}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::UngroupTasks { path, task } => {
                let project = self.locate(&path)?.id;
                if let Some(done) = self.store.ungroup_tasks(project, task)? {
                    self.log(project, &format!("You {done}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::ReleaseTask { path, task } => {
                let project = self.locate(&path)?.id;
                if let Some(released) = self.store.release_task(project, task)? {
                    self.log(project, &format!("You {released}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::ChooseModel { path, task, model } => {
                let project = self.locate(&path)?.id;
                if let Some(name) = &model {
                    self.global.config.offered_model(name)?;
                }
                if let Some(chose) = self.store.choose_model(project, task, model)? {
                    self.log(project, &format!("You {chose}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::SetApproachFirst {
                path,
                task,
                is_wanted,
            } => {
                let project = self.locate(&path)?.id;
                if let Some(done) = self.store.set_approach_first(project, task, is_wanted)? {
                    self.log(project, &format!("You {done}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::ChangeImages {
                path,
                task,
                add,
                remove,
            } => {
                let project = self.locate(&path)?.id;
                let add = self.keep_images(project, &add)?;
                // Also if this fails, because the new ones are stored already.
                self.has_old_images = true;
                if let Some(changed) = self.store.change_images(project, task, &add, &remove)? {
                    self.log(project, &format!("You {changed}"))?;
                    self.plan_changed(project)?;
                }
                Ok(Reply::Done)
            }
            Command::ReadPlan { path } => {
                let project = self.locate(&path)?;
                Ok(Reply::Plan(Box::new(self.plan(project.id)?)))
            }
            Command::ReadStanding { path } => {
                let project = self.locate(&path)?;
                Ok(Reply::Standing(Box::new(Standing {
                    project: self.view(&project)?,
                    plan: self.plan(project.id)?,
                    assignments: self.shown_assignments(project.id)?,
                })))
            }
            Command::ReadUsage { path } => {
                let project = self.locate(&path)?.id;
                Ok(Reply::Usage(Box::new(self.store.spending(project)?)))
            }
            Command::ListSeen { path, of } => {
                let project = self.locate(&path)?.id;
                let images = self.store.seen_images(project, of)?;
                Ok(Reply::Seen { images })
            }
            Command::ListSettled { path, before } => {
                self.list_settled(self.locate(&path)?.id, before)
            }
            Command::MarkSettledRead { path, read } => {
                let project = self.locate(&path)?.id;
                self.mark_settled_read(project, read)
            }
            Command::Search { path, text } => {
                let hits = self.store.search(self.locate(&path)?.id, &text)?;
                Ok(Reply::Hits { text, hits })
            }
            Command::ReadFound { path, kind, id } => {
                let project = self.locate(&path)?.id;
                Ok(match kind {
                    Kind::Conversation => Reply::Messages(self.store.chat_around(project, id)?),
                    _ => Reply::Found(self.store.found(project, kind, id)?),
                })
            }
            Command::Agent { token, call } => self.agent_call(&token, call),
            Command::Connected { path, call } => {
                let project = self.locate(&path)?.id;
                let text = match call {
                    ConnectedCall::Plan(call) => {
                        self.plan_call(project, Author::Mcp, None, call)?
                    }
                    ConnectedCall::Talk(call) => self.talk_call(project, call)?,
                    ConnectedCall::Control(call) => self.control_call(&path, project, call)?,
                    ConnectedCall::Signed { agent, call } => {
                        self.signed_call(project, &agent, call)?
                    }
                    ConnectedCall::Read(_) | ConnectedCall::Wait(_) => {
                        unreachable!("it runs without the lock")
                    }
                };
                Ok(Reply::Text { text })
            }
            Command::Promote { .. }
            | Command::ReadVersions { .. }
            | Command::ReadSince { .. }
            | Command::ReadContext { .. }
            | Command::ListFiles { .. }
            | Command::ReadFile { .. } => {
                unreachable!("it runs without the lock")
            }
            Command::Shutdown => {
                info!("shutdown requested");
                Ok(Reply::Done)
            }
        }
    }

    pub(crate) fn sync(&mut self, project: ProjectId, main: &str, commit: &str) -> Result<()> {
        if !self.store.needs_sync(project, commit)? {
            return Ok(());
        }
        let id = self.store.sync(project, main, commit)?;
        self.assignment_changed(id, "New commits were found")
    }

    /// Finished work with everything that a reviewer needs.
    pub(crate) fn review(&self, id: AssignmentId) -> Result<Review> {
        let work = self.store.assignment(id)?;
        let (Some(base), Some(commit)) = (work.base, work.commit) else {
            return Err(Error("this work has no changes yet".into()));
        };
        let project = self.store.project(work.project)?;
        let last = self.store.last_reviewed(id)?;
        Ok(Review {
            assignment: id,
            // A merge cannot be compared.
            was_reviewed: work.merges.is_none() && last.is_some_and(|last| last != commit),
            diff: worktree::diff(&project.path, &base, &commit)?,
            commit,
            checks: work.checks,
        })
    }

    pub(crate) fn cancel(&mut self, id: AssignmentId) -> Result<()> {
        if let Some(active) = self.runs.get_mut(&Owner::Assignment(id)) {
            // The next reconciliation ends the process, and the run then ends as cancelled.
            active.stop = Some(Stop::Cancel);
            return Ok(());
        }
        self.store.cancel(id)?;
        self.assignment_changed(id, "Cancelled")?;
        self.work_ended(id, &RunEnd::Cancelled)
    }

    /// Cancels finished work for the user and puts its tasks on hold, in one step.
    fn reject_work(&mut self, id: AssignmentId, reason: &str) -> Result<()> {
        let reason = one_line(reason);
        let active = self.runs.get_mut(&Owner::Assignment(id));
        let stop = active.as_ref().and_then(|active| active.stop.as_ref());
        if stop == Some(&Stop::Cancel) {
            return Err(Error("this work is being cancelled".into()));
        }
        self.store.reject_work(id, &reason)?;
        if let Some(active) = active {
            // It only checks whether the work still fits. An interrupted check changes nothing.
            active.stop.get_or_insert(Stop::Interrupt);
        }
        let assignment = self.store.assignment(id)?;
        let tasks = self.tasks_of(&assignment)?;
        let title = &assignment.shown.title;
        let mut done = match &*tasks {
            [] => format!("You rejected the work \"{title}\""),
            tasks => format!("You rejected the work on {}", numbered(tasks)),
        };
        if !reason.is_empty() {
            done += &format!(": {reason}");
        }
        self.log(assignment.project, &done)?;
        self.assignment_updated(id)?;
        if tasks.is_empty() {
            return Ok(());
        }
        self.tell_planner(assignment.project, &rejected(&tasks, title, &reason))
    }

    fn retry(&mut self, id: AssignmentId, what: &str) -> Result<()> {
        self.store.retry(id)?;
        self.assignment_changed(id, what)
    }

    /// Does what a connected agent asked for, and tells it the effect.
    fn control_call(
        &mut self,
        path: &Path,
        project: ProjectId,
        call: ControlCall,
    ) -> Result<String> {
        match call {
            ControlCall::PauseProject => {
                let what = "A connected agent paused the project";
                self.change_intent(path, Intent::Pause, what)?;
                Ok(
                    "The project is paused: current runs finish, and no new ones start until it \
                    is resumed."
                        .into(),
                )
            }
            ControlCall::ResumeProject => {
                let what = "A connected agent resumed the project";
                self.change_intent(path, Intent::Run, what)?;
                let project = self.view(&self.store.project(project)?)?;
                Ok(if project.clients == 0 {
                    "The project is resumed, but nothing starts until the user opens it in the \
                     TUI or the web app, because no client is connected."
                } else {
                    "The project is resumed, and new runs may start."
                }
                .into())
            }
            ControlCall::StopProject => {
                let what = "A connected agent stopped the project";
                self.change_intent(path, Intent::Stop, what)?;
                Ok(
                    "The project is stopped: its running processes are being ended and their \
                    work is kept. It stays stopped until the user opens it in the TUI, taps \
                    \"Start\" in the web app, or it is resumed."
                        .into(),
                )
            }
            ControlCall::CancelWork { assignment } => {
                self.require_permission(project, Permission::RetryAndCancelWork)?;
                self.assignment_of(project, assignment)?;
                let is_running = self.runs.contains_key(&Owner::Assignment(assignment));
                self.cancel(assignment)?;
                let id = assignment.0;
                let name = self.work_name(assignment)?;
                self.log(project, &format!("{name}: Cancelled by a connected agent"))?;
                Ok(if is_running {
                    format!(
                        "Assignment {id} is being stopped, and its task is open again without a \
                         specification when the run has ended."
                    )
                } else {
                    format!(
                        "Assignment {id} is cancelled, and its task is open again without a \
                         specification."
                    )
                })
            }
            ControlCall::RetryWork { assignment } => {
                self.require_permission(project, Permission::RetryAndCancelWork)?;
                self.assignment_of(project, assignment)?;
                self.retry(assignment, "Trying again for a connected agent")?;
                let state = self.view(&self.store.project(project)?)?.state;
                let when = if state.may_start_runs() {
                    "when a worker is free".into()
                } else {
                    format!("when the project is active again (it is {state} now)")
                };
                Ok(format!(
                    "Assignment {} is queued and continues {when}.",
                    assignment.0
                ))
            }
        }
    }

    fn open(&mut self, connection: u64, path: &Path) -> Result<Reply> {
        let root = repository::resolve(path)?;
        let is_new = self.store.find_project(&root)?.is_none();
        let project = self.store.project_at(&root)?;
        if is_new {
            self.log(project.id, &format!("Added {}", root.display()))?;
        }
        let intent = project.intent.after_client_opened();
        if intent != project.intent {
            self.store.set_intent(project.id, intent)?;
            self.log(project.id, "Started again after a stop")?;
        }
        let previous = self
            .connections
            .get_mut(&connection)
            .and_then(|connection| connection.project.replace(project.id));
        if let Some(previous) = previous.filter(|previous| *previous != project.id) {
            self.announce(previous)?;
        }
        info!(project = project.id.0, "client opened a project");
        self.announce(project.id)?;

        let project = self.store.project(project.id)?;
        let planner = self.runs.get(&Owner::Planner(project.id));
        let planner_now = planner.and_then(|active| active.writing.now());
        let planner_text = planner.map_or("", |active| active.writing.text()).into();
        Ok(Reply::Opened(Box::new(Opened {
            project: self.view(&project)?,
            assignments: self.shown_assignments(project.id)?,
            history: self.store.history(project.id, HISTORY_LENGTH)?,
            plan: self.plan(project.id)?,
            chat: self.store.chat(project.id, HISTORY_LENGTH)?,
            planner_read: self.store.planner_read(project.id)?,
            questions: self.store.open_questions(project.id)?,
            ideas: self.store.ideas(project.id)?,
            unread_settled: self.store.unread_settled(project.id)?,
            planner_activity: self.planner_activity(project.id),
            planner_now,
            planner_text,
            limits: self.store.limits(self.global.config.provider)?,
            settings: self.client_settings(),
        })))
    }

    fn change_intent(&mut self, path: &Path, intent: Intent, message: &str) -> Result<Reply> {
        let project = self.locate(path)?;
        if project.intent != intent {
            self.store.set_intent(project.id, intent)?;
            self.log(project.id, message)?;
            self.announce(project.id)?;
        }
        Ok(Reply::Done)
    }

    /// Finds a known project. It must stay reachable when its directory is gone, so that it
    /// can still be stopped.
    pub(crate) fn locate(&self, path: &Path) -> Result<StoredProject> {
        // Clients usually send the path that they got from us, which needs no git.
        if let Some(project) = self.store.find_project(path)? {
            return Ok(project);
        }
        let root = repository::resolve(path).unwrap_or_else(|_| path.to_owned());
        self.store.find_project(&root)?.ok_or_else(|| unknown(path))
    }

    pub(crate) fn view(&self, project: &StoredProject) -> Result<Project> {
        let clients = self.connections.values();
        let clients = clients.filter(|c| c.project == Some(project.id)).count();
        let runs = self
            .runs
            .values()
            .filter(|run| run.project == project.id && run.slot.is_some())
            .count();
        // Merging and planning also have to end before the project is idle.
        let busy = self
            .runs
            .values()
            .filter(|run| run.project == project.id)
            .count();
        let planning = self.runs.contains_key(&Owner::Planner(project.id));
        let loaded = self.settings_in_use(project);
        let (
            LastValid {
                config, mistake, ..
            },
            problem,
        ) = match loaded {
            Ok(valid) => (valid, None),
            Err(error) => (LastValid::new(ProjectConfig::default()), Some(error.0)),
        };
        let mistakes = self.global.mistake.iter().cloned().chain(mistake).collect();
        let problem = problem.or_else(|| self.disk_problem());
        let untrusted = config.untrusted(&project.trusted_commands);
        let mut view = Project {
            id: project.id,
            path: project.path.clone(),
            state: ProjectState::new(project.intent, clients, busy),
            clients,
            runs,
            planning,
            architect_since: self
                .store
                .waits_for_architect(Talk::Planner(project.id))?
                .map(|waiting| waiting.since),
            planner_model: self.store.planner_model(project.id)?,
            planner_session: self.planner_session(project.id)?,
            usage: self.store.project_usage(project.id)?,
            max_workers: config.max_workers.min(self.global.config.max_workers),
            all_busy: self.used_slots() >= self.global.config.max_workers,
            problem,
            held_by_limits: Vec::new(),
            mistakes,
            untrusted,
            ready_for_main: self
                .merged
                .get(&project.id)
                .and_then(|(_, ready)| ready.clone().map(Box::new)),
            lacks_instructions: self.lacks_instructions(project),
            permissions: self.permissions(project)?,
            theme: config.theme,
            has_architect: Some(self.architect_agent(project.id)?.is_some()),
        };
        view.held_by_limits = self.held_by_limits(&view)?;
        Ok(view)
    }

    pub(crate) fn log(&mut self, project: ProjectId, message: &str) -> Result<()> {
        info!(project = project.0, message);
        let entry = self.store.log(project, message)?;
        self.publish(project, Event::Logged { entry });
        Ok(())
    }

    /// Says once for each project that the user's own build output is above the limit.
    pub(crate) fn report_own_output(&mut self, project: ProjectId, problem: &str) -> Result<()> {
        if self.told_own_output.insert(project) {
            self.log(project, problem)?;
        }
        Ok(())
    }

    pub(crate) fn announce(&mut self, id: ProjectId) -> Result<()> {
        let project = self.view(&self.store.project(id)?)?;
        self.announced.insert(id, project.clone());
        self.publish(id, Event::ProjectChanged { project });
        Ok(())
    }

    /// Reads the global settings again. What runs already goes on as it started.
    pub(crate) fn reload(&mut self, paths: &Paths) {
        let before = self.global.config.clone();
        let file = paths.config();
        self.global.update(GlobalConfig::load_with_keys(file), file);
        let now = &self.global.config;
        if *now == before {
            return;
        }
        info!("the global settings have changed");
        if now.max_heavy_commands != before.max_heavy_commands
            || now.heavy_commands != before.heavy_commands
        {
            let turns = Turns::new(paths);
            let changed = own::program().and_then(|us| turns.change(now, &us));
            if let Err(error) = changed {
                warn!(%error, "could not change the turns of heavy commands");
            }
        }
        if now.provider != before.provider {
            match self.store.limits(now.provider) {
                Ok(limits) => self.publish_to_all(&Event::LimitsChanged { limits }),
                Err(error) => warn!(%error, "could not read the limits of the provider"),
            }
        }
        let settings = self.client_settings();
        self.publish_to_all(&Event::SettingsChanged { settings });
    }

    /// The settings of a project for somebody who looks at them. Fails if nothing can start.
    pub(crate) fn settings_in_use(
        &self,
        project: &StoredProject,
    ) -> Result<LastValid<ProjectConfig>> {
        if !project.path.is_dir() {
            let path = project.path.display();
            return Err(Error(format!("{path} no longer exists")));
        }
        self.project_config(&project.path)
    }

    /// The settings of a project. See [`ProjectConfigs::load`].
    pub(crate) fn project_config(&self, project: &Path) -> Result<LastValid<ProjectConfig>> {
        self.projects.load(project, self.global.config.provider)
    }

    /// The same at this moment. See [`ProjectConfigs::now`].
    pub(crate) fn project_config_now(&self, project: &Path) -> Result<ProjectConfig> {
        self.projects.now(project, self.global.config.provider)
    }

    fn roles(&self, project: ProjectId) -> Result<Roles> {
        let path = self.store.project(project)?.path;
        Ok(self.projects.roles(&path, self.global.config.provider))
    }

    /// The agent of a role in a project. See [`GlobalConfig::agent`].
    pub(crate) fn agent(
        &self,
        project: ProjectId,
        role: Role,
        chosen: Option<&Offered>,
    ) -> Result<Agent> {
        let roles = self.roles(project)?;
        Ok(self.global.config.agent(&roles, role, chosen))
    }

    /// The agent that resolves conflicts in a project, if there is one only for that.
    pub(crate) fn conflicts_agent(&self, project: ProjectId) -> Result<Option<Agent>> {
        Ok(self.global.config.conflicts_agent(&self.roles(project)?))
    }

    /// The architect of a project, if it has one.
    pub(crate) fn architect_agent(&self, project: ProjectId) -> Result<Option<Agent>> {
        Ok(self.global.config.architect_agent(&self.roles(project)?))
    }

    fn client_settings(&self) -> ClientSettings {
        ClientSettings {
            notifications: self.global.config.notifications,
            animations: self.global.config.animations,
            focus_mode: self.global.config.focus_mode,
            has_architect: self.global.config.roles.architect.is_some(),
            models: self.global.config.offered_models().to_vec(),
            approach_first: self.global.config.approach_first,
            theme: self.global.config.theme.clone(),
        }
    }

    /// Tells clients about changes that nobody asked for, such as an edited settings file.
    pub(crate) fn announce_changes(&mut self) {
        for id in self.open_projects() {
            let project = self.store.project(id);
            let Ok(project) = project.and_then(|project| self.view(&project)) else {
                continue;
            };
            if self.announced.get(&id) != Some(&project)
                && let Err(error) = self.announce(id)
            {
                warn!(%error, "could not announce a change");
            }
        }
    }

    pub(crate) fn open_projects(&self) -> Vec<ProjectId> {
        let projects = self.connections.values().filter_map(|c| c.project);
        let mut projects: Vec<_> = projects.collect();
        projects.sort();
        projects.dedup();
        projects
    }

    fn disk_problem(&self) -> Option<String> {
        let space = rustix::fs::statvfs(self.paths.home()).ok()?;
        let free = space.f_bavail * space.f_frsize / 1_000_000_000;
        let min = self.global.config.min_free_disk_gb;
        (free < min).then(|| {
            format!("Only {free} GB of disk space is free. New work starts when it is {min} GB.")
        })
    }

    fn shown_assignments(&self, project: ProjectId) -> Result<Vec<Assignment>> {
        let assignments = self.store.assignments(project)?.into_iter();
        Ok(assignments.map(|assignment| assignment.shown).collect())
    }

    /// Records what happened to an assignment and tells the clients.
    pub(crate) fn assignment_changed(&mut self, id: AssignmentId, what: &str) -> Result<()> {
        let assignment = self.store.assignment(id)?;
        let name = self.work_name(id)?;
        self.log(assignment.project, &format!("{name}: {what}"))?;
        self.assignment_updated(id)
    }

    /// Tells the clients about an assignment without an entry in the history.
    pub(crate) fn assignment_updated(&mut self, id: AssignmentId) -> Result<()> {
        self.stop_taken_back()?;
        let assignment = self.store.assignment(id)?;
        self.forget_reviewed(&assignment)?;
        self.publish(
            assignment.project,
            Event::AssignmentChanged {
                assignment: assignment.shown,
            },
        );
        // The state of its task may have changed too.
        self.plan_changed(assignment.project)?;
        self.announce(assignment.project)
    }

    /// The tasks of the plan that an assignment belongs to, in the order of the work.
    fn tasks_of(&self, work: &StoredAssignment) -> Result<Vec<TaskId>> {
        let (_, graph) = self.store.graph(work.project)?;
        let tasks = work.tasks.iter().map(|task| task.id);
        // New commits on the main branch are not part of the plan.
        Ok(tasks.filter(|id| graph.task(*id).is_some()).collect())
    }

    /// The work with these numbers. Commits can also name tasks that this project does not have,
    /// for example of another installation.
    pub(crate) fn merged_work(&self, id: ProjectId, tasks: &[TaskId]) -> Result<Vec<MergedWork>> {
        let assignments = self.store.task_assignments(id)?;
        let (_, graph) = self.store.graph(id)?;
        let work = tasks.iter().filter_map(|task| {
            let assignment = *assignments.get(task)?;
            Some(match graph.task(*task) {
                Some(planned) => Ok(MergedWork {
                    assignment,
                    task: Some(*task),
                    title: planned.title.clone(),
                }),
                None => self.store.assignment(assignment).map(|work| MergedWork {
                    assignment,
                    task: None,
                    title: work.shown.title,
                }),
            })
        });
        work.collect()
    }

    /// What the log calls an assignment. The user knows tasks, not the numbers of assignments.
    fn work_name(&self, id: AssignmentId) -> Result<String> {
        let assignment = self.store.assignment(id)?;
        Ok(match &*self.tasks_of(&assignment)? {
            [] => assignment.shown.title,
            [task] => format!("Task {}", task.0),
            tasks => format!("Tasks {}", listed(tasks)),
        })
    }

    /// Tells the planner how work ended.
    pub(crate) fn work_ended(&mut self, id: AssignmentId, end: &RunEnd) -> Result<()> {
        let assignment = self.store.assignment(id)?;
        let tasks = self.tasks_of(&assignment)?;
        let name = match &*tasks {
            [] => return Ok(()),
            [task] => format!("Task {} ({})", task.0, assignment.shown.title),
            tasks => format!("The group of tasks {}", listed(tasks)),
        };
        let has_ended = assignment.shown.state == AssignmentState::Done;
        let undone = assignment.shown.group.iter();
        let undone = undone.filter(|m| has_ended && m.result == Some(TaskResult::NotDone));
        let undone: Vec<_> = undone.map(|member| member.task).collect();
        let mut summary = assignment.shown.summary.unwrap_or_default();
        if undone.is_empty() && matches!(end, RunEnd::Merged | RunEnd::Submitted) {
            summary = planner::report(&summary);
        }
        let outcome = assignment.shown.outcome;
        let decision = planner::decision(assignment.shown.decision.as_deref(), outcome);
        let what = match (end, assignment.shown.state, outcome) {
            (RunEnd::Merged, ..) => {
                format!("is merged.{decision}The worker reports: {summary}")
            }
            (RunEnd::Submitted, _, Some(Outcome::NoChange)) => {
                format!("needed no change.{decision}The worker reports: {summary}")
            }
            (RunEnd::Submitted, ..) => {
                format!("is finished.{decision}The result: {summary}")
            }
            (RunEnd::Cancelled, ..) if tasks.len() > 1 => {
                "was cancelled and is dissolved. Its tasks are open again and have no \
                 specifications"
                    .into()
            }
            (RunEnd::Cancelled, ..) => {
                "was cancelled. It is open again and has no specification".into()
            }
            (_, AssignmentState::Failed, _) => {
                format!("failed, and the user has to retry or cancel it: {summary}")
            }
            _ => return Ok(()),
        };
        let mut text = format!("{name} {what}");
        if !undone.is_empty() {
            text += &format!(
                "\n\nNot done: {}. The report says why. This is open again without a \
                 specification, and what depends on it keeps waiting.",
                listed(&undone)
            );
        }
        if has_ended && let Some(more) = self.completed_milestones(assignment.project, &tasks)? {
            text += &format!("\n\n{more}");
        }
        self.tell_planner(assignment.project, &text)
    }

    /// The unfinished work whose changes a client shows.
    pub(crate) fn look(&self, connection: u64) -> Option<&Look> {
        self.connections.get(&connection)?.look.as_ref()
    }

    pub(crate) fn set_changes(&mut self, owner: Owner, changes: Changes) {
        if let Some(active) = self.runs.get_mut(&owner) {
            active.changes = changes;
        }
    }

    pub(crate) fn set_process(&mut self, owner: Owner, process: &Process) -> Result<()> {
        let active = self.runs.get_mut(&owner).expect("the run has not ended");
        active.process = Some(process.clone());
        // A run can have several processes: first the setup commands, then the agent.
        active.stopping = false;
        self.store.set_process(active.run, process)
    }

    pub(crate) fn end_run(
        &mut self,
        id: AssignmentId,
        end: &RunEnd,
        report: Option<&WorkerCall>,
        cost_usd: Option<f64>,
    ) -> Result<()> {
        if *end == RunEnd::Incomplete {
            // The turn ended normally, so the worker has read what it was told.
            self.reacted(Owner::Assignment(id));
        }
        let Some(mut active) = self.runs.remove(&Owner::Assignment(id)) else {
            return Ok(());
        };
        // A turn that ended just before it was interrupted needs no reminder. It goes on anyway.
        let is_for_message = active.stop == Some(Stop::Message)
            && matches!(end, RunEnd::Interrupted | RunEnd::Incomplete);
        let end = if is_for_message {
            &RunEnd::Interrupted
        } else {
            end
        };
        // It can be cancelled while an interrupted run is cleaned up, and must not start again.
        let is_cancelled = matches!(end, RunEnd::Interrupted | RunEnd::LimitReached)
            && active.stop == Some(Stop::Cancel);
        let end = if is_cancelled {
            &RunEnd::Cancelled
        } else {
            end
        };
        for entry in active.log.close() {
            let entry = Box::new(entry);
            let assignment = id;
            self.publish(active.project, Event::Activity { assignment, entry });
        }
        let question = self.store.end_run(active.run, end, report, cost_usd)?;
        if active.checking && matches!(end, RunEnd::Interrupted | RunEnd::Crashed) {
            // It starts again by itself.
            return self.assignment_updated(id);
        }
        if is_for_message {
            self.goes_on.extend(active.slot.map(|slot| (id, slot)));
            return self.assignment_updated(id);
        }
        if active.was_paused && *end == RunEnd::Interrupted {
            return self.assignment_updated(id);
        }
        if let Some(message) = question {
            self.publish(active.project, Event::Chat { message });
        }
        let message = match end {
            // It took the place of a second approval, so the history says how it ended.
            end if active.role == Role::Comparer && *end != RunEnd::LimitReached => {
                comparison_message(end, &active)
            }
            RunEnd::LimitReached => self.limit_message(active.project, id)?,
            RunEnd::Submitted => "Finished".into(),
            RunEnd::Adapted(adapted) => adapted_message(adapted),
            RunEnd::ForReview { by_agent: true } => "Finished, and an agent reviews it".into(),
            RunEnd::ForReview { by_agent: false } => "Finished and waits for your review".into(),
            RunEnd::StillFails { command, .. } => {
                format!("Finished, but a check failed again: `{command}`")
            }
            RunEnd::Accepted => "Approved by an agent".into(),
            RunEnd::ChangesRequested(_) => "An agent requested changes".into(),
            RunEnd::Merged => "Merged".into(),
            RunEnd::StillFits => "Still fits the merged work".into(),
            RunEnd::Outdated(_, misfit) => {
                let state = self.store.assignment(id)?.shown.state;
                misfit_message(misfit, state == AssignmentState::Queued)
            }
            RunEnd::Asked => "Asked a question".into(),
            RunEnd::ApproachSubmitted => "Handed in its approach and waits for you".into(),
            RunEnd::Incomplete => "Stopped without a result".into(),
            RunEnd::Interrupted => "Interrupted".into(),
            RunEnd::Crashed => "Crashed".into(),
            RunEnd::Failed(problem) if active.checking => {
                format!("Could not be checked together with the merged work: {problem}")
            }
            RunEnd::Failed(problem) => format!("Failed: {problem}"),
            RunEnd::Cancelled => "Cancelled".into(),
        };
        self.assignment_changed(id, &message)?;
        self.keep_approved(id, end)?;
        self.work_ended(id, end)
    }

    /// Makes sure that the version which the user approved can be compared later, and says how.
    fn keep_approved(&mut self, id: AssignmentId, end: &RunEnd) -> Result<()> {
        let work = self.store.assignment(id)?;
        let Some(approval) = &work.approval else {
            return Ok(());
        };
        match (end, &work.commit) {
            (RunEnd::Outdated(..), _) => {
                let path = self.store.project(work.project)?.path;
                // The worker's next run tries it again.
                if let Err(error) = worktree::keep(&path, &approval.commit) {
                    warn!(%error, assignment = id.0, "could not keep the approved version");
                }
            }
            (RunEnd::Adapted(Adapted::ForAgent | Adapted::ForUser(_)), Some(commit)) => {
                let command = adapted::command(&approval.commit, commit);
                let name = self.work_name(id)?;
                let text = format!("{name}: To see what differs from what you approved: {command}");
                self.log(work.project, &text)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Marks and returns the agents that have to end now.
    pub(crate) fn runs_to_stop(&mut self) -> Result<Vec<Process>> {
        self.make_way_for_merges()?;
        let mut processes = Vec::new();
        for active in self.runs.values_mut() {
            if self.store.project(active.project)?.intent == Intent::Stop {
                active.stop.get_or_insert(Stop::Interrupt);
            }
            if active.stop.is_some()
                && !active.stopping
                && let Some(process) = &active.process
            {
                active.stopping = true;
                processes.push(process.clone());
            }
        }
        Ok(processes)
    }

    /// Stops checking waiting work when something else was approved. Merging it comes first, and
    /// what was checked would not be the newest state any more.
    fn make_way_for_merges(&mut self) -> Result<()> {
        let checking = self.runs.iter().filter(|(_, run)| run.checking);
        let checking: Vec<_> = checking.map(|(owner, run)| (*owner, run.project)).collect();
        for (owner, project) in checking {
            // The merge of the same work can use the result.
            let other = |a: &StoredAssignment| {
                a.shown.state == AssignmentState::Approved && Owner::Assignment(a.shown.id) != owner
            };
            if self.store.assignments(project)?.iter().any(other)
                && let Some(active) = self.runs.get_mut(&owner)
            {
                active.stop.get_or_insert(Stop::Interrupt);
            }
        }
        Ok(())
    }

    /// How many workers and reviewers run in all projects.
    fn used_slots(&self) -> usize {
        self.runs.values().filter(|run| run.slot.is_some()).count()
    }

    /// Reserves a slot for the next assignment, if one may start now.
    pub(crate) fn start_next(&mut self, paths: &Paths) -> Result<Option<Job>> {
        if !self.closing
            && let Some(job) = self.go_on_with_message(paths)?
        {
            return Ok(Some(job));
        }
        let used = self.used_slots();
        let max = self.global.config.max_workers;
        if self.closing || used >= max {
            return Ok(None);
        }
        let projects = self.open_projects().into_iter();
        let candidates = projects.map(|id| self.candidate(id));
        let candidates = candidates.collect::<Result<Vec<_>>>()?;
        let Some((project, work)) = scheduler::next(Slots { max, used }, &candidates) else {
            return Ok(None);
        };
        let project = self.store.project(project)?;
        let id = match work {
            Work::Assignment(id) => id,
            Work::Task(task) => {
                let approaches = self.global.config.approach_first;
                let (_, graph) = self.store.graph(project.id)?;
                let tasks: Vec<_> = graph.together(task).iter().map(|task| task.id).collect();
                let (chosen, _) = self.find_model(project.id, &tasks)?;
                let agent = self.agent(project.id, Role::Worker, chosen.as_ref())?;
                let settings = reuse::settings(&agent);
                (self.store).assign(project.id, task, approaches, Some(&settings))?
            }
        };
        let assignment = self.store.assignment(id)?;
        let used = |slot| {
            self.runs
                .values()
                .any(|r| r.project == project.id && r.slot == Some(slot))
        };
        let slot = (1..)
            .find(|slot| !used(*slot))
            .expect("there are fewer runs than numbers");
        let job = self.job(paths, project, assignment, Some(slot))?;
        self.starts += 1;
        self.last_starts.insert(job.context.project, self.starts);
        Ok(Some(job))
    }

    /// Collects what the scheduler has to know about a project.
    fn candidate(&self, id: ProjectId) -> Result<Candidate> {
        let view = self.view(&self.store.project(id)?)?;
        let mut candidate = Candidate {
            project: id,
            may_start: view.state.may_start_runs()
                && view.problem.is_none()
                && view.untrusted.is_empty(),
            runs: view.runs,
            max_workers: view.max_workers,
            last_start: self.last_starts.get(&id).copied(),
            review: None,
            queued: None,
            ready: None,
        };
        // Do not read the work of a project that cannot get a slot.
        if candidate.may_start && candidate.runs < candidate.max_workers {
            let assignments = self.store.assignments(id)?;
            let in_state = |state| {
                let assignments = assignments.iter().map(|a| &a.shown);
                let waiting = assignments.filter(move |a| a.state == state && a.pause.is_none());
                waiting.map(|a| a.id)
            };
            // An assignment stays in this state while an agent reviews it.
            let can_start = |id: &AssignmentId| {
                !self.runs.contains_key(&Owner::Assignment(*id))
                    && view.limit_of_work(*id).is_none()
            };
            candidate.review = in_state(AssignmentState::Reviewing).find(can_start);
            // If the user requested changes while it was checked, that has to end first.
            candidate.queued = in_state(AssignmentState::Queued).find(can_start);
            candidate.ready = self.ready_task(&view)?;
        }
        Ok(candidate)
    }

    /// Prepares merging the next approved work. Each project merges one at a time, because every
    /// merge changes what the next one has to fit.
    ///
    /// If nothing has to be merged, this prepares checking work that waits for a review together
    /// with what was merged since. There is only one such check at a time in all projects.
    pub(crate) fn start_merge(&mut self, paths: &Paths) -> Result<Option<Job>> {
        if self.closing {
            return Ok(None);
        }
        let is_checking = self.runs.values().any(|run| run.checking);
        for id in self.open_projects() {
            let project = self.store.project(id)?;
            let view = self.view(&project)?;
            // Both use the same worktree.
            let is_busy = |run: &Active| (run.merging || run.checking) && run.project == id;
            if !view.state.may_start_runs()
                || view.problem.is_some()
                || !view.untrusted.is_empty()
                || self.runs.values().any(is_busy)
            {
                continue;
            }
            let assignments = self.store.assignments(id)?;
            let approved = |a: &&StoredAssignment| a.shown.state == AssignmentState::Approved;
            let unknown = |a: &&StoredAssignment| {
                a.shown.state == AssignmentState::InReview
                    && *a.shown.fit == Fit::Unknown
                    && !is_checking
            };
            let next = assignments.iter().find(approved);
            if let Some(next) = next.or_else(|| assignments.iter().find(unknown)) {
                return Ok(Some(self.job(paths, project, next.clone(), None)?));
            }
        }
        Ok(None)
    }

    /// Records a run of an assignment. Without a slot it merges the work, or only checks whether
    /// it still fits if it is not approved.
    pub(crate) fn job(
        &mut self,
        paths: &Paths,
        project: StoredProject,
        mut assignment: StoredAssignment,
        slot: Option<usize>,
    ) -> Result<Job> {
        let id = assignment.shown.id;
        let (role, kind, what) = match (slot, assignment.shown.state) {
            (None, AssignmentState::InReview) => (Role::Worker, RunKind::Check, ""),
            (None, _) => (Role::Worker, RunKind::Merge, "Merging"),
            (_, AssignmentState::Reviewing) if assignment.approval.is_some() => {
                let what = "Being compared with what you approved";
                (Role::Comparer, RunKind::Review, what)
            }
            (_, AssignmentState::Reviewing) => (Role::Reviewer, RunKind::Review, "Being reviewed"),
            _ => (Role::Worker, RunKind::Work, "Started"),
        };
        let mut what = what.to_owned();
        let name = slot.map_or("merge".into(), |slot| slot.to_string());
        let directory = paths.worktrees().join(project.id.0.to_string()).join(name);
        let config = self.project_config(&project.path)?.config;
        // The file may have changed since the project was found ready to start something.
        if !config.untrusted(&project.trusted_commands).is_empty() {
            return Err(Error(
                "choreographer.toml has changed and needs trust".into(),
            ));
        }
        let owner = Owner::Assignment(id);
        let choice = match kind {
            RunKind::Work => self.choose_resolver(&assignment)?,
            _ => Choice::default(),
        };
        let chosen = match kind {
            RunKind::Work if choice.resolver.is_none() => {
                let tasks: Vec<_> = assignment.tasks.iter().map(|task| task.id).collect();
                self.chosen_model(project.id, &tasks)?
            }
            _ => None,
        };
        let mut agent = match &choice.resolver {
            Some(resolver) => resolver.agent(&self.global.config),
            None => self.agent(project.id, role, chosen.as_ref())?,
        };
        agent.read_only = kind == RunKind::Work && assignment.shown.is_before_approval();
        // Other runs leave the session of the worker alone.
        if kind == RunKind::Work
            && !choice.is_new
            && self.store.forget_other_session(owner, agent.provider)?
        {
            assignment.session = None;
        }
        let why_new = match kind {
            RunKind::Work => self.prepare_misfit(&mut assignment, choice)?,
            _ => None,
        };
        if kind == RunKind::Work
            && let Some(earlier) = assignment.learned_from
            && assignment.session.is_some()
            && assignment.shown.runs.is_empty()
        {
            let tasks = self.store.tasks_for(earlier)?.into_iter();
            let tasks: Vec<_> = tasks.map(|task| format!("#{}", task.0)).collect();
            let tasks = tasks.join(", ");
            what = format!("Started, and goes on with what the worker of {tasks} learned");
        }
        let mut messages = assignment.shown.messages.iter();
        if kind == RunKind::Work
            && !assignment.shown.runs.is_empty()
            && messages.any(|message| message.delivered_at.is_none())
        {
            what = "Goes on with a message".into();
        }
        let mut images = Vec::new();
        let mut told = None;
        let mut decided = None;
        // The others need no help from an agent, or only compare two versions of the work.
        if matches!(role, Role::Worker | Role::Reviewer)
            && !matches!(kind, RunKind::Merge | RunKind::Check)
        {
            let (_, graph) = self.store.graph(project.id)?;
            let tasks = assignment.tasks.iter();
            let tasks: Vec<_> = tasks.filter_map(|task| graph.task(task.id)).collect();
            for image in tasks.iter().flat_map(|task| &task.images) {
                if !images.contains(image) {
                    images.push(image.clone());
                }
            }
            told = match assignment.shown.group.is_empty() {
                true => images::of_task(paths, project.id, &images),
                false => images::of_group(paths, project.id, &tasks),
            };
            decided = decisions::told(&decisions::of(&self.store, project.id, &tasks)?, role);
        }
        let run = self.store.start_run(id, kind)?;
        if kind == RunKind::Work {
            let settings = reuse::settings(&agent);
            self.store.set_run_settings(run, &settings)?;
        }
        let token = uuid::Uuid::new_v4().to_string();
        let mut active = Active::new(run, project.id, slot, token.clone());
        active.merging = kind == RunKind::Merge;
        active.checking = kind == RunKind::Check;
        active.role = role;
        self.runs.insert(owner, active);
        if what.is_empty() {
            // The user has nothing to do with it as long as the work fits.
            self.assignment_updated(id)?;
        } else {
            self.assignment_changed(id, &what)?;
        }
        Ok(Job {
            context: Context {
                reader: Mutex::new(Reader::new(run.0)),
                owner,
                role,
                run,
                project: project.id,
                path: project.path,
                config,
                agent,
                mark: mark(paths, run),
                token,
                images: Attached::new(paths, project.id, &images),
            },
            images: told,
            decisions: decided,
            assignment,
            why_new,
            max_build_output: OutputLimit::new(
                self.global.config.max_build_output_gb * 1_000_000_000,
            ),
            slot: directory,
        })
    }

    /// The model that was chosen for all of these tasks. Nothing means the setting for workers. The
    /// name is looked up for each run, so that the user can correct a model that does not exist.
    fn chosen_model(&mut self, project: ProjectId, tasks: &[TaskId]) -> Result<Option<Offered>> {
        let (chosen, problem) = self.find_model(project, tasks)?;
        if let Some(problem) = problem {
            self.log(project, &problem)?;
        }
        Ok(chosen)
    }

    /// The same without an entry in the history. If the chosen model cannot be used, says why.
    pub(crate) fn find_model(
        &self,
        project: ProjectId,
        tasks: &[TaskId],
    ) -> Result<(Option<Offered>, Option<String>)> {
        let (_, graph) = self.store.graph(project)?;
        let who = match tasks {
            [id] => format!("Task {} uses", id.0),
            _ => format!("Tasks {} use", listed(tasks)),
        };
        let models = graph.models_of(tasks);
        if models.len() > 1 {
            let text = format!(
                "{who} the default model, because one worker does them and their models differ"
            );
            return Ok((None, Some(text)));
        }
        let Some(name) = models.into_iter().next().flatten() else {
            return Ok((None, None));
        };
        if let Ok(offered) = self.global.config.offered_model(name) {
            return Ok((Some(offered), None));
        }
        let text =
            format!("{who} the default model, because your settings have no model {name} any more");
        Ok((None, Some(text)))
    }

    /// Answers an agent. Its token says who it is, and so what it may do.
    pub(crate) fn agent_call(&mut self, token: &str, call: AgentCall) -> Result<Reply> {
        let mut runs = self.runs.iter();
        let found = runs.find(|(_, active)| active.token == token);
        let (&owner, active) = found.ok_or_else(|| Error("this run has ended".into()))?;
        let run = active.run;
        match (owner, call) {
            // Both work on assignments, but a worker must not judge its own work.
            (Owner::Assignment(_), AgentCall::Worker(call)) if active.role == Role::Worker => {
                self.report(owner, call)
            }
            (Owner::Assignment(id), AgentCall::Progress(report)) if active.role == Role::Worker => {
                self.progress(id, report)
            }
            (Owner::Assignment(id), AgentCall::Finding(report)) if active.role == Role::Worker => {
                self.finding(id, run, report)
            }
            (Owner::Assignment(_), AgentCall::Review(verdict)) if active.role.is_judge() => {
                let is_comparer = active.role == Role::Comparer;
                if verdict.comment.trim().is_empty() && (is_comparer || !verdict.approved) {
                    let what = if is_comparer {
                        "give the reason"
                    } else {
                        "say what has to change"
                    };
                    return Err(Error(what.into()));
                }
                let active = self.runs.get_mut(&owner).expect("the run was just found");
                // Every doubt counts if it replaces a decision of the user.
                if is_comparer && !verdict.approved {
                    active.verdict.take_if(|earlier| earlier.approved);
                }
                active.verdict.get_or_insert(verdict);
                Ok(Reply::Done)
            }
            (Owner::Planner(_), AgentCall::Plan(_) | AgentCall::AskArchitect { .. })
                if active.handover.is_some() =>
            {
                Err(Error(
                "this turn is only for the handover. Call no tools, and write it as your message"
                    .into(),
            ))
            }
            (Owner::Planner(project), AgentCall::Plan(call)) => {
                let text = self.plan_call(project, Author::Planner, Some(run), call)?;
                Ok(Reply::Text { text })
            }
            (Owner::Planner(_) | Owner::Idea(_), AgentCall::AskArchitect { question }) => {
                let text = self.ask_architect(owner, &question)?;
                Ok(Reply::Text { text })
            }
            (Owner::Idea(_) | Owner::Architect(_), AgentCall::Plan(call))
                if idea::may_call(&call) =>
            {
                let project = active.project;
                let text = self.plan_call(project, Author::Planner, Some(run), call)?;
                Ok(Reply::Text { text })
            }
            (Owner::Architect(_), AgentCall::DecideProposal(call)) => {
                let text = self.decide_proposal(owner, &call)?;
                Ok(Reply::Text { text })
            }
            (Owner::Architect(_), AgentCall::DecideQuestion(call)) => {
                let text = self.decide_question(owner, &call)?;
                Ok(Reply::Text { text })
            }
            (Owner::Idea(id), AgentCall::Idea(call)) => {
                let text = self.idea_call(active.project, id, call)?;
                Ok(Reply::Text { text })
            }
            _ => Err(Error("this tool is not for you".into())),
        }
    }

    /// Accepts a worker's result or question. The run ends when its process does.
    fn report(&mut self, owner: Owner, mut call: WorkerCall) -> Result<Reply> {
        self.reacted(owner);
        self.may_end_turn(owner)?;
        let active = self.runs.get_mut(&owner).expect("the run was just found");
        match &mut call {
            WorkerCall::SubmitWork { summary, .. } if summary.trim().is_empty() => {
                return Err(Error("the text is empty".into()));
            }
            WorkerCall::SubmitWork {
                tasks, decision, ..
            } => {
                *decision = decision
                    .take()
                    .map(|text| text::clean(&text).trim().to_owned())
                    .filter(|text| !text.is_empty());
                if let Some(text) = decision {
                    check_decision(text).map_err(Error)?;
                }
                if let Owner::Assignment(id) = owner {
                    let work = self.store.assignment(id)?.shown;
                    if work.is_before_approval() {
                        return Err(Error(
                            "the user has not approved your approach yet. Hand it in with \
                             submit_approach, also if there is nothing to do"
                                .into(),
                        ));
                    }
                    check_results(&work.group, tasks).map_err(Error)?;
                }
            }
            WorkerCall::AskQuestion { parts } => question::check(parts).map_err(Error)?,
            WorkerCall::SubmitApproach { text, parts } => {
                *text = text::clean(text);
                approach::check(text, parts).map_err(Error)?;
                if let Owner::Assignment(id) = owner {
                    may_hand_in(&self.store.assignment(id)?, &active.changes)?;
                }
            }
        }
        if active.report.is_some() {
            return Err(Error(
                "you already reported in this turn. End your turn now.".into(),
            ));
        }
        active.report = Some(call);
        Ok(Reply::Done)
    }

    /// Keeps where a worker is in its task, and tells the clients. The run goes on.
    fn progress(&mut self, id: AssignmentId, report: ProgressReport) -> Result<Reply> {
        self.reacted(Owner::Assignment(id));
        if self.runs[&Owner::Assignment(id)].report.is_some() {
            return Err(Error(
                "you already ended your work in this turn, so nothing was recorded. End your \
                 turn now."
                    .into(),
            ));
        }
        let report = report.checked().map_err(Error)?;
        self.store.report_progress(id, &report)?;
        let found = self.store.assignment(id)?;
        let assignment = found.shown;
        self.publish(found.project, Event::AssignmentChanged { assignment });
        Ok(Reply::Text {
            text: "Noted. Go on with your work.".into(),
        })
    }

    /// Keeps what a worker noticed outside of its task, until the planner gets it. The run goes on.
    fn finding(&mut self, id: AssignmentId, run: RunId, report: FindingReport) -> Result<Reply> {
        let owner = Owner::Assignment(id);
        self.reacted(owner);
        let report = FindingReport {
            title: text::clean(&report.title),
            details: text::clean(&report.details),
            ..report
        };
        let report = report.checked().map_err(Error)?;
        self.store.add_finding(id, run, &report)?;
        // Unlike progress, it still matters after the work was handed in.
        let text = match self.runs[&owner].report.is_some() {
            true => "Noted. You already ended your work in this turn, so end your turn now.",
            false => "Noted. The planner gets it. Go on with your task.",
        };
        Ok(Reply::Text { text: text.into() })
    }

    /// What the last agent did for an assignment, and what we did after that. A run that goes on is
    /// in memory, so that clients neither miss nor repeat anything of it.
    pub(crate) fn activity(&self, id: AssignmentId) -> Result<Log> {
        let active = self.runs.get(&Owner::Assignment(id));
        let mut runs = Vec::new();
        let with_message = self.store.runs_with_message(id)?;
        for run in self.store.runs(id)? {
            let log = match active.filter(|active| active.run == run) {
                Some(active) => active.log.clone(),
                None => {
                    let events = self.events(run, Reader::new(run.0)).unwrap_or_default();
                    let entries = events.into_iter().filter_map(entry).collect();
                    let mut log: Log = self.with_seen_images(run, entries)?.into_iter().collect();
                    log.close();
                    log
                }
            };
            let has_agent = log.has_agent();
            runs.push(log);
            // A run that only merged or checked something is shown after the one before it, and so
            // is one that goes on with a message.
            if has_agent && !with_message.contains(&run) {
                break;
            }
        }
        Ok(runs.into_iter().rev().flat_map(Log::into_entries).collect())
    }

    /// What the agent of a run did so far, if it has an output.
    fn events(&self, run: RunId, mut reader: Reader) -> Option<Vec<AgentEvent>> {
        let file = self.paths.runs().join(run.0.to_string()).join(OUTPUT);
        let output = fs::read(file).ok()?;
        // Other bytes must not hide everything.
        let output = String::from_utf8_lossy(&output);
        let events = output.lines().flat_map(|line| reader.read(line, None));
        Some(events.collect())
    }

    /// What the planner did last, if it is working.
    fn planner_activity(&self, project: ProjectId) -> Option<String> {
        let active = self.runs.get(&Owner::Planner(project))?;
        if active.handover.is_some() {
            return Some(HANDS_OVER.into());
        }
        let run = active.run;
        let events = self.events(run, Reader::new(run.0).with_whole_messages())?;
        let log: Log = events.into_iter().filter_map(entry).collect();
        let mut entries = log.entries().iter().rev();
        let last =
            entries.find(|entry| matches!(entry.what, What::Call(_) | What::Message { .. }))?;
        Some(last.line())
    }

    /// Keeps what an agent reported about the limits, and tells the clients of all projects.
    pub(crate) fn limits_reported(&mut self, provider: Provider, report: &Limits) -> Result<()> {
        if let Some(limits) = self.store.update_limits(provider, report)?
            // Clients only show those of the general one, but others can run too.
            && provider == self.global.config.provider
        {
            self.publish_to_all(&Event::LimitsChanged { limits });
        }
        Ok(())
    }

    /// Tells the clients of all projects.
    fn publish_to_all(&self, event: &Event) {
        for connection in self.connections.values().filter(|c| c.project.is_some()) {
            let _ = connection
                .outbox
                .send(ServerMessage::Event(Box::new(event.clone())));
        }
    }

    pub(crate) fn publish(&self, project: ProjectId, event: Event) {
        for connection in self.connections.values() {
            if connection.project == Some(project) {
                let _ = connection
                    .outbox
                    .send(ServerMessage::Event(Box::new(event.clone())));
            }
        }
    }

    pub(crate) fn is_connected(&self, connection: u64) -> bool {
        self.connections.contains_key(&connection)
    }

    pub(crate) fn send(&self, connection: u64, message: ServerMessage) {
        if let Some(connection) = self.connections.get(&connection) {
            let _ = connection.outbox.send(message);
        }
    }
}

fn entry(event: AgentEvent) -> Option<Entry> {
    match event {
        AgentEvent::Did(entry) => Some(entry),
        _ => None,
    }
}

/// Refuses an approach that nobody asked for, and one that would cost finished work.
fn may_hand_in(work: &StoredAssignment, changes: &Changes) -> Result<()> {
    if !work.shown.approach_first {
        let message = "nobody asked for your approach, so do the work and call submit_work. If you \
                       cannot continue without a decision, call ask_question";
        return Err(Error(message.into()));
    }
    // Before the approval, everything is discarded anyway.
    if !work.shown.is_before_approval()
        && let (Changes::Files(directory), Some(base)) = (changes, &work.base)
        && worktree::has_changes(directory, base)?
    {
        let message = "you have changed files since the approval, and a new approach would discard \
                       them. If you need a decision, call ask_question";
        return Err(Error(message.into()));
    }
    Ok(())
}

/// What the history says about work that does not fit.
pub(crate) fn misfit_message(misfit: &Misfit, goes_back: bool) -> String {
    if misfit.is_alone() {
        return format!("Goes back to its worker, because a check failed: {misfit}");
    }
    let what = if goes_back {
        "and goes back to its worker"
    } else {
        "again, so you have to decide"
    };
    format!("Does not fit the merged work {what}: {misfit}")
}

/// What the history says about work that was adapted after the user approved it.
fn adapted_message(adapted: &Adapted) -> String {
    match adapted {
        Adapted::Same => {
            "Adapted after your approval. It makes exactly the changes that you approved, so you \
             are not asked again"
                .into()
        }
        Adapted::ForAgent => {
            "Adapted after your approval, and an agent compares it with what you approved".into()
        }
        Adapted::ForUser(reason) => {
            format!("Adapted after your approval and waits for your review. {reason}")
        }
    }
}

/// What the history says after an agent compared adapted work with what the user approved.
fn comparison_message(end: &RunEnd, active: &Active) -> String {
    let comment = active.verdict.as_ref().map(|verdict| &*verdict.comment);
    let comment = short(comment.unwrap_or_default());
    match end {
        RunEnd::Accepted => format!(
            "An agent found that it still does what you approved, so you are not asked again: \
             {comment}"
        ),
        RunEnd::ChangesRequested(_) => {
            format!(
                "An agent compared it with what you approved, and you have to decide: {comment}"
            )
        }
        RunEnd::Adapted(adapted) => adapted_message(adapted),
        RunEnd::Interrupted => "Interrupted".into(),
        RunEnd::Cancelled => "Cancelled".into(),
        RunEnd::Failed(problem) => format!(
            "No agent could compare it with what you approved, so you have to decide: {problem}"
        ),
        _ => "The agent that compared it with what you approved gave no answer, so you have to \
              decide"
            .into(),
    }
}

/// What the planner is told about work that the user rejected.
fn rejected(tasks: &[TaskId], title: &str, reason: &str) -> String {
    let why = match reason {
        "" => "They gave no reason.".into(),
        reason => format!("Their reason: {reason}"),
    };
    let (work, now) = match tasks {
        [task] => (
            format!("task {} ({title})", task.0),
            "The task is open again without a specification, and on hold until the user releases it.",
        ),
        tasks => (
            format!("the group of tasks {}", listed(tasks)),
            "The group is dissolved. Its tasks are open again without specifications, and on hold \
             until the user releases them.",
        ),
    };
    format!("The user rejected the work on {work}. {why}\n\n{now}")
}

/// The beginning of a text, in one line.
fn short(text: &str) -> String {
    const LENGTH: usize = 300;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(LENGTH) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

pub(crate) fn unknown(path: &Path) -> Error {
    Error(format!(
        "{} was never opened in Choreographer. Run `choreographer` there first.",
        path.display()
    ))
}

/// Writes messages until the connection is removed or the client stops reading.
fn deliver(mut stream: UnixStream, messages: &Receiver<ServerMessage>) {
    for message in messages {
        if write_line(&mut stream, &message).is_err() {
            break;
        }
    }
    // This also ends the reading thread.
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

fn write_line<T: serde::Serialize>(stream: &mut UnixStream, message: &T) -> Result<()> {
    let mut line = serde_json::to_vec(message).expect("messages are valid JSON");
    line.push(b'\n');
    Ok(stream.write_all(&line)?)
}

fn parse<T: serde::de::DeserializeOwned>(line: &str) -> Result<T> {
    serde_json::from_str(line).map_err(|error| Error(format!("unreadable message: {error}")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::PROJECT_FILE;
    use choreographer_core::protocol::LogEntry;
    use std::time::SystemTime;

    pub(crate) fn state(directory: &Path) -> (Paths, State) {
        let paths = Paths::in_directory(directory.join("home")).unwrap();
        paths.create().unwrap();
        let state = State {
            store: Store::open(&directory.join("test.db")).unwrap(),
            paths: paths.clone(),
            runs: HashMap::new(),
            starts: 0,
            last_starts: HashMap::new(),
            goes_on: Vec::new(),
            fresh_starts: HashSet::new(),
            announced: HashMap::new(),
            merged: HashMap::new(),
            instructions: HashMap::new(),
            told_own_output: HashSet::new(),
            closing: false,
            global: LastValid::new(GlobalConfig::default()),
            projects: ProjectConfigs::default(),
            connections: HashMap::new(),
            writers: Vec::new(),
            next_connection: 0,
            has_old_images: true,
            clock: limited::clock(),
        };
        (paths, state)
    }

    /// Lets a client have the project open, so that work can start.
    /// Returns what the client receives.
    pub(crate) fn connect(state: &mut State, project: ProjectId) -> Receiver<ServerMessage> {
        let (outbox, received) = channel();
        let connection = Connection {
            outbox,
            project: Some(project),
            look: None,
        };
        state.connections.insert(1, connection);
        received
    }

    /// Writes a file as if that was a while ago, so that nobody seems to be saving it.
    pub(crate) fn write_earlier(file: &Path, text: &str) {
        fs::write(file, text).unwrap();
        let file = OpenOptions::new().append(true).open(file).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
    }

    #[test]
    fn too_much_own_build_output_is_reported_once_for_each_project() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let one = state.store.project_at(temp.path()).unwrap().id;
        let two = state.store.project_at(&temp.path().join("two")).unwrap().id;
        for (project, expected) in [(one, 1), (one, 0), (two, 1), (one, 0)] {
            let received = connect(&mut state, project);
            state.report_own_output(project, "too large").unwrap();
            assert_eq!(received.try_iter().count(), expected);
        }
    }

    #[test]
    fn a_mistake_in_the_global_settings_is_reported_and_changes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap();
        let mut reload = |text: &str| {
            write_earlier(paths.config(), text);
            state.reload(&paths);
            let view = state.view(&project).unwrap();
            (state.global.config.max_workers, view.mistakes, view.problem)
        };
        let valid = "min_free_disk_gb = 0\nmax_workers = 7";
        assert_eq!(reload(valid), (7, vec![], None));
        let (max_workers, mistakes, problem) = reload("max_worker = 1");
        assert_eq!((max_workers, problem), (7, None));
        assert!(mistakes[0].contains("config.toml") && mistakes[0].contains("max_worker"));
        assert_eq!(reload(valid), (7, vec![], None));
    }

    #[test]
    fn clients_can_read_what_tokens_were_used_for() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let read = |state: &mut State| {
            let path = temp.path().to_owned();
            match state.execute(1, Command::ReadUsage { path }).unwrap() {
                Reply::Usage(spending) => *spending,
                other => panic!("unexpected reply: {other:?}"),
            }
        };
        assert_eq!(read(&mut state), Default::default(), "nothing has run");
        state
            .store
            .add_task(project, "Unused", "x", Default::default())
            .unwrap();
        let id = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let task = state.store.assignment(id).unwrap().tasks[0].id;
        let kind = choreographer_core::usage::RunKind::Work;
        state.store.start_run(id, kind).unwrap();
        let spending = read(&mut state);
        assert_eq!(spending.runs.len(), 1);
        assert_eq!(spending.runs[0].tasks, [task]);
        assert_eq!(spending.titles, [(task, "Task".to_owned())]);
        assert_eq!(spending.left_out, 0);
    }

    #[test]
    fn reading_where_a_project_stands_does_not_count_as_a_client() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let work = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        state.store.set_intent(project, Intent::Stop).unwrap();
        let received = connect(&mut state, project);
        state.connections.get_mut(&1).unwrap().project = None;

        let path = temp.path().to_owned();
        let reply = state.execute(1, Command::ReadStanding { path }).unwrap();
        let Reply::Standing(standing) = reply else {
            panic!("unexpected reply: {reply:?}");
        };
        assert_eq!(standing.project.state, ProjectState::Stopped);
        assert_eq!(standing.project.clients, 0);
        assert_eq!(standing.plan.states[0].assignment, Some(work));
        assert_eq!(standing.assignments[0].id, work);

        assert_eq!(state.connections[&1].project, None);
        let project = state.store.project(project).unwrap();
        assert_eq!(project.intent, Intent::Stop);
        assert_eq!(received.try_iter().count(), 0);
    }

    #[test]
    fn a_mistake_does_not_allow_commands_that_are_not_trusted() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let id = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let file = temp.path().join(PROJECT_FILE);
        let checks = |command: &str| format!("[checks]\ncommands = [\"{command}\"]");
        let untrusted = |state: &State| {
            let view = state.view(&state.store.project(project).unwrap()).unwrap();
            (view.untrusted, view.mistakes.len())
        };
        let start = |state: &mut State| {
            let assignment = state.store.assignment(id).unwrap();
            let project = state.store.project(project).unwrap();
            state.job(&paths, project, assignment, Some(1))
        };

        write_earlier(&file, &checks("old"));
        let old = ["check: old".to_owned()];
        state.store.trust(project, &old).unwrap();
        assert_eq!(untrusted(&state), (vec![], 0));
        // Valid, but nobody has trusted it. The mistake after it must not hide that.
        write_earlier(&file, &checks("new"));
        assert_eq!(untrusted(&state), (vec!["check: new".into()], 0));
        write_earlier(&file, "[checks");
        assert_eq!(untrusted(&state), (vec!["check: new".into()], 1));
        assert!(start(&mut state).is_err());

        // The commands in a file with a mistake are not known, so the trusted ones are used.
        write_earlier(&file, &checks("old"));
        assert_eq!(untrusted(&state), (vec![], 0));
        write_earlier(&file, &format!("{}\nother = 1", checks("evil")));
        assert_eq!(untrusted(&state), (vec![], 1));
        let job = start(&mut state).unwrap();
        assert_eq!(job.context.config.checks.commands, ["old"]);
    }

    #[test]
    fn a_run_keeps_its_session_when_the_provider_changes() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let id = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let owner = Owner::Assignment(id);
        let start = |state: &mut State| {
            let assignment = state.store.assignment(id).unwrap();
            let project = state.store.project(project).unwrap();
            state.job(&paths, project, assignment, Some(1)).unwrap()
        };
        let first = start(&mut state);
        let session = (state.store).set_session(owner, Provider::Claude, Some("s"));
        session.unwrap();

        fs::write(paths.config(), "provider = \"codex\"").unwrap();
        state.reload(&paths);
        assert_eq!(first.context.agent.provider, Provider::Claude);
        let stored = state.store.assignment(id).unwrap().session;
        assert_eq!(stored.as_deref(), Some("s"));

        state.end_run(id, &RunEnd::Interrupted, None, None).unwrap();
        let second = start(&mut state);
        assert_eq!(second.context.agent.provider, Provider::Codex);
        assert_eq!(second.assignment.session, None);
    }

    #[test]
    fn a_worker_with_another_provider_keeps_its_session_until_that_changes() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let settings = |provider: &str| {
            format!(
                "[roles.reviewer]\nprovider = 'claude'\n[[models]]\nname = 'blender'\n\
                 provider = '{provider}'\nmodel = 'm'\ngood_for = '3D'"
            )
        };
        write_earlier(paths.config(), &settings("codex"));
        state.reload(&paths);
        let edits = [
            r#"{"edit":"add_task","key":"a","title":"Task"}"#,
            r#"{"edit":"set_specification","task":"a","specification":"x"}"#,
        ];
        let edits = edits.map(|edit| serde_json::from_str(edit).unwrap());
        let change = crate::store::Change {
            project,
            base: 0,
            edits: &edits,
            reason: "Test",
            author: Author::User,
            run: None,
            causes: &[],
        };
        state.store.change(&change).unwrap();
        let name = Some("blender".to_owned());
        state.store.choose_model(project, TaskId(1), name).unwrap();
        let id = state
            .store
            .assign(project, TaskId(1), Default::default(), None)
            .unwrap();
        let owner = Owner::Assignment(id);
        let run = |state: &mut State| {
            let assignment = state.store.assignment(id).unwrap();
            let stored = state.store.project(project).unwrap();
            let job = state.job(&paths, stored, assignment, Some(1)).unwrap();
            state.end_run(id, &RunEnd::Interrupted, None, None).unwrap();
            (job.context.agent.provider, job.assignment.session)
        };
        assert_eq!(run(&mut state), (Provider::Codex, None));
        let session = Some("t".to_owned());
        (state.store)
            .set_session(owner, Provider::Codex, session.as_deref())
            .unwrap();
        for _ in 0..2 {
            assert_eq!(run(&mut state), (Provider::Codex, session.clone()));
        }
        write_earlier(paths.config(), &settings("claude"));
        state.reload(&paths);
        assert_eq!(run(&mut state), (Provider::Claude, None));
    }

    #[test]
    fn a_task_keeps_its_model_until_the_settings_lose_it() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let small = "[[models]]\nname = 'small'\nmodel = 'haiku'\ngood_for = 'texts'";
        let settings = |models: &str| format!("[claude]\nmodel = 'opus'\n{models}");
        write_earlier(paths.config(), &settings(small));
        state.reload(&paths);
        let edits = [
            r#"{"edit":"add_task","key":"a","title":"Task"}"#,
            r#"{"edit":"set_specification","task":"a","specification":"x"}"#,
        ];
        let edits = edits.map(|edit| serde_json::from_str(edit).unwrap());
        let change = crate::store::Change {
            project,
            base: 0,
            edits: &edits,
            reason: "Test",
            author: Author::User,
            run: None,
            causes: &[],
        };
        state.store.change(&change).unwrap();
        let task = TaskId(1);
        let name = Some("small".to_owned());
        let chose = state.store.choose_model(project, task, name).unwrap();
        assert!(chose.is_some());
        let id = state
            .store
            .assign(project, task, Default::default(), None)
            .unwrap();
        // Runs the task once, and returns the model of its worker and of a reviewer.
        let run = |state: &mut State| {
            let assignment = state.store.assignment(id).unwrap();
            let stored = state.store.project(project).unwrap();
            let job = state.job(&paths, stored, assignment, Some(1)).unwrap();
            state.end_run(id, &RunEnd::Interrupted, None, None).unwrap();
            let reviewer = state.agent(project, Role::Reviewer, None).unwrap();
            [job.context.agent, reviewer].map(|agent| agent.model.unwrap())
        };
        for _ in 0..2 {
            assert_eq!(run(&mut state), ["haiku", "opus"]);
        }
        assert!(state.store.choose_model(project, task, None).is_err());

        write_earlier(paths.config(), &settings(""));
        state.reload(&paths);
        assert_eq!(run(&mut state), ["opus", "opus"]);
        let log = state.store.history(project, 10).unwrap();
        let is_said = |entry: &LogEntry| entry.message.contains("no model small any more");
        assert_eq!(log.iter().filter(|entry| is_said(entry)).count(), 1);
    }

    #[test]
    fn a_group_uses_a_model_only_if_all_its_tasks_have_it() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let small = "[[models]]\nname = 'small'\nmodel = 'haiku'\ngood_for = 'texts'";
        let settings = format!("[claude]\nmodel = 'opus'\n{small}");
        write_earlier(paths.config(), &settings);
        state.reload(&paths);
        let edits = [
            r#"{"edit":"add_task","key":"a","title":"A"}"#,
            r#"{"edit":"add_task","key":"b","title":"B"}"#,
            r#"{"edit":"group_tasks","tasks":["a","b"]}"#,
        ];
        let edits = edits.map(|edit| serde_json::from_str(edit).unwrap());
        let change = crate::store::Change {
            project,
            base: 0,
            edits: &edits,
            reason: "Test",
            author: Author::User,
            run: None,
            causes: &[],
        };
        state.store.change(&change).unwrap();
        for (task, expected) in [(1, "opus"), (2, "haiku")] {
            let small = Some("small".to_owned());
            let chose = state.store.choose_model(project, TaskId(task), small);
            assert!(chose.unwrap().is_some());
            let both = [TaskId(1), TaskId(2)];
            let chosen = state.chosen_model(project, &both).unwrap();
            let agent = state.agent(project, Role::Worker, chosen.as_ref()).unwrap();
            assert_eq!(agent.model.as_deref(), Some(expected));
        }
        let log = state.store.history(project, 10).unwrap();
        let expected = "Tasks 1 and 2 use the default model, because one worker does them and \
                        their models differ";
        let said = log.iter().filter(|entry| entry.message == expected);
        assert_eq!(said.count(), 1);
    }

    /// The file can change after a project was found ready, so call `job` without that check.
    #[test]
    fn a_job_refuses_settings_that_are_not_trusted() {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let id = state
            .store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let file = temp.path().join(PROJECT_FILE);
        fs::write(file, "[workspace]\nenv = { PATH = \"evil\" }").unwrap();
        let start = |state: &mut State, slot| {
            let assignment = state.store.assignment(id).unwrap();
            let project = state.store.project(project).unwrap();
            state.job(&paths, project, assignment, slot)
        };
        for slot in [Some(1), None] {
            let error = start(&mut state, slot).err().unwrap();
            assert!(error.to_string().contains("needs trust"), "{error}");
        }
        assert!(state.runs.is_empty() && state.store.runs(id).unwrap().is_empty());

        let commands = ["env: PATH=evil".to_owned()];
        state.store.trust(project, &commands).unwrap();
        let job = start(&mut state, Some(1)).unwrap();
        assert_eq!(job.context.config.workspace.env["PATH"], "evil");
    }
}
