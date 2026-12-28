//! The daemon process: one instance per user, serving clients over a Unix socket.
//!
//! Each connection has a reading and a writing thread. All state sits behind one lock, so
//! commands are handled one at a time.

use crate::config::{GlobalConfig, ProjectConfig};
use crate::repository;
use crate::store::{Store, StoredProject};
use crate::{Error, Result};
use choreographer_client::Paths;
use choreographer_core::project::{Intent, Project, ProjectId, ProjectState};
use choreographer_core::protocol::{
    Command, Event, Hello, PROTOCOL, Reply, Request, ServerMessage, Welcome,
};
use std::collections::HashMap;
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

    let state = State {
        store: Store::open(&paths.database())?,
        global: GlobalConfig::load(paths.config())?,
        connections: HashMap::new(),
        writers: Vec::new(),
        next_connection: 0,
    };
    let (stop, stopped) = channel();
    let server = Server {
        state: Arc::new(Mutex::new(state)),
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
    let _ = stopped.recv();
    fs::remove_file(&socket)?;
    server.disconnect_all();
    info!("daemon stopped");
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
struct Server {
    state: Arc<Mutex<State>>,
    stop: Sender<()>,
}

struct State {
    store: Store,
    global: GlobalConfig,
    connections: HashMap<u64, Connection>,
    writers: Vec<JoinHandle<()>>,
    next_connection: u64,
}

struct Connection {
    outbox: Sender<ServerMessage>,
    /// The project that this connection keeps active.
    project: Option<ProjectId>,
}

impl Server {
    fn state(&self) -> MutexGuard<'_, State> {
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
            self.handle(connection, request);
            Ok(())
        });
        self.state().disconnect(connection);
        result
    }

    fn handle(&self, connection: u64, request: Request) {
        let shutdown = request.command == Command::Shutdown;
        let mut state = self.state();
        let result = state
            .execute(connection, request.command)
            .unwrap_or_else(|error| Reply::Error { message: error.0 });
        let id = request.id;
        state.send(connection, ServerMessage::Response { id, result });
        if shutdown {
            let _ = self.stop.send(());
        }
    }

    /// Delivers what is still in the outboxes, and closes all connections.
    fn disconnect_all(&self) {
        let mut state = self.state();
        for connection in state.connections.values() {
            let _ = connection
                .outbox
                .send(ServerMessage::Event(Event::ShuttingDown));
        }
        state.connections.clear();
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
        let project = None;
        self.connections.insert(id, Connection { outbox, project });
        id
    }

    fn disconnect(&mut self, id: u64) {
        let Some(connection) = self.connections.remove(&id) else {
            return;
        };
        if let Some(project) = connection.project {
            info!(project = project.0, "client left");
            if let Err(error) = self.announce(project) {
                warn!(%error, "could not announce that a client left");
            }
        }
    }

    fn execute(&mut self, connection: u64, command: Command) -> Result<Reply> {
        match command {
            Command::Open { path } => self.open(connection, &path),
            Command::Status { path } => {
                let projects = match path {
                    Some(path) => vec![self.locate(&path)?],
                    None => self.store.projects()?,
                };
                let projects = projects.iter().map(|project| self.view(project)).collect();
                Ok(Reply::Projects { projects })
            }
            Command::Pause { path } => self.change_intent(&path, Intent::Pause, "Paused"),
            Command::Resume { path } => self.change_intent(&path, Intent::Run, "Resumed"),
            Command::Stop { path } => self.change_intent(&path, Intent::Stop, "Stopped"),
            Command::Trust { path, commands } => {
                let project = self.locate(&path)?;
                if commands != ProjectConfig::load(&project.path)?.commands() {
                    self.announce(project.id)?;
                    let message = "choreographer.toml has changed. Look at its commands again.";
                    return Err(Error(message.into()));
                }
                self.store.trust(project.id, &commands)?;
                self.log(project.id, "Trusted the commands in choreographer.toml")?;
                self.announce(project.id)?;
                Ok(Reply::Done)
            }
            Command::Move { from, to } => {
                let to = repository::resolve(&to)?;
                let project = self
                    .store
                    .find_project(&from)?
                    .ok_or_else(|| unknown(&from))?;
                if from.exists() {
                    return Err(Error(format!("{} still exists", from.display())));
                }
                self.store.move_project(project.id, &to)?;
                self.log(project.id, &format!("Moved from {}", from.display()))?;
                self.announce(project.id)?;
                Ok(Reply::Done)
            }
            Command::Shutdown => {
                info!("shutdown requested");
                Ok(Reply::Done)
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
        Ok(Reply::Opened {
            project: self.view(&project),
            history: self.store.history(project.id, HISTORY_LENGTH)?,
        })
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
    fn locate(&self, path: &Path) -> Result<StoredProject> {
        let root = repository::resolve(path).unwrap_or_else(|_| path.to_owned());
        self.store.find_project(&root)?.ok_or_else(|| unknown(path))
    }

    fn view(&self, project: &StoredProject) -> Project {
        let clients = self.connections.values();
        let clients = clients.filter(|c| c.project == Some(project.id)).count();
        let runs = 0;
        let (config, problem) = match ProjectConfig::load(&project.path) {
            _ if !project.path.is_dir() => (
                ProjectConfig::default(),
                Some(format!("{} no longer exists", project.path.display())),
            ),
            Ok(config) => (config, None),
            Err(error) => (ProjectConfig::default(), Some(error.0)),
        };
        let mut untrusted = config.commands();
        if untrusted == project.trusted_commands {
            untrusted.clear();
        }
        Project {
            id: project.id,
            path: project.path.clone(),
            state: ProjectState::new(project.intent, clients, runs),
            clients,
            runs,
            max_workers: config.max_workers.min(self.global.max_workers),
            problem,
            untrusted,
        }
    }

    fn log(&mut self, project: ProjectId, message: &str) -> Result<()> {
        info!(project = project.0, message);
        let entry = self.store.log(project, message)?;
        self.publish(project, Event::Logged { entry });
        Ok(())
    }

    fn announce(&mut self, id: ProjectId) -> Result<()> {
        let project = self.view(&self.store.project(id)?);
        self.publish(id, Event::ProjectChanged { project });
        Ok(())
    }

    fn publish(&self, project: ProjectId, event: Event) {
        for connection in self.connections.values() {
            if connection.project == Some(project) {
                let _ = connection.outbox.send(ServerMessage::Event(event.clone()));
            }
        }
    }

    fn send(&self, connection: u64, message: ServerMessage) {
        if let Some(connection) = self.connections.get(&connection) {
            let _ = connection.outbox.send(message);
        }
    }
}

fn unknown(path: &Path) -> Error {
    Error(format!("{} is not a known project", path.display()))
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
