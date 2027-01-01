//! What the integration tests share.
#![allow(dead_code, reason = "each test program uses a part of this")]

use choreographer_client::{Client, Paths, start};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Command, Event, PROTOCOL, Reply, Welcome};
use rustix::process::{Pid, Signal, kill_process};
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, symlink};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A separate installation with one project. Its daemon ends with the test.
pub struct Setup {
    pub temp: tempfile::TempDir,
    pub paths: Paths,
}

impl Setup {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(temp.path().join("home")).unwrap();
        // The daemon would copy the program to here. macOS checks each new program at its first
        // start, one after the other for the whole computer, which takes 2 seconds for ours. A
        // link is no new program, and the daemon keeps it.
        let program = paths.program();
        let mut directory = DirBuilder::new();
        directory.recursive(true).mode(0o700);
        directory.create(program.parent().unwrap()).unwrap();
        symlink(env!("CARGO_BIN_EXE_choreographer"), program).unwrap();
        let setup = Self { temp, paths };
        setup.repository("project");
        setup
    }

    /// Puts the scripted agents next to the project. The programs are links, for the same reason
    /// as above, so a test must not write to them. What they share is a copy.
    pub fn fake_agents(&self) {
        let support = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support");
        let file = |name: &str| self.temp.path().join(name);
        fs::copy(support.join("fake-agent"), file("fake-agent")).unwrap();
        for name in ["fake-claude", "fake-codex"] {
            symlink(support.join(name), file(name)).unwrap();
        }
    }

    pub fn repository(&self, name: &str) -> PathBuf {
        let path = self.temp.path().join(name);
        fs::create_dir(&path).unwrap();
        let git = |args: &[&str]| {
            let mut git = Process::new("git");
            git.arg("-C").arg(&path).args(args);
            assert!(start::spawn(&mut git).unwrap().wait().unwrap().success());
        };
        git(&["init", "--quiet"]);
        let config = OpenOptions::new()
            .append(true)
            .open(path.join(".git/config"));
        // Cleaning up in the background is not worth it here, and doubles the time of a commit.
        let settings = "[user]\nname = Test\nemail = test@example.invalid\n\
                        [maintenance]\nauto = false\n";
        config.unwrap().write_all(settings.as_bytes()).unwrap();
        git(&["commit", "--quiet", "--allow-empty", "--message", "start"]);
        path.canonicalize().unwrap()
    }

    pub fn project(&self) -> PathBuf {
        self.temp.path().join("project").canonicalize().unwrap()
    }

    pub fn command(&self, directory: &Path, args: &[&str]) -> Process {
        let mut command = self.process(env!("CARGO_BIN_EXE_choreographer"), directory);
        command.args(args);
        command
    }

    /// A program that uses this installation.
    fn process(&self, program: impl AsRef<OsStr>, directory: &Path) -> Process {
        let mut command = Process::new(program);
        command.current_dir(directory);
        command.env("CHOREOGRAPHER_HOME", self.paths.home());
        // These tests may be run by an agent of Choreographer.
        command.env_remove("CHOREOGRAPHER_RUN");
        command
    }

    pub fn run(&self, args: &[&str]) -> Output {
        start::output(&mut self.command(&self.project(), args)).unwrap()
    }

    /// The program and the arguments that start `choreographer mcp` without a role. It ends with
    /// the exit status of the server.
    ///
    /// The daemon refuses decisions from below the nearest agent above such a server. That must
    /// not be an agent that runs the tests, so the server gets one of its own: a shell that is
    /// called `claude`.
    pub fn connected_command(&self) -> [String; 5] {
        let agent = self.temp.path().join("claude");
        if !agent.exists() {
            symlink("/bin/sh", &agent).unwrap();
        }
        let agent = agent.to_str().unwrap();
        // Without the second command, the shell would replace itself with the server.
        let script = "\"$1\" mcp; exit $?";
        let server = env!("CARGO_BIN_EXE_choreographer");
        [agent, "-c", script, "claude", server].map(String::from)
    }

    /// Starts `choreographer mcp` like an agent that the user connected, with pipes for its
    /// requests and answers. It ends with its requests.
    pub fn connected_agent(&self) -> ConnectedAgent {
        let [agent, arguments @ ..] = self.connected_command();
        let mut command = self.process(agent, &self.project());
        command.args(arguments);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let shell = start::spawn(&mut command).unwrap();
        ConnectedAgent { shell }
    }

    /// Connects, and starts the daemon if necessary.
    pub fn start(&self) -> Client {
        Client::connect_or_start_with(&self.paths, env!("CARGO_BIN_EXE_choreographer")).unwrap()
    }

    pub fn open(&self) -> Client {
        let mut client = self.start();
        open(&mut client, &self.project());
        client
    }

    pub fn pid(&self) -> u32 {
        greet(&self.paths, PROTOCOL).pid
    }

    pub fn state(&self, client: &mut Client) -> ProjectState {
        self.status(client).state
    }

    pub fn status(&self, client: &mut Client) -> Project {
        let path = Some(self.project());
        match client.request(Command::Status { path }).unwrap() {
            Reply::Projects { mut projects, .. } => projects.remove(0),
            other => panic!("{other:?}"),
        }
    }
}

