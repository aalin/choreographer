use super::super::{MIGRATIONS, migrate};
use super::*;
use crate::approach;
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::RunEnd;
use choreographer_core::protocol::WorkerCall;
use choreographer_core::usage::RunKind;
use std::path::Path;

/// The name and the comment try to leave their place and to control the terminal.
const CODEX: By<'_> = By::Connected {
    name: "Codex\u{1b}[31m\n\"1\"",
    reason: " It is \u{1b}[31mfaster ",
};
const CALLED: &str = "the connected agent \"Codex '1'\" (not the user)";

fn setup() -> (tempfile::TempDir, Store, ProjectId) {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let project = store.project_at(Path::new("/project")).unwrap().id;
    (temp, store, project)
}

fn parts() -> Vec<Part> {
    vec![Part::new("Which side?", &["left", "right"])]
}

fn right() -> [Answer; 1] {
    [Answer {
        comment: "Go\u{7}".into(),
        ..Answer::option(2)
    }]
}

fn work(store: &mut Store, project: ProjectId, call: &WorkerCall, end: &RunEnd) -> AssignmentId {
    let first = match call {
        WorkerCall::SubmitApproach { .. } => ApproachSetting::Always,
        _ => ApproachSetting::Never,
    };
    let id = store.add_task(project, "Task", "x", first).unwrap();
    hand_in(store, id, call, end);
    id
}

fn hand_in(store: &mut Store, id: AssignmentId, call: &WorkerCall, end: &RunEnd) {
    let run = store.start_run(id, RunKind::Work).unwrap();
    store.end_run(run, end, Some(call), None).unwrap();
}

fn asking(store: &mut Store, project: ProjectId) -> (AssignmentId, QuestionId) {
    let call = WorkerCall::AskQuestion { parts: parts() };
    let id = work(store, project, &call, &RunEnd::Asked);
    let question = store.assignment(id).unwrap().shown.question.unwrap();
    (id, question.id)
}

fn showing(store: &mut Store, project: ProjectId) -> AssignmentId {
    let call = WorkerCall::SubmitApproach {
        text: "Plan".into(),
        parts: parts(),
    };
    work(store, project, &call, &RunEnd::ApproachSubmitted)
}

#[test]
fn each_kind_of_decision_of_a_connected_agent_is_listed_and_never_looks_like_the_users() {
    let (_temp, mut store, project) = setup();
    let (id, question) = asking(&mut store, project);
    let nothing = By::Connected {
        name: "Codex",
        reason: " ",
    };
    assert!(store.answer(id, question, &right(), nothing).is_err());
    store.answer(id, question, &right(), CODEX).unwrap();
    let told = store.assignment(id).unwrap().prompt;
    let expected = format!("The answer to your question, from {CALLED}: right\nComment: Go");
    assert_eq!(told, expected);
    let answered = &store.assignment(id).unwrap().shown.answered;
    let texts = [
        &answered[0].question,
        &answered[0].answer,
        &answered[0].reason,
    ];
    assert_eq!(texts, ["Which side?", "right\nComment: Go", "It is faster"]);
    let late = store.answer(id, question, &right(), By::User);
    assert_eq!(late.unwrap_err().0, "this question was already answered");

    let shown = showing(&mut store, project);
    let comment = "Sim\u{1b}[31mpler";
    store
        .comment_approach(shown, 1, comment, &[], CODEX)
        .unwrap();
    let work = store.assignment(shown).unwrap();
    let known = approach::known(&work.shown).unwrap();
    for told in [&work.prompt, &known] {
        assert!(told.contains("Codex '1'"), "{told}");
        assert!(told.contains("Simpler"), "{told}");
        assert!(
            !told
                .to_lowercase()
                .replace("(not the user)", "")
                .contains("the user")
        );
    }
    let call = WorkerCall::SubmitApproach {
        text: "Plan".into(),
        parts: parts(),
    };
    hand_in(&mut store, shown, &call, &RunEnd::ApproachSubmitted);
    store.approve_approach(shown, 2, &right(), CODEX).unwrap();
    let work = store.assignment(shown).unwrap();
    let known = approach::known(&work.shown).unwrap();
    let agreed = approach::agreed(&work.shown).unwrap();
    for told in [&work.prompt, &known, &agreed] {
        assert!(told.contains("Codex '1'"), "{told}");
        assert!(
            !told
                .to_lowercase()
                .replace("(not the user)", "")
                .contains("the user")
        );
    }

    let asked = QuestionId(store.ask_user(project, &parts()).unwrap().id);
    let message = store.answer_planner(project, asked, &right(), CODEX);
    assert_eq!(message.unwrap().speaker, Speaker::Mcp);
    let idea = store.start_idea(project, "Trains", &[]).unwrap();
    let in_idea = QuestionId(store.ask_in_idea(project, idea, &parts()).unwrap().id);
    let message = store.answer_idea(project, idea, in_idea, &right(), CODEX);
    assert_eq!(message.unwrap().speaker, Speaker::Mcp);
    let codex = SettledBy::Connected {
        name: "Codex '1'".into(),
    };
    let chat = store.chat(project, 9).unwrap();
    let in_idea_too = store.idea(project, idea).unwrap().messages;
    for messages in [chat, in_idea_too] {
        assert_eq!(messages.last().unwrap().settled_by.as_ref(), Some(&codex));
    }
    let who = store.who_answered_planner(asked).unwrap();
    assert_eq!(who.as_ref(), Some(&codex));
    assert_eq!(store.who_answered_idea(in_idea).unwrap(), who);

    let page = store.settled_by_connected(project, None).unwrap();
    assert_eq!((page.unread, page.has_more), (5, false));
    let subjects: Vec<_> = page.entries.iter().map(|one| one.subject.clone()).collect();
    let work = |assignment: AssignmentId| Work {
        assignment,
        tasks: vec![TaskId(assignment.0)],
        title: "Task".into(),
    };
    let version = |version, is_approved, comment: &str| Subject::Approach {
        work: work(shown),
        version,
        is_approved,
        comment: comment.into(),
    };
    let expected = [
        Subject::IdeaQuestion {
            idea,
            title: "Trains".into(),
            question: in_idea,
        },
        Subject::PlannerQuestion { question: asked },
        version(2, true, ""),
        version(1, false, "Simpler"),
        Subject::WorkerQuestion {
            work: work(id),
            question,
        },
    ];
    assert_eq!(subjects, expected);
    for (index, entry) in page.entries.iter().enumerate() {
        assert_eq!((&entry.by, &*entry.reason), (&codex, "It is faster"));
        assert_eq!(entry.question(), "Which side?");
        let answer = if index == 3 { "" } else { "right\nComment: Go" };
        assert_eq!(entry.answer(), answer);
    }
}

