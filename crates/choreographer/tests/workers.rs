//! Tests the real program with a scripted agent: from a task to a commit, and everything that
//! can go wrong on the way.

mod support;

use choreographer_client::Client;
use choreographer_core::assignment::{Assignment, AssignmentState, Outcome};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Command, Reply};
use rustix::process::{Pid, Signal, test_kill_process};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use support::{Setup, eventually, kill, open};

struct Workers {
    setup: Setup,
}

impl Workers {
    fn new() -> Self {
        Self::with_settings("")
    }

    /// `settings` is the project's `choreographer.toml`.
    fn with_settings(settings: &str) -> Self {
        let setup = Setup::new();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake-claude");
        let agent = setup.temp.path().join("claude");
        fs::copy(source, &agent).unwrap();
        fs::create_dir_all(setup.paths.home()).unwrap();
        let config = format!("min_free_disk_gb = 0\n[claude]\nprogram = {agent:?}\n");
        fs::write(setup.paths.config(), config).unwrap();
        if !settings.is_empty() {
            fs::write(setup.project().join("choreographer.toml"), settings).unwrap();
        }
        Self { setup }
    }

    fn git(&self, args: &[&str]) -> String {
        let mut git = Process::new("git");
        let output = git.arg("-C").arg(self.setup.project()).args(args).output();
        let output = output.unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {errors}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// The messages that the agent got in all sessions.
    fn messages(&self) -> Vec<String> {
        let sessions = fs::read_dir(self.setup.temp.path().join("sessions")).unwrap();
        let file = |session: fs::DirEntry| session.path().join("messages");
        let sessions = sessions.map(|session| fs::read_to_string(file(session.unwrap())));
        sessions.map(Result::unwrap).collect()
    }

    /// A file outside the worktrees that scripts can write to.
    fn file(&self, name: &str) -> PathBuf {
        self.setup.temp.path().join(name)
    }
}

fn add(client: &mut Client, workers: &Workers, title: &str, script: &str) {
    let command = Command::AddTask {
        path: workers.setup.project(),
        title: title.into(),
        description: script.into(),
    };
    done(client, command);
}

fn done(client: &mut Client, command: Command) {
    assert_eq!(client.request(command).unwrap(), Reply::Done);
}

fn assignments(client: &mut Client, workers: &Workers) -> Vec<Assignment> {
    let path = workers.setup.project();
    match client.request(Command::Open { path }).unwrap() {
        Reply::Opened { assignments, .. } => assignments,
        other => panic!("{other:?}"),
    }
}

/// Waits until the first assignment is in the state.
fn wait(client: &mut Client, workers: &Workers, state: AssignmentState) -> Assignment {
    wait_for(client, workers, 0, state)
}

fn wait_for(
    client: &mut Client,
    workers: &Workers,
    index: usize,
    state: AssignmentState,
) -> Assignment {
    let mut last = None;
    eventually(&format!("assignment {index} is {state:?}"), || {
        last = Some(assignments(client, workers)[index].clone());
        let last = last.as_ref().unwrap();
        let ended = [
            AssignmentState::Done,
            AssignmentState::Failed,
            AssignmentState::Cancelled,
        ];
        assert!(
            last.state == state || !ended.contains(&last.state),
            "{last:?}"
        );
        last.state == state
    });
    last.unwrap()
}

fn read_pid(file: &Path) -> Pid {
    let mut pid = None;
    eventually("the script wrote its process ID", || {
        let text = fs::read_to_string(file).unwrap_or_default();
        pid = text.trim().parse().ok().and_then(Pid::from_raw);
        pid.is_some()
    });
    pid.unwrap()
}

fn wait_until_gone(pid: Pid) {
    eventually("the process is gone", || test_kill_process(pid).is_err());
}

#[test]
fn a_task_becomes_one_commit_on_its_own_branch() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    add(
        &mut client,
        &workers,
        "Add a file",
        "echo hello > new; submit changed 'Added it.'",
    );
    let assignment = wait(&mut client, &workers, AssignmentState::Done);
    assert_eq!(assignment.outcome, Some(Outcome::Changed));
    assert_eq!(assignment.summary.as_deref(), Some("Added it."));

