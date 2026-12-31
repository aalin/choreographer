use super::overview::overview;
use super::*;
use crate::repository::tests::{repository, run_git};
use crate::runs::check_log;
use crate::server::tests::{connect, state};
use crate::store::RunId;
use crate::supervise::Active;
use crate::worktree::INTEGRATION;
use choreographer_core::assignment::{Assignment, Check, Question};
use choreographer_core::graph::{Milestone, MilestoneId, TaskId};
use choreographer_core::known::Known;
use choreographer_core::project::Project;
use choreographer_core::protocol::Plan;
use choreographer_core::question::{Part, QuestionId};
use choreographer_core::usage::RunKind;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

/// A project with a worker that is in its worktree now.
struct Setup {
    temp: tempfile::TempDir,
    server: Server,
    project: PathBuf,
    worktree: PathBuf,
    base: String,
    id: AssignmentId,
    run: RunId,
}

impl Setup {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let (project, worktree) = (root.join("project"), root.join("worktree"));
        fs::create_dir_all(project.join("src")).unwrap();
        repository(&project);
        fs::write(project.join(".gitignore"), ".env\n").unwrap();
        fs::write(project.join("src/a.rs"), "one\ntwo\nthree\n").unwrap();
        run_git(&project, &["add", "--all"]);
        run_git(&project, &["commit", "--quiet", "--message", "base"]);
        run_git(&project, &["branch", INTEGRATION]);
        let base = commit_of(&project, "HEAD").unwrap();

        let (paths, mut state) = state(&root);
        let known = state.store.project_at(&project).unwrap().id;
        let store = &mut state.store;
        let id = store
            .add_task(known, "Task", "x", Default::default())
            .unwrap();
        let run = store.start_run(id, RunKind::Work).unwrap();
        store.set_base(id, &base).unwrap();
        let place = worktree.to_str().unwrap();
        let branch = work_branch(id);
        run_git(
            &project,
            &["worktree", "add", "--quiet", "-b", &branch, place],
        );
        let mut active = Active::new(run, known, Some(1), "token".into());
        active.changes = Changes::Files(worktree.clone());
        state.runs.insert(Owner::Assignment(id), active);
        let server = Server {
            state: Arc::new(Mutex::new(state)),
            paths: Arc::new(paths),
            stop: channel().0,
        };
        Self {
            temp,
            server,
            project,
            worktree,
            base,
            id,
            run,
        }
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.worktree.join(name), text).unwrap();
    }

    fn read(&self, call: ReadCall) -> Result<String> {
        match self.server.read_call(&self.project, call)? {
            Reply::Text { text } => Ok(text),
            other => panic!("{other:?}"),
        }
    }

    fn changes(&self, files: &[&str], start: usize) -> Result<String> {
        self.read(ReadCall::ReadChanges {
            assignment: self.id,
            files: files.iter().map(|file| (*file).to_owned()).collect(),
            start,
        })
    }

    fn checks(&self) -> String {
        let (assignment, start) = (self.id, 0);
        self.read(ReadCall::ReadChecks { assignment, start })
            .unwrap()
    }

    fn files(&self, paths: &[&str], of_work: bool) -> Result<String> {
        self.lines(paths, of_work, None, None)
    }

    fn lines(
        &self,
        paths: &[&str],
        of_work: bool,
        from_line: Option<usize>,
        to_line: Option<usize>,
    ) -> Result<String> {
        self.read(ReadCall::ReadFiles {
            assignment: of_work.then_some(self.id),
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            from_line,
            to_line,
            start: 0,
        })
    }
}

#[test]
fn unfinished_changes_are_read_without_ignored_files_and_without_touching_the_worktree() {
    let setup = Setup::new();
    setup.write("src/a.rs", "one\n2\nthree\n");
    setup.write("new.rs", "new\n");
    setup.write(".env", "SECRET=1\n");
    let index = setup.project.join(".git/worktrees/worktree/index");
    let before = fs::read(&index).unwrap();

    let list = setup.changes(&[], 0).unwrap();
    assert!(list.contains("Version: unfinished work, as its files are now"));
    assert!(list.contains(&setup.base), "{list}");
    assert!(list.contains("The project has no checks"), "{list}");
    assert!(list.contains("added new.rs (+1 -0)\nchanged src/a.rs (+1 -1)"));
    let diff = setup.changes(&["src", "new.rs"], 0).unwrap();
    assert!(diff.contains("\n-two\n+2\n"), "{diff}");
    assert!(diff.contains("\n+new"), "{diff}");
    for text in [&list, &diff] {
        assert!(!text.contains(".env") && !text.contains("SECRET"), "{text}");
    }
    let error = setup.changes(&[".env"], 0).unwrap_err().0;
    assert!(error.contains("Not changed by this work: .env"), "{error}");
    assert_eq!(fs::read(&index).unwrap(), before);

    let other = setup.temp.path().canonicalize().unwrap().join("other");
    fs::create_dir(&other).unwrap();
    repository(&other);
    setup.server.state().store.project_at(&other).unwrap();
    let (assignment, start) = (setup.id, 0);
    for call in [
        ReadCall::ReadChanges {
            assignment,
            files: Vec::new(),
            start,
        },
        ReadCall::ReadChecks { assignment, start },
        ReadCall::ReadFiles {
            assignment: Some(assignment),
            paths: Vec::new(),
            from_line: None,
            to_line: None,
            start,
        },
    ] {
        let error = setup.server.read_call(&other, call).unwrap_err().0;
        assert_eq!(error, "this project has no assignment 1");
    }
}

