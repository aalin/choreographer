use super::*;
use choreographer_core::graph::{Author, TaskId};
use serde_json::{Value, json};

fn project() -> Value {
    let usage = json!({ "micro_usd": 0, "is_minimum": false });
    json!({
        "id": 3, "path": "/code/shop", "state": "active", "clients": 0, "runs": 1,
        "max_workers": 4, "planning": true, "usage": { "total": usage, "planner": usage },
        "problem": "The disk is full", "mistakes": [], "untrusted": [],
    })
}

fn work(id: i64, state: &str, done: usize, group: &[i64]) -> Value {
    let member = |task| json!({ "task": task });
    json!({
        "id": id, "title": format!("Work {id}"), "state": state, "outcome": null, "summary": null,
        "problem": null, "question": null, "usage": { "micro_usd": 0, "is_minimum": false },
        "runs": [], "group": group.iter().map(member).collect::<Vec<_>>(),
        "progress": { "steps": ["Read", "Write the tests"], "done": done, "notes": [] },
    })
}

/// Milestone 1 has task 1, which is finished, and task 3, which waits for 2. Task 2 runs without a
/// milestone. The tasks 4 and 5 are a group, which waits for an answer. Work 9 has no task.
fn kept() -> Kept {
    let task = |id: i64, milestone: Option<i64>, needs: &[i64]| {
        json!({
            "id": id, "milestone": milestone, "title": format!("Task {id}"), "description": "",
            "specification": null, "depends_on": needs,
        })
    };
    let state = |id: i64, progress: &str, readiness: &str, work: Option<i64>| json!({ "task": id, "progress": progress, "readiness": readiness, "assignment": work });
    let plan = json!({
        "revision": 1, "proposals": [],
        "graph": {
            "milestones": [{ "id": 1, "title": "Shop", "goal": "" }],
            "tasks": [
                task(1, Some(1), &[]), task(2, None, &[]), task(3, Some(1), &[2]),
                task(4, None, &[]), task(5, None, &[]),
            ],
        },
        "states": [
            state(1, "satisfied", "ready", Some(11)), state(2, "assigned", "ready", Some(12)),
            state(3, "open", "blocked", None), state(4, "assigned", "ready", Some(14)),
            state(5, "assigned", "ready", Some(14)),
        ],
    });
    let assignments = json!([
        work(11, "done", 2, &[]),
        work(12, "running", 1, &[]),
        work(14, "needs_input", 1, &[4, 5]),
        work(9, "running", 2, &[]),
    ]);
    Kept {
        project: serde_json::from_value(project()).unwrap(),
        plan: serde_json::from_value(plan).unwrap(),
        assignments: serde_json::from_value(assignments).unwrap(),
        questions: Vec::new(),
        ideas: Vec::new(),
    }
}

fn change(kept: &mut Kept, work: Value) -> bool {
    let assignment = serde_json::from_value(work).unwrap();
    kept.apply(Event::AssignmentChanged { assignment })
}

#[test]
fn the_page_shows_needs_agents_and_tasks_in_their_order() {
    let kept = kept();
    let needs = kept.needs().into_iter();
    let needs = needs.map(|need| {
        let is_decision = need.about.is_some();
        let text = format!("{} {}: {}", need.symbol, need.words, need.title);
        (text, is_decision)
    });
    let expected = [
        ("! Problem: The disk is full".into(), false),
        ("? Answer: 4 and 5: Work 14".into(), true),
    ];
    assert_eq!(needs.collect::<Vec<_>>(), expected);

    let agents = kept.agents().into_iter();
    let agents = agents.map(|agent| format!("{} {}: {}", agent.symbol, agent.name, agent.does));
    let expected = [
        "\u{25cf} Task 2 worker: 2/2 Write the tests",
        "\u{25cf} Work 9 worker: working",
        "\u{25cf} Planner: working",
    ];
    assert_eq!(agents.collect::<Vec<_>>(), expected);

    let mut shown = Vec::new();
    for section in kept.sections() {
        shown.push(format!("# {}", section.title));
        for (mark, items) in [("", section.open), ("finished: ", section.finished)] {
            shown.extend(items.into_iter().map(|item| {
                let number = item
                    .task
                    .map_or(String::new(), |task| format!("{} ", task.0));
                let (title, words) = (item.title, item.words);
                format!("{mark}{number}{title}, {} {words}", item.symbol)
            }));
        }
    }
    let expected = [
        "# Shop",
        "3 Task 3, \u{25cb} after 2",
        "finished: 1 Task 1, \u{2713} done",
        "# Without a milestone",
        "2 Task 2, \u{25cf} working",
        "4 Task 4, ? needs your answer",
        "5 Task 5, ? needs your answer",
        "# Other work",
        "Work 9, \u{25cf} working",
    ];
    assert_eq!(shown, expected);
}

