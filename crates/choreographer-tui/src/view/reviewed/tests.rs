use crate::app::App;
use crate::app::tests::{event, press, reviewing};
use crate::review::Reviewing;
use crate::view::tests::sized;
use choreographer_core::assignment::AssignmentState;
use choreographer_core::finding::Suggestion;
use choreographer_core::protocol::Event;
use choreographer_core::recommended::{Advice, Decision, Recommendation, WorkAdvice};
use choreographer_core::settled::{SettledBy, WorkDecision};

/// Wide enough that no text here wraps.
const SIZE: (u16, u16) = (220, 40);

fn recommended(app: &App, is_current: bool) -> WorkAdvice {
    let id = app.assignments[0].id;
    WorkAdvice {
        commit: app.reviews[&id].review.commit.clone(),
        is_current,
        recommendation: Recommendation {
            agent: "Codex".into(),
            at: 0,
            advice: Advice {
                decision: Some(Decision::RequestChanges),
                changes: "Add an index.".into(),
                answers: Vec::new(),
                reason: "It is slow.".into(),
            },
        },
    }
}

fn decision(is_approved: bool, changes: &str) -> WorkDecision {
    WorkDecision {
        by: SettledBy::Connected {
            name: "Codex".into(),
        },
        at: 0,
        commit: "before".into(),
        is_approved,
        changes: changes.into(),
        reason: "I tried it.".into(),
    }
}

/// The daemon says that the work has changed.
fn advised(app: &mut App, advice: WorkAdvice) {
    let mut assignment = app.assignments[0].clone();
    assignment.work_advice = vec![advice];
    event(app, Event::AssignmentChanged { assignment });
}

#[test]
fn the_review_shows_what_is_recommended_now_and_why_the_work_came_back() {
    let mut app = reviewing();
    let advice = recommended(&app, false);
    advised(&mut app, advice);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(!shown.contains("Add an index."), "{shown}");

    let advice = recommended(&app, true);
    advised(&mut app, advice);
    let long = "word ".repeat(500);
    app.assignments[0].work_decisions = vec![decision(false, &long)];
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in [
        "\u{2606} Codex, a connected agent, recommends to",
        "Add an index.",
        "Why: It is slow.",
        "You decide.",
        "sent this work back before",
        "The Output view shows all of it.",
        "src/a.rs",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}

#[test]
fn the_decision_of_the_worker_is_above_the_summary() {
    let mut app = reviewing();
    assert!(!sized(&app, SIZE.0, SIZE.1).contains("Decision of the worker"));
    for state in [AssignmentState::InReview, AssignmentState::Done] {
        let mut assignment = app.assignments[0].clone();
        assignment.state = state;
        assignment.summary = Some("The report".into());
        assignment.decision = Some("Use **SQLite**.".into());
        event(&mut app, Event::AssignmentChanged { assignment });
        let id = app.assignments[0].id;
        if let Some(before) = app.reviews.get(&id) {
            let reviewing = Reviewing::new(before.review.clone(), "The report", &[], &[]);
            app.reviews.insert(id, reviewing);
        }
        let shown = sized(&app, SIZE.0, SIZE.1);
        let places = ["Decision of the worker", "Use SQLite.", "The report"];
        let places = places.map(|text| shown.find(text));
        assert!(places[0].is_some() && places.is_sorted(), "{shown}");
    }
}

#[test]
fn suggestions_for_the_documentation_are_below_the_summary() {
    let mut app = reviewing();
    assert!(!sized(&app, SIZE.0, SIZE.1).contains("Suggestions for the documentation"));
    let suggestion = |title: &str| Suggestion {
        title: title.into(),
        details: "Say **how**.".into(),
    };
    for state in [AssignmentState::InReview, AssignmentState::Done] {
        let mut assignment = app.assignments[0].clone();
        assignment.state = state;
        assignment.summary = Some("The report".into());
        assignment.suggestions = vec![suggestion("README: tests"), suggestion("README: names")];
        let suggestions = assignment.suggestions.clone();
        event(&mut app, Event::AssignmentChanged { assignment });
        let id = app.assignments[0].id;
        if let Some(before) = app.reviews.get(&id) {
            let review = before.review.clone();
            let reviewing = Reviewing::new(review, "The report", &suggestions, &[]);
            app.reviews.insert(id, reviewing);
        }
        let shown = sized(&app, SIZE.0, SIZE.1);
        let heading = "Suggestions for the documentation";
        let places = [
            "The report",
            heading,
            "README: tests",
            "Say how.",
            "README: names",
        ];
        let places = places.map(|text| shown.find(text));
        assert!(places[0].is_some() && places.is_sorted(), "{shown}");
        assert_eq!(shown.matches(heading).count(), 1);
    }
}

#[test]
fn what_arrives_during_the_review_keeps_the_cursor_and_the_comment() {
    let mut app = reviewing();
    let id = app.assignments[0].id;
    let mut review = app.reviews[&id].review.clone();
    let lines: String = (1..=80).map(|line| format!("+line {line}\n")).collect();
    review.diff = format!("diff --git a/src/a.rs b/src/a.rs\n@@ -0,0 +1,80 @@\n{lines}");
    app.reviews
        .insert(id, Reviewing::new(review, "Done", &[], &[]));
    sized(&app, SIZE.0, SIZE.1);
    for _ in 0..9 {
        press(&mut app, 'j');
    }
    let cursor = app.reviews[&id].cursor;
    let comments = &mut app.reviews.get_mut(&id).unwrap().comments;
    comments.insert(cursor, "My comment".into());
    let place = |app: &App| {
        let shown = sized(app, SIZE.0, SIZE.1);
        let row = shown.lines().position(|line| line.contains("My comment"));
        (row.unwrap_or_else(|| panic!("{shown}")), shown)
    };
    let (before, shown) = place(&app);
    assert!(!shown.contains("\u{2606}"), "{shown}");

    let advice = recommended(&app, true);
    advised(&mut app, advice);
    let (after, shown) = place(&app);
    assert!(before.abs_diff(after) <= 1, "{before}, {after}\n{shown}");
    assert!(shown.contains("recommendation at the top"), "{shown}");
    assert_eq!(app.reviews[&id].cursor, cursor);

    // It can be read there, and the note is gone.
    for _ in 0..30 {
        press(&mut app, 'k');
        sized(&app, SIZE.0, SIZE.1);
    }
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("Add an index."), "{shown}");
    assert!(!shown.contains("at the top"), "{shown}");
}

#[test]
fn the_details_of_merged_work_name_the_agent_that_approved_it() {
    let mut app = reviewing();
    let mut assignment = app.assignments[0].clone();
    assignment.state = AssignmentState::Done;
    assignment.work_decisions = vec![decision(false, "Add an index."), decision(true, "")];
    event(&mut app, Event::AssignmentChanged { assignment });
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in [
        "Sent back by Codex, a connected agent",
        "Add an index.",
        "Approved by Codex, a connected agent",
        "I tried it.",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}