#[test]
fn a_long_diff_is_cut_and_can_be_read_on() {
    let setup = Setup::new();
    let lines: Vec<_> = (0..6000).map(|n| format!("line {n}")).collect();
    setup.write("long", &lines.join("\n"));
    let (mut start, mut found) = (0, Vec::new());
    loop {
        let part = setup.changes(&["long"], start).unwrap();
        assert!(part.chars().count() < ANSWER + 2_000);
        let added = part.lines().filter_map(|line| line.strip_prefix("+line "));
        found.extend(added.map(|line| format!("line {line}")));
        let Some((_, next)) = part.split_once("and start: ") else {
            break;
        };
        start = next.trim_end_matches(']').parse().unwrap();
    }
    assert!(start > 0);
    assert_eq!(found, lines);
    assert!(setup.changes(&["long"], 1_000_000).is_err());
}

#[test]
fn failed_checks_come_with_their_output_and_say_which_version_they_are_about() {
    let setup = Setup::new();
    fs::write(
        setup.worktree.join("choreographer.toml"),
        "[checks]\ncommands = [\"one\", \"two\"]\n",
    )
    .unwrap();
    fs::copy(
        setup.worktree.join("choreographer.toml"),
        setup.project.join("choreographer.toml"),
    )
    .unwrap();
    let text = setup.checks();
    assert!(
        text.contains("checks have not run for this work yet"),
        "{text}"
    );

    run_git(&setup.worktree, &["add", "--all"]);
    run_git(&setup.worktree, &["commit", "--quiet", "--message", "x"]);
    let commit = commit_of(&setup.worktree, "HEAD").unwrap();
    let output: Vec<_> = (1..=100).map(|n| format!("line {n}")).collect();
    let directory = setup.server.run_directory(setup.run).unwrap();
    fs::write(directory.join(check_log(1)), output.join("\n") + "\n").unwrap();
    let check = |command: &str, passed, output: &[String]| Check {
        command: command.into(),
        passed,
        output: output.join("\n"),
    };
    let checks = [
        check("one", true, &["fine".into()]),
        check("two", false, &output[40..]),
    ];
    let store = |setup: &Setup| {
        let store = &mut setup.server.state().store;
        let result = store.set_work(setup.id, &setup.base, &commit, &checks, None);
        result.unwrap();
    };
    store(&setup);
    let text = setup.checks();
    let expected = format!("Checks: 1 of 2 passed, for commit {commit}.\nThey belong to");
    assert!(text.contains(&expected), "{text}");
    assert!(text.contains("passed: one\nfailed: two"), "{text}");
    let (end, whole) = text.split_once("--- All of the output of two\n").unwrap();
    assert!(end.contains("\nline 41\n") && !end.contains("line 40\n"));
    assert_eq!(whole, output.join("\n"));
    assert!(!text.contains("fine"));

    setup.write("src/a.rs", "changed");
    assert!(setup.checks().contains("The work has changed since"));
    let saved = Changes::Saved {
        base: setup.base.clone(),
        commit: commit.clone(),
    };
    let owner = Owner::Assignment(setup.id);
    setup.server.state().set_changes(owner, saved);
    assert!(setup.checks().contains("checks run on it at this moment"));
}