#[test]
fn a_page_gets_only_the_parts_that_changed() {
    let mut kept = kept();
    let before = kept.shown();
    assert_eq!(before.new_since(None).count(), 6);
    assert_eq!(before.new_since(Some(&before)).count(), 0);
    let entry =
        json!({ "id": { "run": 1, "number": 0 }, "what": { "type": "message", "text": "Hello" } });
    for event in [
        json!({ "event": "planner_activity", "line": "> Bash: ls" }),
        json!({ "event": "activity", "assignment": 12, "entry": entry }),
    ] {
        let event = serde_json::from_value(event).unwrap();
        assert!(!kept.apply(event));
    }
    // A note of a worker is not shown.
    let mut noted = work(12, "running", 1, &[]);
    noted["progress"]["notes"] = json!([{ "at": 1, "text": "All is well" }]);
    assert!(change(&mut kept, noted));
    assert_eq!(kept.shown(), before);

    // Its next step.
    assert!(change(&mut kept, work(12, "running", 0, &[])));
    let now = kept.shown();
    let new: Vec<_> = now.new_since(Some(&before)).collect();
    assert!(matches!(new[..], [ToPage::Project { .. }]));

    assert!(change(&mut kept, work(12, "in_review", 2, &[])));
    let later = kept.shown();
    // A slow page has missed what was between.
    assert_eq!(later.new_since(Some(&before)).count(), 3);

    kept.project.state = ProjectState::Stopped;
    let ToPage::Project { overview, .. } = &kept.shown().first else {
        panic!("no project");
    };
    assert_eq!(*overview, None);
    assert_eq!(kept.shown().tasks, None);
    assert_eq!(kept.shown().questions, None);
}

#[test]
fn replaced_work_is_no_other_work() {
    let mut kept = kept();
    change(&mut kept, work(12, "cancelled", 1, &[]));
    change(&mut kept, work(15, "running", 0, &[]));
    let mut plan = kept.plan.clone();
    plan.states[1].assignment = Some(AssignmentId(15));
    assert!(kept.apply(Event::PlanChanged { plan }));
    let other: Vec<_> = kept.known().other_work().map(|work| work.id.0).collect();
    assert_eq!(other, [9]);
}

/// Work with one question, for which the planner recommends the second option.
fn asking() -> Value {
    let mut asking = work(14, "needs_input", 1, &[4, 5]);
    asking["question"] = json!({
        "id": 7, "waits_for": "user", "recommendation": "It is *safe*",
        "recommended": [{ "question": 1, "option": 2 }],
        "parts": [{ "question": "Which?", "options": [
            { "title": "Fast", "explanation": "Now", "recommendation": "It is there" },
            { "title": "Slow" },
        ] }],
    });
    asking
}

fn questions(kept: &Kept) -> Vec<OpenQuestion> {
    match kept.shown().questions {
        Some(ToPage::Questions { questions }) => questions,
        other => panic!("{other:?}"),
    }
}