#[test]
fn decisions_of_the_user_and_the_planner_are_recorded_but_not_listed() {
    let (_temp, mut store, project) = setup();
    let (id, question) = asking(&mut store, project);
    store.answer(id, question, &right(), By::Planner).unwrap();
    let answers = store.answers(id).unwrap();
    assert_eq!(answers[0].by, Some(SettledBy::Planner));
    assert_eq!(store.assignment(id).unwrap().shown.answered, []);
    let shown = showing(&mut store, project);
    store
        .approve_approach(shown, 1, &right(), By::User)
        .unwrap();
    let approach = store.assignment(shown).unwrap().shown.approach.unwrap();
    assert_eq!(approach.settled_by, Some(SettledBy::User));

    let ask = |store: &mut Store| QuestionId(store.ask_user(project, &parts()).unwrap().id);
    let (answered, dismissed) = (ask(&mut store), ask(&mut store));
    store
        .answer_planner(project, answered, &right(), By::User)
        .unwrap();
    store.dismiss(project, dismissed).unwrap();
    let who = |id| store.who_answered_planner(id).unwrap();
    assert_eq!(
        (who(answered), who(dismissed)),
        (Some(SettledBy::User), None)
    );
    let page = store.settled_by_connected(project, None).unwrap();
    assert_eq!(page, SettledPage::default());
}

#[test]
fn what_was_read_stays_in_the_list_which_comes_in_portions() {
    let (temp, mut store, project) = setup();
    for _ in 0..=PORTION {
        let asked = QuestionId(store.ask_user(project, &parts()).unwrap().id);
        store
            .answer_planner(project, asked, &right(), CODEX)
            .unwrap();
    }
    let page = store.settled_by_connected(project, None).unwrap();
    assert_eq!((page.entries.len(), page.has_more), (PORTION, true));
    let last = page.entries.last().unwrap().id;
    let rest = store.settled_by_connected(project, Some(last)).unwrap();
    assert_eq!((rest.entries.len(), rest.has_more), (1, false));

    let (newest, second) = (page.entries[0].id, page.entries[1].id);
    let other = store.project_at(Path::new("/other")).unwrap().id;
    let one = SettledRead::One(rest.entries[0].id);
    assert!(store.mark_settled_read(other, one).is_err());
    store.mark_settled_read(project, one).unwrap();
    assert_eq!(store.unread_settled(project).unwrap(), PORTION);
    store
        .mark_settled_read(project, SettledRead::UpTo(second))
        .unwrap();
    drop(store);
    let store = Store::open(&temp.path().join("test.db")).unwrap();
    let page = store.settled_by_connected(project, None).unwrap();
    assert_eq!((page.unread, page.entries.len()), (1, PORTION));
    let unread = page.entries.iter().filter(|entry| !entry.is_read);
    let unread: Vec<_> = unread.map(|entry| entry.id).collect();
    assert_eq!(unread, [newest], "it had perhaps not been seen");
}