    let branch = "choreographer/work/1";
    let message = "Add a file\n\nAdded it.\n\nChoreographer-Assignment: 1";
    assert_eq!(workers.git(&["log", "-1", "--format=%B", branch]), message);
    assert_eq!(workers.git(&["show", &format!("{branch}:new")]), "hello");
    let count = [
        "rev-list",
        "--count",
        "choreographer/integration..choreographer/work/1",
    ];
    assert_eq!(workers.git(&count), "1");
    assert_eq!(workers.git(&["status", "--porcelain"]), "");
    assert!(!workers.setup.project().join("new").exists());

    let id = assignment.id;
    let activity = client
        .request(Command::Activity { assignment: id })
        .unwrap();
    let lines = vec!["turn 1".into(), "Turn ended".into()];
    assert_eq!(
        activity,
        Reply::Activity {
            assignment: id,
            lines
        }
    );
}

#[test]
fn the_files_decide_whether_something_changed() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    add(
        &mut client,
        &workers,
        "Claims a change",
        "submit changed 'Trust me.'",
    );
    add(
        &mut client,
        &workers,
        "Hides a change",
        "echo x > new; submit no_change 'Nothing.'",
    );
    let claimed = wait_for(&mut client, &workers, 0, AssignmentState::Done);
    let hidden = wait_for(&mut client, &workers, 1, AssignmentState::Done);
    assert_eq!(claimed.outcome, Some(Outcome::NoChange));
    assert_eq!(hidden.outcome, Some(Outcome::Changed));
}

#[test]
fn an_answer_continues_the_same_session() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    let script = "if [ $turn = 1 ]; then echo half > new; ask 'Continue?'
        else echo \"$message\" >> new; submit changed Done; fi";
    add(&mut client, &workers, "Needs a decision", script);
    let assignment = wait(&mut client, &workers, AssignmentState::NeedsInput);
    let question = assignment.question.unwrap();
    assert_eq!(
        (question.question.as_str(), question.options.len()),
        ("Continue?", 2)
    );

    let answer = Command::Answer {
        assignment: assignment.id,
        answer: "yes".into(),
    };
    done(&mut client, answer.clone());
    assert!(matches!(
        client.request(answer).unwrap(),
        Reply::Error { .. }
    ));
    let assignment = wait(&mut client, &workers, AssignmentState::Done);
    assert_eq!(assignment.question, None);
    let content = workers.git(&["show", "choreographer/work/1:new"]);
    assert_eq!(content, "half\nThe answer to your question: yes");
    assert_eq!(workers.messages().len(), 1);
}

#[test]
fn a_worker_without_a_result_is_reminded_once_and_can_be_retried() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    let script = "[ $turn -lt 3 ] || submit research 'Found it.'";
    add(&mut client, &workers, "Forgets to report", script);
    let failed = wait(&mut client, &workers, AssignmentState::Failed);
    assert!(failed.summary.unwrap().contains("without a result"));
    assert!(workers.messages()[0].contains("call submit_work"));

    let assignment = failed.id;
    done(&mut client, Command::Retry { assignment });
    eventually("the retry succeeds", || {
        assignments(&mut client, &workers)[0].state == AssignmentState::Done
    });
}

#[test]
fn a_crashing_worker_is_given_up_after_three_attempts() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Crashes", "kill -9 $$");
    let failed = wait(&mut client, &workers, AssignmentState::Failed);
    assert_eq!(
        failed.summary.as_deref(),
        Some("The worker crashed 3 times")
    );
}

#[test]
fn workers_cannot_push() {
    let workers = Workers::new();
    let remote = workers.file("remote.git");
    let remote = remote.to_str().unwrap();
    workers.git(&["init", "--quiet", "--bare", remote]);
    workers.git(&["remote", "add", "origin", remote]);
    let log = workers.file("log");
    let script = format!(
        "for target in origin '{remote}'; do
            git -C . push \"$target\" HEAD:refs/heads/stolen && echo pushed >> '{log}'
        done
        git fetch origin && echo fetched >> '{log}'
        submit no_change Done",
        log = log.display()
    );
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Pushes", &script);
    wait(&mut client, &workers, AssignmentState::Done);
    assert_eq!(fs::read_to_string(log).unwrap(), "fetched\n");
}