#[test]
fn open_questions_are_sent_with_what_is_recommended_until_they_are_over() {
    let mut kept = kept();
    change(&mut kept, asking());
    let mut approach = work(12, "needs_input", 1, &[]);
    approach["approach"] = json!({
        "text": "I do this", "version": 1, "state": "waiting", "answers": "", "comment": "",
        "at": 0, "parts": [{ "question": "Really?" }],
    });
    change(&mut kept, approach);
    change(&mut kept, work(9, "in_review", 2, &[]));
    let of_planner = json!([{ "id": 7, "parts": [{ "question": "Go on?" }] }]);
    let of_planner = serde_json::from_value(of_planner).unwrap();
    kept.apply(Event::QuestionsChanged {
        questions: of_planner,
    });

    let shown = questions(&kept);
    let from = shown.iter().map(|one| (one.work, one.id.0, &*one.from));
    let worker = Some(AssignmentId(14));
    let expected = [(None, 7, "Planner"), (worker, 7, "Tasks 4 and 5: Work 14")];
    assert_eq!(from.collect::<Vec<_>>(), expected);
    let part = &shown[1].parts[0];
    assert_eq!(part.note, None);
    let recommended = part.options.iter().map(|option| {
        let all = option.recommendations.iter();
        let all = all.map(|one| (&*one.who, one.reason.clone()));
        all.collect::<Vec<_>>()
    });
    let expected = [
        ("The worker recommends", markdown::parse("It is there")),
        ("The planner recommends", markdown::parse("It is *safe*")),
    ];
    assert_eq!(
        recommended.collect::<Vec<_>>(),
        expected.map(|one| vec![one])
    );
    let needs = kept.needs().into_iter();
    let to_open = needs.filter_map(|need| match need.about {
        Some(About::Question { work, id }) => Some((work, id.0)),
        _ => None,
    });
    assert_eq!(to_open.collect::<Vec<_>>(), [(None, 7), (worker, 7)]);

    let none = Vec::new();
    kept.apply(Event::QuestionsChanged { questions: none });
    change(&mut kept, work(14, "queued", 1, &[4, 5]));
    assert_eq!(questions(&kept), []);
}

/// Adds a task, changes the text of one and removes another. The plan is that of [`kept`].
fn propose(kept: &mut Kept, revision: i64) {
    let mut next = kept.plan.graph.clone();
    next.tasks.remove(4);
    next.tasks[1].specification = Some("# Goal\n\nNew".into());
    let mut added = next.tasks[0].clone();
    added.id = TaskId(6);
    added.title = "Pay".into();
    added.description = "With *cards*".into();
    next.tasks.push(added);
    kept.plan.graph.tasks[1].specification = Some("Old".into());
    kept.plan.revision = revision;
    kept.plan.proposals = vec![Proposal {
        id: ProposalId(8),
        author: Author::Planner,
        reason: "It is **needed**".into(),
        edits: Vec::new(),
        revision,
        result: Ok(next),
    }];
}

