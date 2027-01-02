use super::*;
use crate::config::PROJECT_FILE;
use crate::repository::tests::run_git;
use crate::server::tests::{connect, state, write_earlier};
use crate::store::{By, Compared};
use choreographer_core::assignment::{Assignment, Check, Fit, Misfit, RunEnd};
use choreographer_core::protocol::{Command, ConnectedCall, Reply, SignedCall};
use choreographer_core::recommended::Decision;
use choreographer_core::settled::Subject;
use choreographer_core::usage::RunKind;
use std::fs;

const ALL: &str = "[mcp]\nrecommend_work_decisions = true\nrequest_work_changes = true\n\
    approve_work = true\n";
const CHECKS: &str = "[checks]\ncommands = ['test']\n";

struct Setup {
    temp: tempfile::TempDir,
    state: State,
    project: ProjectId,
    id: AssignmentId,
    base: String,
}

impl Setup {
    /// Work that waits for a review and has changed `db/new`. The user has confirmed all three
    /// permissions.
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path();
        run_git(path, &["init", "--quiet", "--initial-branch=main"]);
        run_git(path, &["config", "user.name", "Test"]);
        run_git(path, &["config", "user.email", "test@example.invalid"]);
        run_git(
            path,
            &["commit", "--quiet", "--allow-empty", "--message", "Base"],
        );
        let base = worktree::run(path, &["rev-parse", "HEAD"]).unwrap();
        let (_, mut state) = state(path);
        let project = state.store.project_at(path).unwrap().id;
        connect(&mut state, project);
        let first = Default::default();
        let id = state.store.add_task(project, "Task", "x", first).unwrap();
        let mut setup = Self {
            temp,
            state,
            project,
            id,
            base,
        };
        setup.settings(CHECKS);
        for permission in [
            Permission::RecommendWorkDecisions,
            Permission::RequestWorkChanges,
            Permission::ApproveWork,
        ] {
            setup.confirm(permission);
        }
        setup
    }

    fn settings(&self, more: &str) {
        write_earlier(
            &self.temp.path().join(PROJECT_FILE),
            &format!("{more}{ALL}"),
        );
    }

    fn confirm(&mut self, permission: Permission) {
        let path = self.temp.path().to_owned();
        let confirm = Command::ConfirmPermission { path, permission };
        self.state.execute(1, confirm).unwrap();
    }

    /// Hands in a new version, whose commit is returned.
    fn hand_in(&mut self, text: &str, passed: bool) -> String {
        let path = self.temp.path();
        fs::create_dir_all(path.join("db")).unwrap();
        fs::write(path.join("db/new"), text).unwrap();
        run_git(path, &["add", "db"]);
        run_git(path, &["commit", "--quiet", "--message", text]);
        let commit = worktree::run(path, &["rev-parse", "HEAD"]).unwrap();
        let checks = [Check {
            command: "test".into(),
            passed,
            output: String::new(),
        }];
        let (id, base) = (self.id, &self.base);
        let store = &mut self.state.store;
        let run = store.start_run(id, RunKind::Work).unwrap();
        store.set_work(id, base, &commit, &checks, None).unwrap();
        let end = RunEnd::ForReview { by_agent: false };
        store.end_run(run, &end, None, None).unwrap();
        commit
    }

    fn call(&mut self, call: SignedCall) -> Result<String> {
        let command = Command::Connected {
            path: self.temp.path().into(),
            call: ConnectedCall::Signed {
                agent: "Codex".into(),
                call,
            },
        };
        match self.state.execute(1, command)? {
            Reply::Text { text } => Ok(text),
            other => panic!("{other:?}"),
        }
    }

    fn approve(&mut self, commit: &str) -> Result<String> {
        self.call(SignedCall::DecideWork {
            assignment: self.id,
            commit: commit.into(),
            decision: ApproachDecision::Approve,
            reason: "Good".into(),
            changes: String::new(),
        })
    }

    fn send_back(&mut self, commit: &str) -> Result<String> {
        self.call(SignedCall::DecideWork {
            assignment: self.id,
            commit: commit.into(),
            decision: ApproachDecision::RequestChanges,
            reason: "Costs".into(),
            changes: "Shorter".into(),
        })
    }

    fn recommend(&mut self, commit: &str) -> Result<String> {
        self.call(SignedCall::Recommend {
            asked: None,
            assignment: Some(self.id),
            commit: Some(commit.into()),
            advice: Advice {
                decision: Some(Decision::Approve),
                reason: "Good".into(),
                ..Advice::default()
            },
        })
    }

    fn shown(&self) -> Assignment {
        self.state.store.assignment(self.id).unwrap().shown
    }
}

#[track_caller]
fn assert_refused(result: Result<String>, expected: &str) {
    let error = result.unwrap_err().0;
    assert!(error.contains(expected), "{error}");
}

