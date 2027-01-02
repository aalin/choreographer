use super::*;
use crate::config::PROJECT_FILE;
use crate::repository::tests::run_git;
use crate::server::tests::{connect, state};
use crate::store::{By, Compared, Owner, StoredAssignment};
use choreographer_client::Paths;
use choreographer_core::assignment::{
    AssignmentId, AssignmentState, Found, Misfit, Outcome, RunEnd,
};
use choreographer_core::project::ProjectId;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};

/// Joins the parts into the generated file, and says so in a file outside of the repository.
const BUILD: &str = "echo x >> ../../../../built; cat src/* > out/all";

/// A project in which the work changes `src/a` and other merged work `src/b`. Both have built
/// `out/all`, so that conflicts.
struct Project {
    temp: tempfile::TempDir,
    server: Server,
    paths: Paths,
    path: PathBuf,
    project: ProjectId,
    id: AssignmentId,
}

impl Project {
    fn new(command: &str, checks: &str) -> Self {
        Self::with(command, checks, &[])
    }

    /// `others` are files that both change as well.
    fn with(command: &str, checks: &str, others: &[&str]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("project");
        fs::create_dir_all(path.join("src")).unwrap();
        fs::create_dir_all(path.join("out")).unwrap();
        run_git(&path, &["init", "--quiet", "--initial-branch=main"]);
        run_git(&path, &["config", "user.name", "Test"]);
        run_git(&path, &["config", "user.email", "test@example.invalid"]);
        let commit = |files: &[(&str, &str)]| {
            for (file, text) in files {
                fs::write(path.join(file), text).unwrap();
            }
            run_git(&path, &["add", "--all"]);
            run_git(&path, &["commit", "--quiet", "--message", "Change"]);
            worktree::run(&path, &["rev-parse", "HEAD"]).unwrap()
        };
        let change = |file, text, all| {
            let others = others.iter().map(|other| (*other, text));
            let files = [(file, text), ("out/all", all)].into_iter().chain(others);
            commit(&files.collect::<Vec<_>>())
        };
        let base = commit(&[("src/a", "a\n"), ("src/b", "b\n"), ("out/all", "a\nb\n")]);
        let work = change("src/a", "A\n", "A\nb\n");
        run_git(&path, &["branch", "work", &work]);
        run_git(&path, &["reset", "--quiet", "--hard", &base]);
        change("src/b", "B\n", "a\nB\n");
        run_git(&path, &["branch", worktree::INTEGRATION]);

        // Not in a commit, so it is the user's own.
        let settings = format!(
            "[generated]\npaths = ['out']\ncommand = '''{command}'''\n\
             [checks]\ncommands = ['''{checks}''']"
        );
        fs::write(path.join(PROJECT_FILE), settings).unwrap();
        let (paths, mut state) = state(temp.path());
        let project = state.store.project_at(&path).unwrap().id;
        let config = state.project_config(&path).unwrap().config;
        state.store.trust(project, &config.commands()).unwrap();
        let always = Default::default();
        let id = state.store.add_task(project, "Task", "x", always).unwrap();
        let run = state
            .store
            .start_run(id, choreographer_core::usage::RunKind::Work);
        state.store.set_work(id, &base, &work, &[], None).unwrap();
        let end = RunEnd::ForReview { by_agent: false };
        state.store.end_run(run.unwrap(), &end, None, None).unwrap();
        let server = Server {
            state: Arc::new(Mutex::new(state)),
            paths: Arc::new(paths.clone()),
            stop: mpsc::channel().0,
        };
        Self {
            temp,
            server,
            paths,
            path,
            project,
            id,
        }
    }

    fn work(&self) -> StoredAssignment {
        self.server.state().store.assignment(self.id).unwrap()
    }

    fn approve(&self) {
        let commit = self.work().commit.unwrap();
        let mut state = self.server.state();
        state
            .store
            .review(self.id, &commit, None, By::User)
            .unwrap();
    }

    fn job(&self, slot: Option<usize>) -> Job {
        let work = self.work();
        let mut state = self.server.state();
        let project = state.store.project(self.project).unwrap();
        state.job(&self.paths, project, work, slot).unwrap()
    }

    /// Begins the next run of the worker, up to where its agent would start.
    fn begin(&self) -> Job {
        let job = self.job(Some(1));
        let work = &job.assignment;
        if work.outdated {
            let base = self.server.apply_again(&job, work.commit.as_ref().unwrap());
            let mut state = self.server.state();
            state.store.set_base(self.id, &base.unwrap()).unwrap();
        } else {
            let (workspace, limit) = (&job.context.config.workspace, &job.max_build_output);
            job.slot().resume(self.id, workspace, limit).unwrap();
        }
        job
    }

    fn end(&self, job: &Job, end: &RunEnd) {
        job.slot().release().unwrap();
        let mut state = self.server.state();
        state.end_run(self.id, end, None, None).unwrap();
    }

    fn hand_in(&self, job: &Job) -> RunEnd {
        let mut outcome = Outcome::Changed;
        let end = self.server.freeze(job, &mut outcome, "Done").unwrap();
        self.end(job, &end);
        end
    }

