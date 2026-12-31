//! Connecting to the daemon and starting it, shared by all clients.

pub mod images;
mod paths;
pub mod start;
pub mod themes;

pub use paths::Paths;

/// Is set for everything that runs inside a run.
pub const RUN_VARIABLE: &str = "CHOREOGRAPHER_RUN";

/// Holds the token that identifies a run when its agent calls us.
pub const TOKEN_VARIABLE: &str = "CHOREOGRAPHER_RUN_TOKEN";

use choreographer_core::protocol::{
    Command, Event, Hello, PROTOCOL, Reply, Request, ServerMessage, Welcome,
};
use rustix::process::{Pid, Signal, kill_process};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::VecDeque;
use std::fmt;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const GREETING_TIMEOUT: Duration = Duration::from_secs(5);
const START_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub enum ConnectError {
    NotRunning,
    /// The running daemon speaks another protocol version.
    Incompatible(Welcome),
    Io(io::Error),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectError::NotRunning => f.write_str("the daemon is not running"),
            ConnectError::Incompatible(daemon) => write!(
                f,
                "the running daemon (version {}, process {}) does not match this program",
                daemon.version, daemon.pid
            ),
            ConnectError::Io(error) => write!(f, "could not talk to the daemon: {error}"),
        }
    }
}

impl std::error::Error for ConnectError {}

impl From<io::Error> for ConnectError {
    fn from(error: io::Error) -> Self {
        ConnectError::Io(error)
    }
}

pub struct Client {
    sender: Sender,
    receiver: Receiver,
    /// Events that arrived while waiting for a reply.
    events: VecDeque<Event>,
}

pub struct Sender {
    stream: UnixStream,
    next_id: u64,
}

pub struct Receiver(BufReader<UnixStream>);

impl Client {
    pub fn connect(paths: &Paths) -> Result<Self, ConnectError> {
        Self::greet(paths).map_err(|error| match error {
            ConnectError::Io(error) if is_gone(&error) => ConnectError::NotRunning,
            other => other,
        })
    }

    fn greet(paths: &Paths) -> Result<Self, ConnectError> {
        let mut stream = UnixStream::connect(paths.socket())?;
        set_greeting_timeout(&stream, Some(GREETING_TIMEOUT))?;
        send(&mut stream, &Hello { protocol: PROTOCOL })?;
        let mut receiver = Receiver(BufReader::new(stream.try_clone()?));
        let welcome: Welcome = receiver.read()?;
        if welcome.protocol != PROTOCOL {
            return Err(ConnectError::Incompatible(welcome));
        }
        set_greeting_timeout(&stream, None)?;
        Ok(Self {
            sender: Sender { stream, next_id: 1 },
            receiver,
            events: VecDeque::new(),
        })
    }

    /// Connects, and starts this program as the daemon first if none is running.
    pub fn connect_or_start(paths: &Paths) -> Result<Self, ConnectError> {
        Self::connect_or_start_with(paths, std::env::current_exe()?)
    }

    /// Like [`Self::connect_or_start`], for programs that do not contain the daemon.
    pub fn connect_or_start_with(
        paths: &Paths,
        program: impl AsRef<Path>,
    ) -> Result<Self, ConnectError> {
        let mut daemon = match Self::connect(paths) {
            Err(ConnectError::NotRunning) => start_daemon(paths, program.as_ref())?,
            other => return other,
        };
        let deadline = Instant::now() + START_TIMEOUT;
        loop {
            match Self::connect(paths) {
                Err(ConnectError::NotRunning) => {}
                other => return other,
            }
            match daemon.try_wait()? {
                // It found the lock taken. Either another client started a daemon at the same
                // time, or a daemon that just ended had not released the lock yet. Trying
                // again is right in both cases.
                Some(status) if status.success() && Instant::now() < deadline => {
                    daemon = start_daemon(paths, program.as_ref())?;
                }
                None if Instant::now() < deadline => {}
                _ => {
                    let message = format!("it did not start. See {}", paths.log().display());
                    return Err(ConnectError::Io(io::Error::other(message)));
                }
            }
            sleep(Duration::from_millis(20));
        }
    }

    /// Sends a command and waits for its reply.
    pub fn request(&mut self, command: Command) -> io::Result<Reply> {
        let sent = self.sender.send(command)?;
        loop {
            match self.receiver.next()? {
                ServerMessage::Response { id, result } if id == sent => return Ok(result),
                ServerMessage::Response { .. } => {}
                ServerMessage::Event(event) => self.events.push_back(*event),
            }
        }
    }

    /// Waits for the next event.
    pub fn next_event(&mut self) -> io::Result<Event> {
        if let Some(event) = self.events.pop_front() {
            return Ok(event);
        }
        loop {
            if let ServerMessage::Event(event) = self.receiver.next()? {
                return Ok(*event);
            }
        }
    }

