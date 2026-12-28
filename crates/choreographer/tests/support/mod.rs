//! What the integration tests share.
#![allow(dead_code, reason = "each test program uses a part of this")]

use choreographer_client::{Client, Paths, start};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Command, PROTOCOL, Reply, Welcome};
use rustix::process::{Pid, Signal, kill_process};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Output};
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
        let setup = Self { temp, paths };
        setup.repository("project");
        setup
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
        git(&["config", "user.name", "Test"]);
        git(&["config", "user.email", "test@example.invalid"]);
        git(&["commit", "--quiet", "--allow-empty", "--message", "start"]);
        path.canonicalize().unwrap()
    }

    pub fn project(&self) -> PathBuf {
        self.temp.path().join("project").canonicalize().unwrap()
    }

    pub fn command(&self, directory: &Path, args: &[&str]) -> Process {
        let mut command = Process::new(env!("CARGO_BIN_EXE_choreographer"));
        command.args(args).current_dir(directory);
        command.env("CHOREOGRAPHER_HOME", self.paths.home());
        // These tests may be run by an agent of Choreographer.
        command.env_remove("CHOREOGRAPHER_RUN");
        command
    }

    pub fn run(&self, args: &[&str]) -> Output {
        start::output(&mut self.command(&self.project(), args)).unwrap()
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
            Reply::Projects { mut projects } => projects.remove(0),
            other => panic!("{other:?}"),
        }
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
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

pub fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !check() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        // Most checks ask the daemon, which starts git each time. Asking more often slows down
        // all tests that run at the same time.
        thread::sleep(Duration::from_millis(100));
    }
}