#[test]
fn work_finishes_without_a_client_but_nothing_new_starts() {
    let workers = Workers::with_settings("max_workers = 1");
    let (started, go) = (workers.file("started"), workers.file("go"));
    let script = format!(
        "touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done; submit no_change Done",
        started.display(),
        go.display()
    );
    let mut client = workers.setup.open();
    add(&mut client, &workers, "First", &script);
    add(&mut client, &workers, "Second", "submit no_change Done");
    eventually("the first task runs", || started.exists());
    assert_eq!(
        assignments(&mut client, &workers)[1].state,
        AssignmentState::Queued
    );
    drop(client);

    let mut observer = workers.setup.start();
    eventually("the project is draining", || {
        workers.setup.state(&mut observer) == ProjectState::Draining
    });
    fs::write(go, "").unwrap();
    eventually("the project is idle", || {
        workers.setup.state(&mut observer) == ProjectState::Idle
    });
    // Only the first one had a session.
    assert_eq!(workers.messages().len(), 1);

    let mut client = workers.setup.open();
    wait_for(&mut client, &workers, 1, AssignmentState::Done);
}

/// Works on something, and starts a process in a session of its own, like Claude does.
fn long_task(pid: &Path) -> String {
    format!(
        "if [ $turn = 1 ]; then
            echo unfinished > new
            perl -MPOSIX -e 'setsid; $SIG{{INT}} = \"IGNORE\"; exec \"sleep\", \"60\"' &
            echo $! > '{}'
            hang
        fi
        echo finished >> new
        submit changed Done",
        pid.display()
    )
}

fn assert_continued(client: &mut Client, workers: &Workers) {
    wait(client, workers, AssignmentState::Done);
    let content = workers.git(&["show", "choreographer/work/1:new"]);
    assert_eq!(content, "unfinished\nfinished");
    assert_eq!(workers.messages().len(), 1, "it was the same session");
}

#[test]
fn stopping_a_project_ends_its_processes_and_keeps_the_work() {
    let workers = Workers::new();
    let pid = workers.file("pid");
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Long", &long_task(&pid));
    let process = read_pid(&pid);
    let path = workers.setup.project();
    done(&mut client, Command::Stop { path });
    wait_until_gone(process);
    eventually("the run has ended", || {
        workers.setup.status(&mut client).runs == 0
    });
    assert_eq!(workers.setup.state(&mut client), ProjectState::Stopped);
    assert_eq!(
        workers.git(&["show", "choreographer/work/1:new"]),
        "unfinished"
    );
    assert_continued(&mut client, &workers);
}

#[test]
fn stopping_the_daemon_ends_the_workers_of_all_projects() {
    let workers = Workers::new();
    let pid = workers.file("pid");
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Long", &long_task(&pid));
    let process = read_pid(&pid);
    assert!(workers.setup.run(&["daemon", "stop"]).status.success());
    assert!(
        test_kill_process(process).is_err(),
        "the command waits for the workers"
    );
    let mut client = workers.setup.open();
    assert_continued(&mut client, &workers);
}

#[test]
fn work_continues_after_the_daemon_was_killed() {
    let workers = Workers::new();
    let pid = workers.file("pid");
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Long", &long_task(&pid));
    let process = read_pid(&pid);
    kill(workers.setup.pid(), Signal::KILL);
    // The connection closes when the daemon has really ended.
    while client.next_event().is_ok() {}
    let mut client = workers.setup.open();
    wait_until_gone(process);
    assert_continued(&mut client, &workers);
}

#[test]
fn a_running_task_can_be_cancelled() {
    let workers = Workers::new();
    let pid = workers.file("pid");
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Long", &long_task(&pid));
    let process = read_pid(&pid);
    let assignment = assignments(&mut client, &workers)[0].id;
    done(&mut client, Command::Cancel { assignment });
    wait(&mut client, &workers, AssignmentState::Cancelled);
    wait_until_gone(process);
}