    /// Waits for an event that has not arrived yet, but not longer than `patience`. Events that
    /// arrived before the last reply are older than that reply, so they do not count.
    /// [`Self::next_event`] still returns all of them.
    pub fn wait(&mut self, patience: Duration) -> io::Result<Option<&Event>> {
        let stream = &self.sender.stream;
        stream.set_read_timeout(Some(patience))?;
        // This takes nothing away, so an event that arrives in parts is not lost.
        let arrived = self.receiver.0.fill_buf().map(|_| ());
        stream.set_read_timeout(None)?;
        match arrived {
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Ok(None);
            }
            other => other?,
        }
        match self.receiver.next()? {
            ServerMessage::Event(event) => self.events.push_back(*event),
            ServerMessage::Response { .. } => return Ok(None),
        }
        Ok(self.events.back())
    }

    /// Another handle of the connection. Shutting it down ends a request that waits for its reply.
    pub fn connection(&self) -> io::Result<UnixStream> {
        self.sender.stream.try_clone()
    }

    /// Separates sending from receiving, for clients that do both at the same time.
    pub fn split(self) -> (Sender, Receiver) {
        (self.sender, self.receiver)
    }
}

impl Sender {
    /// Sends a command and returns the ID that its response will carry.
    pub fn send(&mut self, command: Command) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        send(&mut self.stream, &Request { id, command })?;
        Ok(id)
    }
}

impl Receiver {
    /// Waits for the next message. A closed connection is an error.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> io::Result<ServerMessage> {
        self.read()
    }

    fn read<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        let mut line = String::new();
        if self.0.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "the daemon closed the connection",
            ));
        }
        Ok(serde_json::from_str(&line)?)
    }
}

/// Whether an error during the greeting means that there is no daemon.
fn is_gone(error: &io::Error) -> bool {
    match error.kind() {
        // There is no socket, or a killed daemon left it behind.
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => true,
        // The daemon ended just now.
        ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::BrokenPipe => true,
        _ => false,
    }
}

/// Sets how long the greeting waits for the daemon.
fn set_greeting_timeout(
    stream: &UnixStream,
    timeout: Option<Duration>,
) -> Result<(), ConnectError> {
    stream
        .set_read_timeout(timeout)
        .map_err(|error| match error.kind() {
            // macOS refuses to set options of a socket that the other side has closed, so the
            // daemon ended just now. This is not in `is_gone`, because a socket path that is too
            // long gives the same kind of error.
            ErrorKind::InvalidInput => ConnectError::NotRunning,
            _ => ConnectError::Io(error),
        })
}

fn send<T: Serialize>(stream: &mut UnixStream, message: &T) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    stream.write_all(&line)
}

/// Starts a daemon that outlives the terminal.
fn start_daemon(paths: &Paths, program: &Path) -> io::Result<Child> {
    paths.create()?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(paths.log())?;
    let mut command = std::process::Command::new(program);
    if let Some((name, value)) = paths.override_variable() {
        command.env(name, value);
    }
    command
        .args(["daemon", "run"])
        // The daemon must not keep a project directory or a mounted volume in use.
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log);
    // No process group here: a group leader cannot start the new session that the daemon needs
    // to outlive the terminal.
    start::spawn(&mut command)
}

/// Ends a daemon that this program cannot talk to, and waits until it is gone.
pub fn terminate_daemon(paths: &Paths, daemon: &Welcome) -> io::Result<()> {
    let pid = i32::try_from(daemon.pid).ok().and_then(Pid::from_raw);
    let pid = pid.ok_or_else(|| io::Error::other("the daemon reported an invalid process ID"))?;
    kill_process(pid, Signal::TERM)?;
    let deadline = Instant::now() + START_TIMEOUT;
    while UnixStream::connect(paths.socket()).is_ok() {
        if Instant::now() > deadline {
            return Err(io::Error::other("the old daemon did not stop"));
        }
        sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only macOS reports the closed socket here. Elsewhere the next read or write does.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_daemon_that_ends_before_a_timeout_is_set_is_gone() {
        for timeout in [Some(GREETING_TIMEOUT), None] {
            let (client, daemon) = UnixStream::pair().unwrap();
            drop(daemon);
            let result = set_greeting_timeout(&client, timeout);
            assert!(
                matches!(result, Err(ConnectError::NotRunning)),
                "{timeout:?}: {result:?}"
            );
        }
    }

    #[test]
    fn a_socket_path_that_is_too_long_does_not_mean_that_the_daemon_is_gone() {
        let error = UnixStream::connect(format!("/tmp/{}", "x".repeat(200))).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert!(!is_gone(&error));
    }
}
