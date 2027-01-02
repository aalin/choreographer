use super::*;
use crate::messages::{Advice, LimitLevel, WithArchitect, Words};
use choreographer_core::board::Column;
use choreographer_core::graph::{Author, Graph, HandedOver, HandedOverState, Readiness};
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
        ideas: Ideas::new(Vec::new()),
        limits: Limits::default(),
        decisions: Decisions::new(0),
    }
}

fn change(kept: &mut Kept, work: Value) -> bool {
    let assignment = serde_json::from_value(work).unwrap();
    kept.apply(Event::AssignmentChanged { assignment })
}

fn text_of(words: Vec<Words>) -> String {
    let texts = words.into_iter().map(|part| match part {
        Words::Text { text } => text,
        Words::Tasks { tasks } => format!("{:?}", numbers(&tasks)),
    });
    texts.collect()
}

fn numbers(tasks: &[TaskId]) -> Vec<i64> {
    tasks.iter().map(|task| task.0).collect()
}

#[test]
fn the_page_shows_needs_agents_and_tasks_in_their_order() {
    let kept = kept();
    let needs = kept.needs().into_iter();
    let needs = needs.map(|need| {
        let is_decision = need.about.is_some();
        let tasks = numbers(&need.tasks);
        let text = format!("{:?} {}: {tasks:?} {}", need.icon, need.words, need.title);
        (text, is_decision)
    });
    let expected = [
        ("Warning Problem: [] The disk is full".into(), false),
        ("Answer Answer: [4, 5] Work 14".into(), true),
    ];
    assert_eq!(needs.collect::<Vec<_>>(), expected);

    let agents = kept.agents().into_iter();
    let agents = agents.map(|agent| {
        let tasks = numbers(&agent.tasks);
        format!("{:?} {tasks:?} {}: {}", agent.icon, agent.name, agent.does)
    });
    let expected = [
        "Working [2] worker: 2/2 Write the tests",
        "Working [] Work 9 worker: working",
        "Working [] Planner: working",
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
                let (title, words) = (item.title, text_of(item.words));
                format!("{mark}{number}{title}, {:?} {words}", item.icon)
            }));
        }
    }
    let expected = [
        "# Shop",
        "3 Task 3, ComesAfter after [2]",
        "finished: 1 Task 1, Done done",
        "# Without a milestone",
        "2 Task 2, Working working",
        "4 Task 4, Answer needs your answer",
        "5 Task 5, Answer needs your answer",
        "# Other work",
        "Work 9, Working working",
    ];
    assert_eq!(shown, expected);
}

#[test]
fn a_task_on_hold_and_those_that_come_after_others_have_their_icons_and_tasks() {
    let mut kept = kept();
    let mut wait = |index: usize, needs: &[i64], readiness: Readiness| {
        kept.plan.graph.tasks[index].depends_on = needs.iter().copied().map(TaskId).collect();
        let state = &mut kept.plan.states[index];
        (state.progress, state.readiness) = (Progress::Open, readiness);
        state.assignment = None;
    };
    // 3 needs 1 and 2, 4 is on hold, and 5 needs it.
    wait(0, &[], Readiness::NeedsSpecification);
    wait(2, &[1, 2], Readiness::Blocked);
    wait(3, &[], Readiness::OnHold);
    wait(4, &[4], Readiness::Blocked);
    kept.plan.graph.tasks[3].on_hold = Some("until 1 is seen".into());
    let shown = kept.sections().into_iter().flat_map(|section| section.open);
    let shown = shown.filter_map(|item| Some((item.task?.0, item.icon, text_of(item.words))));
    let expected = [
        (1, Icon::NeedsInstructions, "the planner prepares it"),
        (3, Icon::ComesAfter, "after [1, 2]"),
        (2, Icon::Working, "working"),
        (4, Icon::OnHold, "on hold: until 1 is seen"),
        (5, Icon::ComesAfter, "waits for [4], which is on hold"),
    ];
    let expected = expected.map(|(task, icon, words)| (task, icon, words.to_owned()));
    assert_eq!(shown.collect::<Vec<_>>(), expected);
}

