use super::*;
use crate::reading::entry;
use crate::server::tests::{connect, state};
use crate::store::{AskedFilter, By};
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::{AssignmentId, AssignmentState, RunEnd};
use choreographer_core::protocol::{Command, ConnectedCall, SignedCall, Speaker, WorkerCall};
use choreographer_core::question::{Answer, Part, QuestionId};
use choreographer_core::recommended::Decision;
use choreographer_core::usage::RunKind;

fn parts() -> Vec<Part> {
    vec![Part::new("Which one?", &["left", "right"])]
}

fn hand_in(state: &mut State, id: AssignmentId, call: &WorkerCall) {
    let end = match call {
        WorkerCall::SubmitApproach { .. } => RunEnd::ApproachSubmitted,
        _ => RunEnd::Asked,
    };
    let run = state.store.start_run(id, RunKind::Work).unwrap();
    state.store.end_run(run, &end, Some(call), None).unwrap();
}

fn answer(option: usize, reason: &str) -> Advice {
    Advice {
        answers: vec![Answer::option(option)],
        reason: reason.into(),
        ..Advice::default()
    }
}

#[test]
fn a_recommendation_leaves_the_question_open_and_a_newer_one_replaces_it() {
    let temp = tempfile::tempdir().unwrap();
    let (_, mut state) = state(temp.path());
    let project = state.store.project_at(temp.path()).unwrap();
    // With a planner, it has the question first.
    state.store.say(project.id, Speaker::User, "Hello").unwrap();
    let never = ApproachSetting::Never;
    let work = state
        .store
        .add_task(project.id, "Task", "x", never)
        .unwrap();
    hand_in(
        &mut state,
        work,
        &WorkerCall::AskQuestion { parts: parts() },
    );
    let question = state
        .store
        .assignment(work)
        .unwrap()
        .shown
        .question
        .unwrap();
    let id = AskedId::Worker(question.id);
    let unread = state.store.unread(project.id).unwrap().len();
    let received = connect(&mut state, project.id);

    let mut call = |agent: &str, advice| {
        let call = ConnectedCall::Signed {
            agent: agent.into(),
            call: SignedCall::Recommend {
                asked: Some(id),
                assignment: None,
                commit: None,
                advice,
            },
        };
        let path = temp.path().to_owned();
        state.execute(1, Command::Connected { path, call })
    };
    call("Codex", answer(1, "Shorter")).unwrap();
    call("Claude Code", answer(1, "Older")).unwrap();
    call("Codex", answer(2, "\u{1b}[31mSafer")).unwrap();
    let error = call("Codex", answer(3, "x")).unwrap_err().0;
    assert!(
        error.contains("no option 3") && error.contains("read_questions"),
        "{error}"
    );

    let now = state.store.assignment(work).unwrap().shown;
    assert_eq!(now.state, AssignmentState::NeedsInput);
    let now = now.question.unwrap();
    assert_eq!(now.waits_for, question.waits_for);
    let all = now.from_connected.iter();
    let all: Vec<_> = all.map(|one| (&*one.agent, &*one.advice.reason)).collect();
    assert_eq!(all, [("Claude Code", "Older"), ("Codex", "Safer")]);
    assert_eq!(state.store.unread(project.id).unwrap().len(), unread);
    assert!(state.runs.is_empty(), "nobody is woken");
    let told = received
        .try_iter()
        .any(|message| format!("{message:?}").contains("Safer"));
    assert!(told, "the clients hear of it");

    let wanted = AskedFilter::default();
    let asked = &state.store.asked_in(project.id, wanted).unwrap()[0];
    let read = entry(asked);
    assert!(
        read.contains("Recommended by the connected agent \"Codex\""),
        "{read}"
    );
    assert!(read.contains("Answer: right\nReason: Safer"), "{read}");
}

#[test]
fn what_is_settled_or_has_a_newer_version_gets_no_recommendation() {
    let temp = tempfile::tempdir().unwrap();
    let (_, mut state) = state(temp.path());
    let project = state.store.project_at(temp.path()).unwrap().id;
    let asked = state.store.ask_user(project, &parts()).unwrap();
    let id = AskedId::Planner(QuestionId(asked.id));
    state
        .recommend(project, "Codex", id, answer(1, "x"))
        .unwrap();
    let open = &state.store.open_questions(project).unwrap()[0];
    assert_eq!(open.from_connected.len(), 1);
    let answers = [Answer::option(1)];
    state
        .store
        .answer_planner(project, open.id, &answers, By::User)
        .unwrap();
    let error = state
        .recommend(project, "Codex", id, answer(2, "x"))
        .unwrap_err()
        .0;
    assert!(error.contains("It is answered"), "{error}");

    let always = ApproachSetting::Always;
    let work = state.store.add_task(project, "Task", "x", always).unwrap();
    let approach = WorkerCall::SubmitApproach {
        text: "First the tests".into(),
        parts: Vec::new(),
    };
    let version = |version| AskedId::Approach {
        assignment: work,
        version,
    };
    let approve = Advice {
        decision: Some(Decision::Approve),
        reason: "Small".into(),
        ..Advice::default()
    };
    hand_in(&mut state, work, &approach);
    state
        .recommend(project, "Codex", version(1), approve.clone())
        .unwrap();
    let shown = |state: &State| {
        state
            .store
            .assignment(work)
            .unwrap()
            .shown
            .approach
            .unwrap()
    };
    assert_eq!(shown(&state).from_connected[0].advice, approve);
    state
        .store
        .comment_approach(work, 1, "Other", &[], By::User)
        .unwrap();
    hand_in(&mut state, work, &approach);
    assert_eq!(
        (shown(&state).version, shown(&state).from_connected.len()),
        (2, 0)
    );
    let error = state
        .recommend(project, "Codex", version(1), approve)
        .unwrap_err()
        .0;
    assert!(error.contains("another version"), "{error}");
}
