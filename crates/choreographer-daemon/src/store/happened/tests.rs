use super::*;
use crate::store::By;
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::{Outcome, RunEnd};
use choreographer_core::protocol::WorkerCall;
use choreographer_core::question::{Answer, Part, QuestionId};
use choreographer_core::usage::RunKind;
use std::path::Path;

fn setup() -> (tempfile::TempDir, Store, ProjectId) {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let project = store.project_at(Path::new("/project")).unwrap().id;
    (temp, store, project)
}

fn parts() -> Vec<Part> {
    vec![Part::new("Which side?", &["left", "right"])]
}

fn all(task: Option<TaskId>) -> EventFilter {
    EventFilter {
        kinds: EventKind::ALL.to_vec(),
        task,
    }
}

fn run(store: &mut Store, id: AssignmentId, end: &RunEnd, call: Option<&WorkerCall>) {
    let run = store.start_run(id, RunKind::Work).unwrap();
    store.end_run(run, end, call, None).unwrap();
}

/// The events after this one as short texts, and the last one.
fn after(store: &Store, project: ProjectId, last: i64) -> (Vec<String>, i64) {
    let page = store.events_after(project, last, &all(None)).unwrap();
    let texts = page.events.iter().map(|event| {
        let about = match (event.asked, event.assignment) {
            (Some(asked), _) => asked.to_string(),
            (None, id) => format!("work {}", id.unwrap().0),
        };
        format!("{} {about}", event.kind.as_str())
    });
    (texts.collect(), page.last)
}

#[test]
fn what_happens_is_recorded_once_and_stays_after_the_store_is_opened_again() {
    let (temp, mut store, project) = setup();
    let never = ApproachSetting::Never;
    // The planner gets the question first, because the user has talked to it.
    store
        .say(
            project,
            choreographer_core::protocol::Speaker::User,
            "Hello",
        )
        .unwrap();
    let id = store.add_task(project, "Task", "x", never).unwrap();
    let asks = WorkerCall::AskQuestion { parts: parts() };
    run(&mut store, id, &RunEnd::Asked, Some(&asks));
    let (texts, last) = after(&store, project, 0);
    assert_eq!(texts, ["question worker-1"]);

    // This happens between two calls, and before the daemon starts again.
    store.pass_on(id, "left", &[]).unwrap();
    store
        .answer(id, QuestionId(1), &[Answer::option(1)], By::User)
        .unwrap();
    drop(store);
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let (texts, last) = after(&store, project, last);
    assert_eq!(texts, ["passed_on worker-1", "settled worker-1"]);

    let done = WorkerCall::SubmitWork {
        outcome: Outcome::Changed,
        summary: "Done".into(),
        commit_text: None,
        tasks: Vec::new(),
    };
    let ready = RunEnd::ForReview { by_agent: false };
    run(&mut store, id, &ready, Some(&done));
    store.set_work(id, "base", "work", &[], None).unwrap();
    store.review(id, "work", None).unwrap();
    let merge = store.start_run(id, RunKind::Merge).unwrap();
    store.end_run(merge, &RunEnd::Merged, None, None).unwrap();
    let (texts, last) = after(&store, project, last);
    assert_eq!(texts, ["finished work 1", "merged work 1"]);

    let failing = store.add_task(project, "Fails", "x", never).unwrap();
    run(&mut store, failing, &RunEnd::Failed("x".into()), None);
    let always = ApproachSetting::Always;
    let shows = store.add_task(project, "Shows", "x", always).unwrap();
    let approach = WorkerCall::SubmitApproach {
        text: "Plan".into(),
        parts: Vec::new(),
    };
    for _ in 0..2 {
        run(
            &mut store,
            shows,
            &RunEnd::ApproachSubmitted,
            Some(&approach),
        );
        let version = store.assignment(shows).unwrap().shown.approach.unwrap();
        if version.version == 1 {
            store
                .comment_approach(shows, 1, "Simpler", &[], By::User)
                .unwrap();
        }
    }
    store.cancel(shows).unwrap();
    let (texts, last) = after(&store, project, last);
    let expected = [
        "failed work 2",
        "approach approach-3-1",
        "settled approach-3-1",
        "approach approach-3-2",
        "settled approach-3-2",
    ];
    assert_eq!(texts, expected);

    let asked = QuestionId(store.ask_user(project, &parts()).unwrap().id);
    store.withdraw(project, asked).unwrap();
    let idea = store.start_idea(project, "Trains", &[]).unwrap();
    let in_idea = store.ask_in_idea(project, idea, &parts()).unwrap().id;
    store.close_idea(project, idea).unwrap();
    store.reopen_idea(project, idea).unwrap();
    let (texts, _) = after(&store, project, last);
    let expected = [
        format!("question planner-{}", asked.0),
        format!("settled planner-{}", asked.0),
        format!("question idea-{in_idea}"),
        format!("settled idea-{in_idea}"),
        format!("question idea-{in_idea}"),
    ];
    assert_eq!(texts, expected);

    let about = |task| {
        let page = store.events_after(project, 0, &all(Some(TaskId(task))));
        page.unwrap().events.len()
    };
    assert_eq!((about(1), about(2), about(9)), (5, 1, 0));
}

#[test]
fn a_long_list_is_cut_and_goes_on_without_a_gap() {
    let (_temp, mut store, project) = setup();
    let mut ids = Vec::new();
    for _ in 0..=PORTION {
        let id = store.add_task(project, "Task", "x", ApproachSetting::Never);
        run(&mut store, id.unwrap(), &RunEnd::Failed("x".into()), None);
        ids.push(store.last_event(project).unwrap());
    }
    let page = store.events_after(project, 0, &all(None)).unwrap();
    assert_eq!((page.events.len(), page.has_more), (PORTION, true));
    let rest = store.events_after(project, page.last, &all(None)).unwrap();
    assert_eq!((rest.events.len(), rest.has_more), (1, false));
    let read = page.events.iter().chain(&rest.events).map(|event| event.id);
    assert_eq!(read.collect::<Vec<_>>(), ids);

    let newest = store.before_newest(project, &all(None)).unwrap();
    let page = store.events_after(project, newest, &all(None)).unwrap();
    assert_eq!(
        (page.events.len(), page.last),
        (NEWEST, *ids.last().unwrap())
    );
}