#[test]
fn the_board_has_all_tasks_and_other_work_in_its_columns() {
    let mut kept = kept();
    let mut coming = kept.plan.graph.tasks[2].clone();
    (coming.id, coming.on_hold) = (TaskId(6), Some("until Monday".into()));
    coming.depends_on.clear();
    kept.plan.graph.tasks.push(coming);
    kept.plan.states.push(TaskState {
        task: TaskId(6),
        progress: Progress::Open,
        readiness: Readiness::OnHold,
        held_back_by: None,
        assignment: None,
    });
    let Some(ToPage::Board { columns, first }) = kept.shown().board else {
        panic!("no board");
    };
    let columns = columns.into_iter().map(|column| {
        let cards = column.cards.into_iter().map(|card| {
            let mut text = card.place.map_or(String::new(), |place| place + " ");
            text += &match card.task {
                Some(task) => task.0.to_string(),
                None => format!("work {}", card.work.unwrap().0),
            };
            if !card.with.is_empty() {
                text += &format!(" with {:?}", numbers(&card.with));
            }
            text
        });
        let cards: Vec<_> = cards.collect();
        format!("{}: {}", column.name, cards.join(", "))
    });
    let expected = [
        "On hold: 6",
        "Next: 1st 3",
        "Working: work 9, 2",
        "Needs you: 4 with [5], 5 with [4]",
        "Done: 1",
    ];
    assert_eq!(columns.collect::<Vec<_>>(), expected);
    assert_eq!(first, Column::NeedsYou);
}

#[test]
fn a_page_gets_only_the_parts_that_changed() {
    let mut kept = kept();
    let before = kept.shown();
    assert_eq!(before.new_since(None).count(), 13);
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
    assert_eq!(later.new_since(Some(&before)).count(), 4);

    kept.project.state = ProjectState::Stopped;
    let ToPage::Project { overview, .. } = &kept.shown().first else {
        panic!("no project");
    };
    assert_eq!(*overview, None);
    assert_eq!(kept.shown().tasks, None);
    assert_eq!(kept.shown().questions, None);
}