#[test]
fn an_approval_is_refused_with_the_reason_unless_everything_allows_it() {
    let mut setup = Setup::new();
    let old = setup.hand_in("one", true);
    assert_refused(setup.approve("abc"), &old);
    assert_refused(setup.approve(&old[..12]), "the whole commit");
    setup.send_back(&old).unwrap();
    assert_refused(setup.approve(&old), "already sent back");

    let failed = setup.hand_in("two", false);
    assert_refused(setup.approve(&old), "not the version that waits");
    assert_refused(setup.approve(&failed), "`test` failed");
    setup.send_back(&failed).unwrap();
    let commit = setup.hand_in("three", true);

    // Together with work that was merged since.
    let misfit = Compared {
        integrated: "tip".into(),
        tree: None,
        fit: Fit::Misfit(Misfit::Conflicts(vec!["db/new".into()])),
        checks: None,
        ..Compared::default()
    };
    let (id, base) = (setup.id, setup.base.clone());
    let checks = setup.state.store.assignment(id).unwrap().checks;
    let mut keep = |compared| {
        let store = &mut setup.state.store;
        store
            .set_work(id, &base, &commit, &checks, compared)
            .unwrap();
    };
    keep(Some(&misfit));
    let refused = setup.approve(&commit);
    assert_refused(refused, "conflicts in db/new");
    let store = &mut setup.state.store;
    store.set_work(id, &base, &commit, &checks, None).unwrap();

    // Stricter rules need no new confirmation.
    setup.settings("[checks]\ncommands = ['test', 'lint']\n");
    assert_refused(setup.approve(&commit), "`lint` did not run");
    for (rules, expected) in [
        ("[review]\nhuman_paths = ['db']\n", "human_paths"),
        ("[review]\nalways_human = true\n", "always_human"),
        ("", "no commands in [checks]"),
    ] {
        let checks = if rules.is_empty() { "" } else { CHECKS };
        setup.settings(&format!("{rules}{checks}"));
        // Some of them are looser than the rules before.
        setup.state.compare_all_permissions();
        setup.confirm(Permission::ApproveWork);
        assert_refused(setup.approve(&commit), expected);
    }
    setup.settings(CHECKS);
    setup.approve(&commit).unwrap();
    assert_eq!(setup.shown().state, AssignmentState::Approved);
    let again = setup.approve(&commit).unwrap();
    assert!(again.contains("already recorded"), "{again}");
    assert_refused(setup.send_back(&commit), "already approved by");

    let page = setup.state.store.settled_by_connected(setup.project, None);
    let newest = &page.unwrap().entries[0];
    assert_eq!(newest.reason, "Good");
    let is_approval = matches!(&newest.subject, Subject::FinishedWork { commit: seen, is_approved: true, .. } if *seen == commit);
    assert!(is_approval, "{newest:?}");
}

#[test]
fn work_goes_back_only_a_few_times_until_the_user_decides() {
    let mut setup = Setup::new();
    setup.state.global.config.max_change_requests = 2;
    for text in ["one", "two"] {
        let commit = setup.hand_in(text, true);
        let told = setup.send_back(&commit).unwrap();
        assert!(told.contains("goes back to its worker"), "{told}");
        let prompt = setup.state.store.assignment(setup.id).unwrap().prompt;
        assert!(
            prompt.starts_with("The connected agent \"Codex\" (not the user) reviewed your work"),
            "{prompt}"
        );
        assert!(prompt.contains("Shorter") && !prompt.contains("Costs"));
    }
    let commit = setup.hand_in("three", true);
    assert_refused(setup.send_back(&commit), "at most 2 times");
    assert_eq!(setup.shown().state, AssignmentState::InReview);
    let by_user = Command::RequestChanges {
        assignment: setup.id,
        commit,
        comment: "Longer".into(),
    };
    setup.state.execute(1, by_user).unwrap();
    let commit = setup.hand_in("four", true);
    setup.send_back(&commit).unwrap();
    // The limit does not hold up an approval.
    let commit = setup.hand_in("five", true);
    setup.send_back(&commit).unwrap();
    let commit = setup.hand_in("six", true);
    assert_refused(setup.send_back(&commit), "at most 2 times");
    setup.approve(&commit).unwrap();
}

#[test]
fn a_recommendation_settles_nothing_and_belongs_to_its_version() {
    let mut setup = Setup::new();
    let commit = setup.hand_in("one", true);
    setup.recommend(&commit).unwrap();
    setup.recommend(&commit).unwrap();
    let shown = setup.shown();
    assert_eq!(shown.state, AssignmentState::InReview);
    assert!(setup.state.runs.is_empty(), "nobody is woken");
    let [advice] = &shown.work_advice[..] else {
        panic!("{:?}", shown.work_advice);
    };
    assert!(advice.is_current && advice.commit == commit);

    setup
        .state
        .store
        .review(setup.id, &commit, Some("Shorter"), By::User)
        .unwrap();
    assert_refused(setup.recommend(&commit), "already sent back by the user");
    setup.hand_in("two", true);
    assert!(!setup.shown().work_advice[0].is_current);
    assert_refused(setup.recommend(&commit), "not the version that waits");

    setup.settings("");
    let file = setup.temp.path().join(PROJECT_FILE);
    write_earlier(&file, "[mcp]\napprove_work = true");
    assert_refused(setup.recommend(&commit), "recommend_work_decisions");
}