#[test]
fn files_of_a_worktree_are_read_but_nothing_ignored_and_nothing_outside() {
    let setup = Setup::new();
    let outside = setup.temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("file"), "SECRET").unwrap();
    setup.write(".env", "SECRET");
    setup.write("src/new.rs", "a\n\tb\nc\nd\n");
    fs::write(setup.worktree.join("binary"), b"a\0b").unwrap();
    let link = |target: &Path, name: &str| symlink(target, setup.worktree.join(name)).unwrap();
    link(&outside.join("file"), "out");
    link(&outside, "outdir");
    link(Path::new(".env"), "secret");
    link(Path::new("src"), "inner");
    let pipe = setup.worktree.join("pipe");
    rustix::fs::mkfifoat(rustix::fs::CWD, &pipe, rustix::fs::Mode::RWXU).unwrap();
    // A file that git knows can become a pipe, too.
    fs::remove_file(setup.worktree.join(".gitignore")).unwrap();
    setup.write(".gitignore", ".env\n");

    let text = setup.files(&["src/new.rs", "src/a.rs"], true).unwrap();
    assert!(text.contains("Files of its worktree\nVersion: unfinished work"));
    assert!(
        text.contains("--- src/new.rs: 4 lines\na\n    b\nc\nd"),
        "{text}"
    );
    let text = setup.lines(&["src/new.rs"], true, Some(2), Some(3));
    let text = text.unwrap();
    assert!(text.ends_with("lines 2 to 3 of 4\n    b\nc"), "{text}");
    let text = setup.files(&["binary"], true).unwrap();
    assert!(
        text.ends_with("binary: a binary file with 3 bytes"),
        "{text}"
    );
    let text = setup.files(&["."], true).unwrap();
    assert!(text.contains("\nsrc/ (2 files)") && text.contains("\nout (link)"));
    assert!(!text.contains(".env") && !text.contains("pipe"), "{text}");

    for name in ["out", "secret", "inner"] {
        let text = setup.files(&[name], true).unwrap();
        assert!(text.contains("Links are not followed"), "{name}: {text}");
        assert!(!text.contains("SECRET"), "{name}: {text}");
    }
    let absolute = outside.join("file");
    for (path, reason) in [
        (".env", "git ignores it"),
        ("./.env", "git ignores it"),
        ("outdir/file", "`outdir` in this path is a link"),
        ("inner/a.rs", "`inner` in this path is a link"),
        ("../outside/file", "must not have `..`"),
        ("src/../../outside/file", "must not have `..`"),
        (absolute.to_str().unwrap(), "from the root of the project"),
        (".git", "belongs to git"),
        (".GIT/config", "belongs to git"),
        ("pipe", "no normal file"),
        ("missing", "no such file"),
    ] {
        let error = setup.files(&[path], true).unwrap_err().0;
        assert!(error.contains(reason), "{path}: {error}");
        assert!(!error.contains("SECRET"), "{path}: {error}");
    }
    // Something that git names can also be exchanged for a pipe.
    let known = setup.worktree.join("src/a.rs");
    fs::remove_file(&known).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &known, rustix::fs::Mode::RWXU).unwrap();
    let error = setup.files(&["src/a.rs"], true).unwrap_err().0;
    assert!(error.contains("no normal file"), "{error}");
}

#[test]
fn without_a_worktree_the_saved_work_or_the_integration_branch_is_read() {
    let setup = Setup::new();
    setup.write("src/a.rs", "changed\n");
    let text = setup.files(&["src/a.rs"], false).unwrap();
    let head = format!(
        "Files of the integration branch {INTEGRATION}, commit {}",
        setup.base
    );
    assert!(text.starts_with(&head), "{text}");
    assert!(text.ends_with("one\ntwo\nthree"), "{text}");
    assert!(setup.files(&["../x"], false).is_err());

    run_git(&setup.worktree, &["commit", "--quiet", "-am", "saved"]);
    let asked = choreographer_core::protocol::WorkerCall::AskQuestion {
        parts: vec![Part::new("Which?", &[])],
    };
    let end = choreographer_core::assignment::RunEnd::Asked;
    let mut state = setup.server.state();
    state.end_run(setup.id, &end, Some(&asked), None).unwrap();
    drop(state);
    let text = setup.files(&["src/a.rs"], true).unwrap();
    assert!(text.contains("Files of its saved work"), "{text}");
    assert!(text.ends_with("changed"), "{text}");

    setup.server.state().cancel(setup.id).unwrap();
    let error = setup.files(&["src/a.rs"], true).unwrap_err().0;
    assert!(error.contains("no worktree any more"), "{error}");
    assert!(error.contains("integration branch"), "{error}");
}

/// What the daemon knows of a project with this many tasks, each with work.
struct Overview {
    project: Project,
    plan: Plan,
    assignments: Vec<Assignment>,
    log: Vec<choreographer_core::protocol::LogEntry>,
}

impl Overview {
    fn new(tasks: usize, title: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        state.global.config.min_free_disk_gb = 0;
        let stored = state.store.project_at(temp.path()).unwrap();
        connect(&mut state, stored.id);
        for number in 1..=tasks {
            let title = format!("{title} {number}");
            let store = &mut state.store;
            store
                .add_task(stored.id, &title, "x", Default::default())
                .unwrap();
            state
                .log(stored.id, &format!("Task {number}: {title}"))
                .unwrap();
        }
        let assignments = state.store.assignments(stored.id).unwrap().into_iter();
        Self {
            project: state.view(&stored).unwrap(),
            plan: state.plan(stored.id).unwrap(),
            assignments: assignments.map(|work| work.shown).collect(),
            log: state.store.history(stored.id, 10).unwrap(),
        }
    }