#[test]
fn nothing_is_claimed_about_answers_from_before() {
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &MIGRATIONS[..30]).unwrap();
    db.execute_batch(
        r#"INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
         INSERT INTO assignments (id, project_id, state, prompt, created_at, approach_first)
             VALUES (1, 1, 'queued', '', 0, 1);
         INSERT INTO tasks (id, project_id, title, description, assignment_id, created_at)
             VALUES (1, 1, 'Task', '', 1, 0);
         INSERT INTO questions (assignment_id, question, options, answer, asked_at)
             VALUES (1, 'Before?', '[]', 'yes', 0);
         INSERT INTO approaches (assignment_id, version, text, parts, state, answers, created_at)
             VALUES (1, 1, 'Plan', '[]', 'approved', 'left', 0);
         INSERT INTO ideas (id, project_id, title, created_at, changed_at)
             VALUES (1, 1, 'Trains', 0, 0);
         INSERT INTO idea_messages (id, idea_id, speaker, text, delivered, asks, created_at)
             VALUES (1, 1, 'planner', 'Which?', 1, '[]', 0);
         INSERT INTO idea_messages (id, idea_id, speaker, text, delivered, closes, created_at)
             VALUES (2, 1, 'user', 'left', 0, 1, 0);"#,
    )
    .unwrap();
    migrate(&mut db, MIGRATIONS).unwrap();
    let mut store = Store::with(db);
    let (project, id) = (ProjectId(1), AssignmentId(1));
    assert_eq!(store.answers(id).unwrap()[0].by, None);
    let work = store.assignment(id).unwrap().shown;
    assert_eq!(work.approach.as_ref().unwrap().settled_by, None);
    for told in [approach::known(&work), approach::agreed(&work)] {
        let told = told.unwrap();
        assert!(told.contains("approved") && told.contains("left"), "{told}");
        assert!(!told.to_lowercase().contains("the user"), "{told}");
    }
    assert_eq!(store.who_answered_idea(QuestionId(1)).unwrap(), None);
    let messages = store.idea(project, IdeaId(1)).unwrap().messages;
    let speakers: Vec<_> = messages.iter().map(|one| one.speaker).collect();
    assert_eq!(speakers, [Speaker::Planner, Speaker::User]);
    let page = store.settled_by_connected(project, None).unwrap();
    assert_eq!(page, SettledPage::default());
}

#[test]
fn a_migration_keeps_reviews_and_decisions() {
    let last = MIGRATIONS.len() - 1;
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &MIGRATIONS[..last]).unwrap();
    db.execute_batch(
        r#"INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
         INSERT INTO assignments (id, project_id, state, prompt, created_at)
             VALUES (1, 1, 'in_review', '', 0);
         INSERT INTO tasks (id, project_id, title, description, assignment_id, created_at)
             VALUES (1, 1, 'Task', '', 1, 0);
         INSERT INTO questions (id, assignment_id, question, options, answer, asked_at)
             VALUES (1, 1, 'Before?', '[]', 'yes', 0);
         INSERT INTO reviews (assignment_id, work_commit, reviewer, approved, comment, created_at)
             VALUES (1, 'one', 'user', 0, 'Shorter', 0), (1, 'two', 'agent', 0, 'Longer', 0);
         INSERT INTO settled (id, project_id, worker_question, decided_by, agent, reason, chosen,
             settled_at, is_read) VALUES (7, 1, 1, 'connected', 'Codex', 'Faster', '[]', 5, 1);"#,
    )
    .unwrap();
    migrate(&mut db, MIGRATIONS).unwrap();
    let store = Store::with(db);
    let id = AssignmentId(1);
    assert_eq!(store.last_reviewed(id).unwrap().as_deref(), Some("one"));
    assert_eq!(store.agent_requests(id).unwrap(), ["Longer"]);
    let page = store.settled_by_connected(ProjectId(1), None).unwrap();
    let [kept] = &page.entries[..] else {
        panic!("{page:?}");
    };
    assert_eq!((kept.id, kept.at, kept.is_read), (SettledId(7), 5, true));
    assert_eq!(kept.reason, "Faster");
}