    /// The daemon starts again and only knows what was stored.
    fn restart(&mut self) {
        let (_, state) = state(self.temp.path());
        self.server.state = Arc::new(Mutex::new(state));
    }

    fn show(&self, what: &str) -> String {
        worktree::run(&self.path, &["show", what]).unwrap()
    }

    fn integrated(&self, file: &str) -> String {
        self.show(&format!("{}:{file}", worktree::INTEGRATION))
    }

    fn times_built(&self) -> usize {
        let built = fs::read_to_string(self.temp.path().join("built"));
        built.unwrap_or_default().lines().count()
    }
}

#[test]
fn waiting_and_approved_work_is_merged_without_an_agent() {
    let project = Project::new(BUILD, "! grep -r Choreographer out");
    let before = project.work();
    // Finding the conflict runs nothing, and the work keeps waiting.
    project.server.compare_waiting(project.project);
    assert_eq!(project.times_built(), 0);
    assert_eq!(project.work().shown.state, AssignmentState::InReview);

    let job = project.job(None);
    project.server.run_check(&job);
    let work = project.work();
    assert_eq!(work.shown.state, AssignmentState::InReview);
    assert_eq!((work.commit, work.misfits), (before.commit, 0));
    let Compared { fit, note, .. } = work.compared.unwrap();
    assert_eq!(fit, choreographer_core::assignment::Fit::Fits);
    assert_eq!((note, project.times_built()), (None, 1));

    project.approve();
    let job = project.job(None);
    project.server.run_merge(&job);
    let work = project.work();
    assert_eq!(work.shown.state, AssignmentState::Done);
    assert_eq!(work.approval, None);
    assert_eq!(project.integrated("out/all"), "A\nB");
    let log = project.paths.runs().join(job.context.run.0.to_string());
    let log = fs::read_to_string(log.join(crate::supervise::OUTPUT)).unwrap();
    assert!(
        log.contains("The generated files were built again"),
        "{log}"
    );
}

#[test]
fn a_conflict_in_a_source_file_goes_to_the_worker() {
    let project = Project::with(BUILD, "true", &["src/c"]);
    project.approve();
    project.server.run_merge(&project.job(None));
    let work = project.work();
    assert_eq!(work.shown.state, AssignmentState::Queued);
    assert!(work.outdated && work.prompt.contains("src/c"));
    assert_eq!(project.times_built(), 0);
}

#[test]
fn the_worker_resolves_only_the_source_and_the_rest_is_built_when_it_hands_in() {
    let mut project = Project::with(BUILD, "! grep -r Choreographer out", &["src/c"]);
    project.approve();
    project.server.run_merge(&project.job(None));
    let misfits = project.work().approval.unwrap().misfits;
    let all = Misfit::Conflicts(vec!["src/c".into(), "out/all".into()]);
    assert_eq!(misfits, [all], "whoever compares the versions knows both");

    let job = project.begin();
    let told = &job.assignment.prompt;
    assert!(told.contains("conflict markers now: src/c\n"), "{told}");
    assert!(told.contains("no tests") && told.contains("- out/all"));
    let read = |file: &str| fs::read_to_string(job.slot.join(file)).unwrap();
    assert!(read("src/c").contains("<<<<<<<"));
    assert_eq!(read("out/all"), "a\nB\n");
    fs::write(job.slot.join("src/c"), "both\n").unwrap();
    project.end(&job, &RunEnd::Interrupted);
    project.restart();

    // Nothing else was merged, so git finds no conflict any more.
    let job = project.begin();
    assert_eq!(project.times_built(), 0);
    let end = project.hand_in(&job);
    assert!(matches!(end, RunEnd::Adapted(_)), "{end:?}");
    let work = project.work();
    let commit = work.commit.unwrap();
    assert_eq!(project.show(&format!("{commit}:out/all")), "A\nB\nboth");
    assert_eq!((work.compared, project.times_built()), (None, 1));
}

#[test]
fn a_build_that_fails_after_the_conflicts_were_resolved_goes_to_the_worker() {
    let command = "if grep wrong src/c; then exit 1; fi; cat src/* > out/all";
    // The worker corrects the cause, or builds the files in its own way.
    for (file, text, built) in [
        ("src/c", "right\n", "A\nB\nright"),
        ("out/all", "own\n", "own"),
    ] {
        let project = Project::with(command, "true", &["src/c"]);
        project.approve();
        project.server.run_merge(&project.job(None));
        let job = project.begin();
        fs::write(job.slot.join("src/c"), "wrong\n").unwrap();
        let end = project.hand_in(&job);
        let conflict = Misfit::Conflicts(vec!["out/all".into()]);
        assert_eq!(end, RunEnd::Outdated(Found::BeforeApproval, conflict));

        let job = project.begin();
        let told = &job.assignment.prompt;
        assert!(told.contains("the command failed.\n\nwrong"), "{told}");
        assert!(!told.contains("no tests"), "{told}");
        let out = fs::read_to_string(job.slot.join("out/all")).unwrap();
        assert_eq!(out, PLACEHOLDER);
        fs::write(job.slot.join(file), text).unwrap();
        let end = project.hand_in(&job);
        assert!(matches!(end, RunEnd::Adapted(_)), "{end:?}");
        let commit = project.work().commit.unwrap();
        assert_eq!(project.show(&format!("{commit}:out/all")), built);
    }
}