    /// Removes the work on a task, which can then have needs.
    fn open(&mut self, index: usize, needs: &[i64]) {
        use choreographer_core::graph::{Progress, Readiness};
        let state = &mut self.plan.states[index];
        state.progress = Progress::Open;
        let work = state.assignment.take();
        self.assignments.retain(|one| Some(one.id) != work);
        state.readiness = match needs {
            [] => Readiness::NeedsSpecification,
            _ => Readiness::Blocked,
        };
        let needs = needs.iter().copied().map(TaskId);
        self.plan.graph.tasks[index].depends_on = needs.collect();
    }

    fn text(&self, questions: &[Question]) -> String {
        let known = Known {
            project: Some(&self.project),
            plan: &self.plan,
            assignments: &self.assignments,
        };
        overview(known, &self.project, questions, &[], &self.log)
    }
}

/// The entries below a title.
fn below<'a>(text: &'a str, title: &str) -> &'a str {
    let (_, rest) = text.split_once(&format!("{title}:")).unwrap();
    rest.split("\n\n").next().unwrap().trim()
}

#[test]
fn an_overview_says_what_happens_and_what_waits_for_whom() {
    let mut now = Overview::new(6, "Title");
    for (index, state) in [
        AssignmentState::Running,
        AssignmentState::InReview,
        AssignmentState::Failed,
        AssignmentState::Done,
    ]
    .into_iter()
    .enumerate()
    {
        now.assignments[index].state = state;
        now.plan.states[index].progress = choreographer_core::graph::Progress::of(Some(state));
    }
    now.assignments[2].summary = Some("It broke\nin the middle".into());
    now.open(4, &[1]);
    now.open(5, &[]);
    now.plan.graph.milestones = vec![Milestone {
        id: MilestoneId(1),
        title: "First".into(),
        goal: String::new(),
    }];
    for task in &mut now.plan.graph.tasks {
        task.milestone = Some(MilestoneId(1));
    }
    let question = Question::new(QuestionId(7), vec![Part::new("Which?", &[])]);
    let text = now.text(&[question]);

    assert!(
        text.contains("State: active. New work can start now."),
        "{text}"
    );
    for (title, expected) in [
        (
            "not finished",
            "- Milestone 1 \"First\": 1 of 6 tasks finished",
        ),
        (
            "Worked on now",
            "- Task 1 \"Title 1\" (assignment 1): working",
        ),
        (
            "Waits for the user",
            "- Planner: \"Which?\" (question 7)\n- Review: Task 2 \"Title 2\" (assignment 2)",
        ),
        (
            "Waits for the planner",
            "- Task 6 \"Title 6\": needs instructions",
        ),
        ("free worker", "- Task 5 \"Title 5\": after 1"),
        (
            "Blocked or failed",
            "- Task 3 \"Title 3\" (assignment 3): failed: retry or cancel, because: It broke in \
             the middle",
        ),
    ] {
        assert_eq!(below(&text, title), expected, "{text}");
    }
    let events = below(&text, "the newest first");
    assert_eq!(events.lines().count(), 6, "{events}");
    assert!(events.lines().next().unwrap().ends_with("Task 6: Title 6"));
    assert!(
        events.contains("Task 2: Title 2 (now assignment 2)"),
        "{events}"
    );

    now.project.state = choreographer_core::project::ProjectState::Idle;
    assert!(now.text(&[]).contains("only while the project is open"));
}

#[test]
fn an_overview_of_a_large_project_stays_short_and_says_what_is_missing() {
    let mut now = Overview::new(90, &"A very long title\nwith \u{1b}[31mcolors ".repeat(10));
    for (index, work) in now.assignments.iter_mut().enumerate() {
        work.state = match index % 3 {
            0 => AssignmentState::Running,
            1 => AssignmentState::NeedsInput,
            _ => AssignmentState::Failed,
        };
        work.summary = Some("A long reason ".repeat(50));
    }
    let text = now.text(&[]);
    let size = text.chars().count();
    assert!(size <= 6_000 && size > 5_000, "{size}");
    for title in ["Worked on now", "Waits for the user", "Blocked or failed"] {
        let entries = below(&text, title);
        assert!(entries.lines().count() > 2, "{entries}");
        let shown = entries.lines().count() - 1;
        let note = format!("- {} more are left out, see read_plan", 30 - shown);
        assert!(entries.ends_with(&note), "{entries}");
    }
    assert!(!text.contains('\u{1b}'));
}