#[test]
fn new_limits_are_one_message_and_nothing_else_is_sent_again() {
    let mut kept = kept();
    let before = kept.shown();
    let event = json!({ "event": "limits_changed", "limits": {
        "five_hour": { "used_percent": 70, "resets_at": 2_000, "status": "allowed", "reported_at": 5 },
        "seven_day": { "used_percent": null, "resets_at": 3_000, "status": "rejected", "reported_at": 5 },
        "other": { "used_percent": 1, "resets_at": 2_000, "status": "allowed", "reported_at": 5 },
    }});
    assert!(kept.apply(serde_json::from_value(event).unwrap()));
    let now = kept.shown();
    let new: Vec<_> = now.new_since(Some(&before)).collect();
    let [ToPage::Limits { windows }] = new[..] else {
        panic!("{new:?}");
    };
    let window = |name: &str, left, words: &str, level, resets_at| LimitWindow {
        name: name.into(),
        left,
        is_reached: left.is_none(),
        words: words.into(),
        level,
        resets_at: Some(resets_at),
        reported_at: 5,
    };
    let expected = [
        window("5h", Some(30), "30% left", LimitLevel::Warning, 2_000_000),
        window("7d", None, "limit reached", LimitLevel::Bad, 3_000_000),
    ];
    assert_eq!(windows[..], expected);

    kept.project.state = ProjectState::Stopped;
    assert_eq!(kept.shown().limits, None);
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
    let from = shown.iter();
    let from = from.map(|one| (one.work, one.id.0, numbers(&one.tasks), &*one.from));
    let worker = Some(AssignmentId(14));
    let expected = [
        (None, 7, vec![], "Planner"),
        (worker, 7, vec![4, 5], "Work 14"),
    ];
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
        causes: Vec::new(),
        created_at: None,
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
    let changes = changes.map(|one| {
        (
            (one.kind, one.task.map(|task| task.0), one.title),
            one.details,
        )
    });
    let expected = [
        (
            (ChangeKind::Added, Some(6), "Pay".into()),
            vec![line("In Shop"), text(None, "With *cards*", "")],
        ),
        (
            (ChangeKind::Changed, Some(2), "Task 2".into()),
            vec![text(Some("Specification"), "# Goal\n\nNew", "Old")],
        ),
        ((ChangeKind::Removed, Some(5), "Task 5".into()), Vec::new()),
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
fn what_the_architect_does_is_sent_and_does_not_need_the_user_meanwhile() {
    let mut kept = kept();
    propose(&mut kept, 2);
    let mut set = |state: HandedOverState| {
        let one = HandedOver {
            proposal: ProposalId(8),
            state: state.clone(),
        };
        kept.plan.handed_over = vec![one];
        let mut work = asking();
        work["question"]["handed_over"] = serde_json::to_value(state).unwrap();
        change(&mut kept, work);
        let shown = kept.shown();
        let about = |needs: Option<&[Need]>| -> Vec<_> {
            let needs = needs.unwrap().iter();
            needs.map(|need| (need.about.clone(), need.since)).collect()
        };
        let states = (
            proposal(&shown).architect,
            questions(&kept).remove(0).architect,
        );
        let needs = about(shown.needs());
        let needs = needs.iter().filter(|(about, _)| about.is_some()).count();
        (states, needs, about(shown.with_architect()))
    };

    let (states, needs, with_architect) = set(HandedOverState::Deciding { since: 5 });
    // Both are in the same conversation.
    let deciding = Some(WithArchitect::Deciding {
        since: 5,
        stops_more: true,
    });
    assert_eq!(states, (deciding.clone(), deciding));
    assert_eq!(needs, 0);
    let (work, id) = (Some(AssignmentId(14)), QuestionId(7));
    let expected = [
        (Some(About::Proposal { id: ProposalId(8) }), Some(5)),
        (Some(About::Question { work, id }), Some(5)),
    ];
    assert_eq!(with_architect, expected);

    let advice = "Take the **second**".to_owned();
    let left = Some(WithArchitect::LeftToUser {
        advice: markdown::parse(&advice),
    });
    let now = set(HandedOverState::LeftToUser { advice });
    assert_eq!(now, ((left.clone(), left), 2, Vec::new()));
    let why = "It did not decide.".to_owned();
    let failed = Some(WithArchitect::Failed { why: why.clone() });
    let now = set(HandedOverState::Failed { why });
    assert_eq!(now, ((failed.clone(), failed), 2, Vec::new()));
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
    assert_eq!((&*shown.from, numbers(&shown.tasks)), ("Work 12", vec![2]));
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
fn what_a_connected_agent_recommends_is_at_its_option_and_at_the_approach() {
    let mut kept = kept();
    let mut asking = asking();
    asking["question"]["from_connected"] = json!([
        { "agent": "Codex", "at": 1, "reason": "It is *simple*",
            "answers": [{ "question": 1, "options": [2] }] },
        { "agent": "", "at": 2, "reason": "Later", "answers": [{ "question": 1, "own": "Both" }] },
    ]);
    change(&mut kept, asking);
    let mut approach = work(12, "needs_input", 1, &[]);
    approach["approach"] = json!({
        "text": "I do this", "version": 1, "state": "waiting", "answers": "", "comment": "",
        "at": 0, "parts": [], "from_connected": [{ "agent": "Codex", "at": 1, "reason": "Too much",
            "decision": "request_changes", "changes": "Do less" }],
    });
    change(&mut kept, approach);

    let advice = |who: &str, what: &str, reason: &str| Advice {
        who: who.into(),
        what: markdown::parse(what),
        reason: markdown::parse(reason),
    };
    let part = &questions(&kept)[0].parts[0];
    let codex = "Codex, a connected agent, recommends";
    assert_eq!(part.options[0].advice, []);
    let expected = [advice(codex, "", "It is *simple*")];
    assert_eq!(part.options[1].advice, expected);
    let expected = [advice("A connected agent recommends", "Both", "Later")];
    assert_eq!(part.advice, expected);
    let Some(ToPage::Approaches { approaches }) = kept.shown().approaches else {
        panic!("no approaches");
    };
    let who = format!("{codex} to request changes");
    assert_eq!(approaches[0].advice, [advice(&who, "Do less", "Too much")]);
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
    let mut broken = work(12, "failed", 1, &[]);
    broken["summary"] = json!("It *broke*");
    change(&mut kept, broken);

    let about: Vec<_> = kept.needs().into_iter().filter_map(|n| n.about).collect();
    let (review, failed) = (AssignmentId(14), AssignmentId(12));
    let expected = [About::Review { id: review }, About::Work { id: failed }];
    assert_eq!(about, expected);
    let Some(ToPage::Failures { failures }) = kept.shown().failures else {
        panic!("no failures");
    };
    let [failure] = &failures[..] else {
        panic!("{failures:?}");
    };
    assert_eq!((failure.work, failure.from.as_str()), (failed, "Work 12"));
    assert_eq!(failure.reason, markdown::parse("It *broke*"));
    let Some(ToPage::Reviews { reviews }) = kept.shown().reviews else {
        panic!("no reviews");
    };
    let [shown] = &reviews[..] else {
        panic!("{reviews:?}");
    };
    assert_eq!((shown.work, numbers(&shown.tasks)), (review, vec![4, 5]));
    assert_eq!(shown.from, "Work 14");
    assert_eq!(shown.summary, markdown::parse("It *works*"));
    let why = &shown.why.as_ref().unwrap().text;
    assert!(why.starts_with("It does not fit. Other work was merged since."));
    let results = shown.results.iter();
    let results = results.map(|one| {
        let (task, title) = (one.task.0, &one.title);
        format!(
            "{task} {title}, {:?} {}: {}",
            one.icon, one.words, one.reason
        )
    });
    let expected = [
        "4 Task 4, Done done: ",
        "5 Task 5, Warning not done: Too much",
    ];
    assert_eq!(results.collect::<Vec<_>>(), expected);
    let told: Vec<_> = shown.told.iter().map(|one| &one.text).collect();
    assert_eq!(told, [&markdown::parse("Use A")]);
}

#[test]
fn running_work_has_its_steps_at_the_first_of_its_tasks() {
    let mut kept = kept();
    change(&mut kept, work(14, "running", 0, &[4, 5]));
    // The second task of the group comes first on the map.
    kept.plan.graph.tasks[4].milestone = Some(kept.plan.graph.milestones[0].id);
    let agents = |kept: &Kept| {
        let agents = kept.agents().into_iter();
        let agents = agents.map(|one| {
            let steps = one.steps.map(|steps| (steps.number, steps.count));
            (one.work.map(|id| id.0), one.task.map(|id| id.0), steps)
        });
        agents.collect::<Vec<_>>()
    };
    let expected = [
        (Some(12), Some(2), Some((2, 2))),
        (Some(14), Some(5), Some((1, 2))),
        (Some(9), None, None),
        (None, None, None),
    ];
    assert_eq!(agents(&kept), expected);

    let mut pausing = work(12, "running", 1, &[]);
    pausing["pause"] = json!({ "by": "user", "reason": null });
    pausing["runs"] = json!([]);
    change(&mut kept, pausing);
    assert!(agents(&kept).contains(&(Some(12), Some(2), None)));
}

/// The sections with what they sketch: its proposal, its number and the task before it.
fn sketched(kept: &Kept) -> Vec<String> {
    let sections = kept.sections().into_iter();
    let sections = sections.map(|section| {
        let sketches = section.sketches.iter().map(|one| {
            let after = one.after.map_or(0, |task| task.0);
            format!("{}: {} after {after}", one.proposal.0, one.task.0)
        });
        let sketches: Vec<_> = sketches.collect();
        format!("{}: [{}]", section.key, sketches.join(", "))
    });
    sections.collect()
}

#[test]
fn what_proposals_would_add_is_sketched_at_its_place() {
    let mut kept = kept();
    let graph = kept.plan.graph.clone();
    let milestone = graph.milestones[0].clone();
    let new = |id: i64, milestone: Option<&Milestone>| {
        let mut task = graph.tasks[0].clone();
        task.id = TaskId(id);
        task.milestone = milestone.map(|one| one.id);
        task
    };
    let mut added = milestone.clone();
    added.id.0 = 2;

    // Behind the finished task, at the end of the milestone, in a new one, and without one.
    let mut first = graph.clone();
    first.milestones.push(added.clone());
    first.tasks.insert(1, new(6, Some(&milestone)));
    first.tasks.push(new(7, Some(&milestone)));
    first.tasks.push(new(8, Some(&milestone)));
    first.tasks.push(new(9, Some(&added)));
    first.tasks.push(new(10, None));
    // The same numbers, and the same milestone at the top.
    let mut second = graph.clone();
    second.milestones.insert(0, added.clone());
    second.tasks.push(new(6, Some(&milestone)));
    second.tasks.push(new(7, Some(&added)));
    let proposal = |id: i64, result| Proposal {
        id: ProposalId(id),
        author: Author::Planner,
        reason: String::new(),
        causes: Vec::new(),
        created_at: None,
        edits: Vec::new(),
        revision: 1,
        result,
    };
    kept.plan.proposals = vec![
        proposal(1, Ok(first)),
        proposal(2, Ok(second)),
        proposal(3, Err("task 5 is gone".into())),
    ];
    let expected = [
        "proposal 2 milestone 2: [2: 7 after 0]",
        "milestone 1: [1: 6 after 0, 1: 7 after 3, 1: 8 after 3, 2: 6 after 3]",
        "proposal 1 milestone 2: [1: 9 after 0]",
        "rest: [1: 10 after 5]",
        "other: []",
    ];
    assert_eq!(sketched(&kept), expected);

    // The first plan of a project.
    let first = Graph {
        tasks: vec![new(1, None)],
        ..Graph::default()
    };
    kept.plan.graph = Graph::default();
    kept.plan.states.clear();
    kept.plan.proposals = vec![proposal(1, Ok(first))];
    kept.assignments.clear();
    assert_eq!(sketched(&kept), ["rest: [1: 1 after 0]"]);
}

#[test]
fn the_architect_is_listed_like_the_planner() {
    let mut kept = kept();
    kept.assignments.clear();
    kept.project.planning = false;
    kept.project.architect_since = Some(70);
    for (problem, icon) in [
        (None, Icon::Working),
        (Some("The disk is full"), Icon::WaitsForTurn),
    ] {
        kept.project.problem = problem.map(Into::into);
        let agents = kept.agents();
        assert_eq!(agents.len(), 1);
        assert_eq!((&*agents[0].name, agents[0].icon), ("Architect", icon));
    }
}

/// Work whose only run was from 1 to 2 minutes, or goes on.
fn timed(id: i64, state: &str, is_over: bool) -> Value {
    let mut work = work(id, state, 1, &[]);
    work["state_since"] = json!(180_000);
    work["outcome"] = json!("changed");
    work["runs"] = json!([{
        "kind": "work", "model": null, "started_at": 60_000,
        "cost": if is_over { json!("unknown") } else { json!("running") },
        "ended_at": is_over.then_some(120_000),
    }]);
    work
}

#[test]
fn the_times_of_a_running_a_waiting_and_a_finished_task_arrive() {
    let mut kept = kept();
    change(&mut kept, timed(11, "done", true));
    change(&mut kept, timed(12, "running", false));
    change(&mut kept, timed(14, "in_review", true));
    let item = |id: i64| {
        let mut items = kept
            .sections()
            .into_iter()
            .flat_map(|one| [one.open, one.finished]);
        let item = items.find_map(|all| all.into_iter().find(|one| one.task == Some(TaskId(id))));
        item.unwrap().time
    };
    let details = |id| {
        crate::details::task(kept.known(), TaskId(id))
            .unwrap()
            .times
    };
    let since = |at| Some(Elapsed::Since { at });
    let over = |words: &str| {
        Some(Elapsed::Over {
            words: words.into(),
        })
    };

    assert_eq!(item(1), over("took 2m"));
    let done = details(1).unwrap();
    let ending = done.ending.unwrap();
    assert_eq!((&*ending.words, ending.at), ("merged", 180_000));
    assert_eq!((done.total, done.agents), (over("2m"), over("1m")));

    assert_eq!(item(2), since(180_000));
    assert_eq!(kept.agents()[0].time, since(180_000));
    let running = details(2).unwrap();
    assert_eq!((running.started, running.ending), (60_000, None));
    assert_eq!(
        (running.total, running.agents),
        (since(60_000), since(60_000))
    );

    assert_eq!(item(4), since(180_000));
    assert_eq!(kept.needs().last().unwrap().since, Some(180_000));
    let waiting = details(4).unwrap();
    assert_eq!((waiting.total, waiting.agents), (since(60_000), over("1m")));
}

#[test]
fn a_time_that_is_not_known_is_left_out() {
    let kept = kept();
    let mut items = kept
        .sections()
        .into_iter()
        .flat_map(|one| [one.open, one.finished]);
    assert!(items.all(|all| all.iter().all(|item| item.time.is_none())));
    assert!(kept.agents().iter().all(|agent| agent.time.is_none()));
    assert!(kept.needs().iter().all(|need| need.since.is_none()));
    for id in 1..=5 {
        let details = crate::details::task(kept.known(), TaskId(id)).unwrap();
        assert_eq!(details.times, None, "{id}");
    }
}