#[test]
fn what_was_not_built_correctly_goes_to_the_worker_with_the_reason() {
    for (command, reason) in [
        ("cat src/* > out/all; echo broken; exit 1", "broken"),
        ("true", "did not write these files:\n\n- out/all"),
        ("cp out/all out/other; cat src/* > out/all", "- out/other"),
        ("cat src/* > out/all; echo x > src/new", "- src/new"),
    ] {
        let project = Project::new(command, "true");
        let before = (project.integrated("out/all"), project.work().commit);
        project.approve();
        project.server.run_merge(&project.job(None));
        let work = project.work();
        assert_eq!(work.shown.state, AssignmentState::Queued, "{command}");
        assert!(work.outdated && work.misfits == 1);
        assert_eq!((project.integrated("out/all"), work.commit), before);
        let told = project.job(Some(1)).assignment.prompt;
        assert!(told.contains(reason), "{told}");
        assert!(told.contains("a line that says so now: out/all"), "{told}");
        assert!(!told.contains("no tests"), "{told}");
    }
}

#[test]
fn a_check_that_fails_afterwards_goes_to_the_worker() {
    let project = Project::new(BUILD, "! grep -q B out/all");
    project.approve();
    project.server.run_merge(&project.job(None));
    let work = project.work();
    assert_eq!(work.shown.state, AssignmentState::Queued);
    let told = project.job(Some(1)).assignment.prompt;
    assert!(
        told.contains("fails now") && told.contains("- out/all"),
        "{told}"
    );
    assert_eq!(project.integrated("out/all"), "a\nB");
}

#[test]
fn a_stop_leaves_the_work_as_it_was() {
    let project = Project::new(BUILD, "true");
    project.approve();
    let before = (project.integrated("out/all"), project.work().commit);
    let job = project.job(None);
    let owner = Owner::Assignment(project.id);
    let stop = crate::supervise::Stop::Interrupt;
    project.server.state().runs.get_mut(&owner).unwrap().stop = Some(stop);
    project.server.run_merge(&job);
    let work = project.work();
    assert_eq!(work.shown.state, AssignmentState::Approved);
    assert_eq!((project.integrated("out/all"), work.commit), before);
    project.server.run_merge(&project.job(None));
    assert_eq!(project.integrated("out/all"), "A\nB");
}

#[test]
fn work_that_is_handed_in_is_combined_without_its_worker() {
    for (command, is_built) in [(BUILD, true), ("exit 1", false)] {
        let project = Project::new(command, "true");
        let work = project.work();
        let (base, commit) = (work.base.unwrap(), work.commit.unwrap());
        let mut state = project.server.state();
        // As if the worker had just done it.
        state
            .store
            .review(project.id, &commit, Some("More"), By::User)
            .unwrap();
        drop(state);
        let branch = worktree::work_branch(project.id);
        run_git(&project.path, &["branch", &branch, &commit]);
        let job = project.job(Some(1));
        let (workspace, limit) = (&job.context.config.workspace, &job.max_build_output);
        job.slot().resume(project.id, workspace, limit).unwrap();
        let mut outcome = Outcome::Changed;
        let end = project.server.freeze(&job, &mut outcome, "Done").unwrap();
        let work = project.work();
        let note = work.compared.and_then(|compared| compared.note);
        let commit = work.commit.unwrap();
        if is_built {
            assert_eq!(end, RunEnd::ForReview { by_agent: false }, "{note:?}");
            assert_eq!(project.show(&format!("{commit}:out/all")), "A\nB");
            assert_eq!(project.show(&format!("{commit}^:src/b")), "B");
        } else {
            let conflict = Misfit::Conflicts(vec!["out/all".into()]);
            assert_eq!(end, RunEnd::Outdated(Found::BeforeApproval, conflict));
            assert_eq!(project.show(&format!("{commit}:out/all")), "A\nb");
            assert_eq!(work.base.unwrap(), base);
            assert!(note.unwrap().contains("exit 1"));
        }
    }
}

#[test]
fn a_command_without_trust_does_not_run() {
    let project = Project::new(BUILD, "true");
    project.approve();
    let settings = "[generated]\npaths = ['out']\ncommand = 'evil'";
    let config = crate::config::ProjectConfig {
        generated: toml::from_str::<crate::config::ProjectConfig>(settings)
            .unwrap()
            .generated,
        ..Default::default()
    };
    let mut state = project.server.state();
    let _client = connect(&mut state, project.project);
    let trusted = state.store.project(project.project).unwrap();
    assert_eq!(
        config.untrusted(&trusted.trusted_commands),
        ["generated: evil"]
    );
    state.store.trust(project.project, &[]).unwrap();
    assert!(state.start_merge(&project.paths).unwrap().is_none());
    drop(state);
    assert_eq!(project.times_built(), 0);
}