#[test]
fn a_silent_worker_is_stopped() {
    let workers = Workers::with_settings("[limits]\nidle_minutes = 0.02");
    let mut client = workers.setup.open();
    add(&mut client, &workers, "Hangs", "hang");
    let failed = wait(&mut client, &workers, AssignmentState::Failed);
    assert!(failed.summary.unwrap().contains("No output"));
}

#[test]
fn setup_commands_need_trust_and_come_from_the_users_checkout() {
    let workers = Workers::with_settings(
        "[workspace]\nsetup = [\"echo user >> $LOG\"]\nenv = { LOG = \"setup.log\" }",
    );
    let mut client = workers.setup.open();
    // The worker's own version of the settings must have no effect, not even on later tasks.
    let script = "echo 'workspace.setup = [\"echo worker >> setup.log\"]' > choreographer.toml
        submit changed Done";
    add(&mut client, &workers, "First", script);
    add(&mut client, &workers, "Second", "submit no_change Done");
    let (project, _) = open(&mut client, &workers.setup.project());
    assert_eq!(
        assignments(&mut client, &workers)[0].state,
        AssignmentState::Queued
    );
    let trust = Command::Trust {
        path: project.path,
        commands: project.untrusted,
    };
    done(&mut client, trust);
    for index in [0, 1] {
        wait_for(&mut client, &workers, index, AssignmentState::Done);
        let file = format!("choreographer/work/{}:setup.log", index + 1);
        assert_eq!(workers.git(&["show", &file]), "user");
    }
}

#[test]
fn a_failing_setup_command_is_reported() {
    let workers = Workers::with_settings("[workspace]\nsetup = [\"echo broken >&2; exit 3\"]");
    let mut client = workers.setup.open();
    let (project, _) = open(&mut client, &workers.setup.project());
    let trust = Command::Trust {
        path: project.path,
        commands: project.untrusted,
    };
    done(&mut client, trust);
    add(
        &mut client,
        &workers,
        "Never starts",
        "submit no_change Done",
    );
    let failed = wait(&mut client, &workers, AssignmentState::Failed);
    assert!(failed.summary.unwrap().contains("broken"));
}

#[test]
fn a_session_that_the_agent_does_not_know_is_replaced() {
    let workers = Workers::new();
    let mut client = workers.setup.open();
    let script = "if [ -z \"$(ls \"$sessions/../asked\" 2>/dev/null)\" ]; then
            touch \"$sessions/../asked\"; ask 'Continue?'
        else submit no_change Done; fi";
    add(&mut client, &workers, "Forgotten", script);
    let assignment = wait(&mut client, &workers, AssignmentState::NeedsInput).id;
    fs::remove_dir_all(workers.file("sessions")).unwrap();
    let answer = "yes".into();
    done(&mut client, Command::Answer { assignment, answer });
    wait(&mut client, &workers, AssignmentState::Done);
    let messages = &workers.messages()[0];
    assert!(
        messages.starts_with("Forgotten"),
        "it got the whole task: {messages}"
    );
    assert!(messages.contains("Continue?\nAnswer: yes"), "{messages}");
}

#[test]
fn a_process_that_detached_from_its_worker_is_stopped() {
    let workers = Workers::new();
    let pid = workers.file("pid");
    let mut client = workers.setup.open();
    // The parent ends at once, so nothing links the process to the worker any more. It is our
    // own program because macOS hides the environment of the programs that come with it.
    let script = format!(
        "mkfifo '{fifo}'
        (CHOREOGRAPHER_RUN_TOKEN=x '{program}' mcp <> '{fifo}' > /dev/null 2>&1 & echo $! > '{pid}')
        submit no_change Done",
        program = env!("CARGO_BIN_EXE_choreographer"),
        fifo = workers.file("fifo").display(),
        pid = pid.display(),
    );
    add(&mut client, &workers, "Leaves a server", &script);
    wait(&mut client, &workers, AssignmentState::Done);
    wait_until_gone(read_pid(&pid));
}