fn proposal(shown: &Shown) -> OpenProposal {
    match &shown.proposals {
        Some(ToPage::Proposals { proposals }) => proposals[0].clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_proposal_is_sent_with_everything_that_it_changes() {
    let mut kept = kept();
    propose(&mut kept, 2);
    let before = kept.shown();
    let shown = proposal(&before);
    assert_eq!(
        (&*shown.who, shown.revision, shown.problem),
        ("The planner proposes", 2, None)
    );
    assert_eq!(shown.reason, markdown::parse("It is **needed**"));
    let line = |text: &str| ChangeDetail::Line { text: text.into() };
    let text = |name: Option<&str>, text: &str, old: &str| ChangeDetail::Text {
        name: name.map(Into::into),
        text: markdown::parse(text),
        old: markdown::parse(old),
    };
    let changes = shown.changes.into_iter();
    let changes = changes.map(|one| (format!("{} {}", one.sign, one.title), one.details));
    let expected = [
        (
            "+ 6 Pay".into(),
            vec![line("In Shop"), text(None, "With *cards*", "")],
        ),
        (
            "~ 2 Task 2".into(),
            vec![text(Some("Specification"), "# Goal\n\nNew", "Old")],
        ),
        ("- 5 Task 5".into(), Vec::new()),
    ];
    assert_eq!(changes.collect::<Vec<_>>(), expected);
    assert!(before.has_proposal(ProposalId(8)) && !before.has_proposal(ProposalId(7)));

    // Only the proposals are sent again.
    propose(&mut kept, 3);
    let now = kept.shown();
    let new: Vec<_> = now.new_since(Some(&before)).collect();
    assert!(matches!(new[..], [ToPage::Proposals { .. }]));
    assert_eq!(proposal(&now).revision, 3);

    kept.plan.proposals[0].result = Err("task 5 is gone".into());
    let outdated = proposal(&kept.shown());
    assert_eq!(outdated.problem.as_deref(), Some("task 5 is gone"));
    assert_eq!(outdated.changes, []);
}

#[test]
fn an_approach_is_sent_with_its_questions_while_it_waits() {
    let mut kept = kept();
    let showing = |state: &str| {
        let mut work = work(12, "needs_input", 1, &[]);
        work["approach"] = json!({
            "text": "I *do* this", "version": 2, "state": state, "answers": "", "comment": "",
            "at": 0, "parts": [{ "question": "Which?", "options": [
                { "title": "Fast", "recommendation": "It is there" }, { "title": "Slow" },
            ] }],
        });
        work
    };
    change(&mut kept, showing("waiting"));
    let approaches = |kept: &Kept| match kept.shown().approaches {
        Some(ToPage::Approaches { approaches }) => approaches,
        other => panic!("{other:?}"),
    };
    let shown = approaches(&kept).remove(0);
    let work = AssignmentId(12);
    assert_eq!((shown.work, shown.version), (work, 2));
    assert_eq!(shown.from, "Task 2: Work 12");
    assert_eq!(shown.text, markdown::parse("I *do* this"));
    let recommended = &shown.parts[0].options[0].recommendations[0];
    assert_eq!(recommended.who, "The worker recommends");
    let about: Vec<_> = kept.needs().into_iter().map(|need| need.about).collect();
    let version = 2;
    assert!(about.contains(&Some(About::Approach { id: work, version })));

    change(&mut kept, showing("commented"));
    assert_eq!(approaches(&kept), []);
}

#[test]
fn a_review_has_its_own_kind_and_texts_and_failed_work_does_not() {
    let mut kept = kept();
    let mut finished = work(14, "in_review", 2, &[4, 5]);
    finished["summary"] = json!("It *works*");
    finished["problem"] = json!("It does not fit.");
    finished["fit"] = json!("unknown");
    finished["group"][0]["result"] = json!("done");
    finished["group"][1]["result"] = json!("not_done");
    finished["group"][1]["reason"] = json!("Too much");
    let message = |text: &str, read: Option<i64>| json!({ "by": "planner", "text": text, "sent_at": 1, "delivered_at": read });
    finished["messages"] = json!([message("Use A", Some(2)), message("Use B", None)]);
    change(&mut kept, finished);
    change(&mut kept, work(12, "failed", 1, &[]));

    let about: Vec<_> = kept.needs().into_iter().filter_map(|n| n.about).collect();
    let (review, failed) = (AssignmentId(14), AssignmentId(12));
    let expected = [About::Review { id: review }, About::Work { id: failed }];
    assert_eq!(about, expected);
    let Some(ToPage::Reviews { reviews }) = kept.shown().reviews else {
        panic!("no reviews");
    };
    let [shown] = &reviews[..] else {
        panic!("{reviews:?}");
    };
    assert_eq!((shown.work, shown.tasks), (review, 2));
    assert_eq!(shown.from, "Tasks 4 and 5: Work 14");
    assert_eq!(shown.summary, markdown::parse("It *works*"));
    let why = &shown.why.as_ref().unwrap().text;
    assert!(why.starts_with("It does not fit. Other work was merged since."));
    let results = shown.results.iter();
    let results = results.map(|one| format!("{}, {}: {}", one.task, one.words, one.reason));
    let expected = ["4 Task 4, done: ", "5 Task 5, not done: Too much"];
    assert_eq!(results.collect::<Vec<_>>(), expected);
    let told: Vec<_> = shown.told.iter().map(|one| &one.text).collect();
    assert_eq!(told, [&markdown::parse("Use A")]);
}