/// The shell from [`Setup::connected_agent`]. It is waited for also if the test fails, or it would
/// stay in the table of processes until all tests are over.
///
/// A test that takes the pipes must drop them first, as it does if it declares them later.
pub struct ConnectedAgent {
    pub shell: Child,
}

impl Drop for ConnectedAgent {
    fn drop(&mut self) {
        drop(self.shell.stdin.take());
        drop(self.shell.stdout.take());
        let _ = self.shell.wait();
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        if thread::panicking() {
            // The test may have killed the daemon. A new one ends what that one left behind.
            let program = env!("CARGO_BIN_EXE_choreographer");
            let _ = Client::connect_or_start_with(&self.paths, program);
        }
        self.run(&["daemon", "stop"]);
    }
}

pub fn open(client: &mut Client, path: &Path) -> (Project, Vec<String>) {
    match client.request(Command::Open { path: path.into() }).unwrap() {
        Reply::Opened(opened) => {
            let history = opened.history.into_iter().map(|entry| entry.message);
            (opened.project, history.collect())
        }
        other => panic!("{other:?}"),
    }
}

pub fn greet(paths: &Paths, protocol: u32) -> Welcome {
    let mut stream = UnixStream::connect(paths.socket()).unwrap();
    writeln!(stream, "{{\"protocol\":{protocol}}}").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

pub fn kill(pid: u32, signal: Signal) {
    kill_process(Pid::from_raw(pid as i32).unwrap(), signal).unwrap();
}

/// Runs the cases of a long test at the same time. Each needs a [`Setup`] of its own.
pub fn at_once<T: Send>(cases: impl IntoIterator<Item = T>, test: impl Fn(T) + Sync) {
    let test = &test;
    thread::scope(|scope| {
        for case in cases {
            scope.spawn(move || test(case));
        }
    });
}

/// Only matters when something is broken, so it is long enough for a very busy computer.
const PATIENCE: Duration = Duration::from_secs(120);

/// Waits for something that the daemon does not announce, such as a file or the end of a process.
/// Use [`happens`] to ask the daemon.
pub fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    let mut pause = Duration::from_millis(5);
    while !check() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(100));
    }
}

/// Asks the daemon again each time it announces a change, until the check succeeds. The client
/// must have opened the project, or it hears nothing.
pub fn happens(client: &mut Client, what: &str, check: impl FnMut(&mut Client) -> bool) {
    happens_after(client, what, is_news, check);
}

/// Whether an event is more than a step of an agent.
pub fn is_news(event: &Event) -> bool {
    !matches!(event, Event::Activity { .. } | Event::PlannerText { .. })
}

/// The same, but only asks again after events that can make a difference.
pub fn happens_after(
    client: &mut Client,
    what: &str,
    is_news: impl Fn(&Event) -> bool,
    check: impl FnMut(&mut Client) -> bool,
) {
    happens_or(client, |_| what.into(), is_news, check);
}

/// The same, but `explain` says after the time is over what was waited for and how things are.
pub fn happens_or(
    client: &mut Client,
    explain: impl FnOnce(&mut Client) -> String,
    is_news: impl Fn(&Event) -> bool,
    mut check: impl FnMut(&mut Client) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    while !check(client) {
        if Instant::now() >= deadline {
            panic!("timed out: {}", explain(client));
        }
        // Each question makes the daemon start git, so it is only asked when there is news. The
        // limit is for the few things that it does not announce.
        let until = Instant::now() + Duration::from_secs(1);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            // Zero would mean no limit.
            if left.is_zero() || client.wait(left).unwrap().is_some_and(&is_news) {
                break;
            }
        }
        // Several events often belong together.
        thread::sleep(Duration::from_millis(20));
    }
}
