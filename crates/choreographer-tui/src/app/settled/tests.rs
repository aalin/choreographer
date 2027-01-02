use super::*;
use crate::app::approach::tests::{approach, change, questions, showing};
use crate::app::ideas::tests::{act, ideas};
use crate::app::tests::{NOW, event, planned_work, press, respond, reviewing, says};
use crate::theme;
use crate::view::tests::{cells, click_text, sized};
use choreographer_core::approach::ApproachState;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::graph::{Author, TaskId};
use choreographer_core::idea::{Decision, DecisionId, IdeaId};
use choreographer_core::protocol::{Event, Reply, Speaker};
use choreographer_core::question::{Answer, Part, QuestionId};
use choreographer_core::settled::{Answered, SettledBy, WorkDecision};

const SIZE: (u16, u16) = (120, 40);
const NARROW: (u16, u16) = (80, 24);

fn codex() -> SettledBy {
    SettledBy::Connected {
        name: "Codex".into(),
    }
}

/// A decision about task 1.
fn decision(id: i64) -> Settled {
    Settled {
        id: SettledId(id),
        by: codex(),
        at: NOW,
        subject: Subject::WorkerQuestion {
            work: Work {
                assignment: AssignmentId(11),
                tasks: vec![TaskId(1)],
                title: "Orders".into(),
            },
            question: QuestionId(id),
        },
        parts: vec![Part::new(format!("Side {id}?"), &["left", "right"])],
        answers: vec![Answer::option(2)],
        reason: format!("Because {id}"),
        is_read: false,
    }
}

fn list(before: Option<i64>) -> Action {
    Action::Send(Command::ListSettled {
        path: "/work/demo".into(),
        before: before.map(SettledId),
    })
}

fn mark(read: SettledRead) -> [Action; 1] {
    let path = "/work/demo".into();
    [Action::Send(Command::MarkSettledRead { path, read })]
}

/// Answers the request for a portion.
fn arrives(app: &mut App, entries: Vec<Settled>, has_more: bool) -> Vec<Action> {
    app.decisions_requested(Some(70));
    let unread = entries.iter().filter(|entry| !entry.is_read).count();
    let page = SettledPage {
        entries,
        unread,
        has_more,
    };
    respond(app, 70, Reply::Settled(Box::new(page)))
}

fn shown(app: &App) -> String {
    sized(app, SIZE.0, SIZE.1)
}

/// The list with these decisions, newest first.
fn listing(entries: Vec<Settled>, has_more: bool) -> App {
    let mut app = planned_work(&[AssignmentState::Running]);
    let unread = entries.len();
    event(&mut app, Event::SettledChanged { unread });
    assert_eq!(press(&mut app, 'E'), [list(None)]);
    arrives(&mut app, entries, has_more);
    app
}

fn row_of(app: &App, text: &str) -> Option<usize> {
    shown(app).lines().position(|line| line.contains(text))
}

#[test]
fn the_sign_opens_the_list_which_leads_to_tasks_and_ideas() {
    let mut app = ideas();
    assert!(!shown(&app).contains("new decision"));
    event(&mut app, Event::SettledChanged { unread: 1 });
    let screen = shown(&app);
    assert!(screen.contains("Nothing right now."), "it is quiet");
    let asked = click_text(&mut app, SIZE, "1 new decision");
    assert_eq!(asked, [list(None)]);
    let mut about_idea = decision(1);
    about_idea.subject = Subject::IdeaQuestion {
        idea: IdeaId(1),
        title: "Coupons".into(),
        question: QuestionId(1),
    };
    arrives(&mut app, vec![about_idea], false);
    let screen = shown(&app);
    for text in [
        "Codex, a connected agent",
        "Side 1?",
        "right",
        "Because 1",
        "Mark as read",
    ] {
        assert!(screen.contains(text), "{text} is missing in\n{screen}");
    }
    click_text(&mut app, SIZE, "Go to idea");
    assert!(app.permission_list.is_none() && app.ideas.is_open());
    assert_eq!(app.ideas.chosen_id(), Some(IdeaId(1)));

    // In a narrow terminal, the entry takes the place of the list.
    let mut app = listing(vec![decision(1)], false);
    let screen = sized(&app, NARROW.0, NARROW.1);
    assert!(!screen.contains("Because 1"), "{screen}");
    app.update(super::super::Message::Key(KeyCode::Enter.into()));
    assert!(sized(&app, NARROW.0, NARROW.1).contains("Because 1"));
    app.selection = None;
    app.update(super::super::Message::Key(KeyCode::Enter.into()));
    assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
    assert!(app.permission_list.is_none());
}

#[test]
fn a_new_entry_does_not_move_the_list_and_stays_unread() {
    let mut app = listing(vec![decision(2), decision(1)], false);
    let before = row_of(&app, "Side 1?");
    event(&mut app, Event::SettledChanged { unread: 3 });
    arrives(&mut app, vec![decision(3), decision(2), decision(1)], false);
    assert_eq!(row_of(&app, "Side 1?"), before);
    assert!(!shown(&app).contains("Side 3?"));
    assert_eq!(
        click_text(&mut app, SIZE, "Mark all as read"),
        mark(SettledRead::UpTo(SettledId(2)))
    );
    assert_eq!(press(&mut app, 'r'), mark(SettledRead::One(SettledId(2))));
    click_text(&mut app, SIZE, "1 newer");
    assert!(shown(&app).contains("Side 3?"));
    assert_eq!(press(&mut app, 'a'), mark(SettledRead::UpTo(SettledId(3))));
}

#[test]
fn all_can_be_marked_as_read_where_the_button_has_no_room() {
    for (width, text) in [(NARROW.0, "Mark all as read"), (50, "mark all as read")] {
        let mut app = listing(vec![decision(1)], false);
        assert_eq!(
            click_text(&mut app, (width, NARROW.1), text),
            mark(SettledRead::UpTo(SettledId(1)))
        );
    }
}

#[test]
fn older_entries_arrive_near_the_end_and_a_change_reads_all_again() {
    let numbers = |from: i64, to: i64| (to..=from).rev().map(decision).collect::<Vec<_>>();
    let mut app = listing(numbers(60, 11), true);
    shown(&app);
    assert_eq!(press(&mut app, 'j'), []);
    let mut asked = Vec::new();
    for _ in 0..48 {
        asked.extend(press(&mut app, 'j'));
        shown(&app);
    }
    assert_eq!(asked, [list(Some(11))], "only once");
    arrives(&mut app, numbers(10, 1), false);
    for _ in 0..20 {
        assert_eq!(press(&mut app, 'j'), []);
    }
    assert!(shown(&app).contains("Because 1 "));
    let event = Event::SettledChanged { unread: 0 };
    let message = choreographer_core::protocol::ServerMessage::Event(Box::new(event));
    let asked = app.update(super::super::Message::Server(message));
    assert_eq!(asked, [list(None)]);
    assert_eq!(arrives(&mut app, numbers(60, 11), true), [list(Some(11))]);
    arrives(&mut app, numbers(10, 1), false);
    assert!(shown(&app).contains("Because 1 "), "it is still chosen");
}

#[test]
fn tasks_and_conversations_say_when_a_connected_agent_decided() {
    let mut app = showing(&questions());
    for (by, expected, comment) in [
        (
            Some(codex()),
            "Codex, a connected agent, approved this",
            "Its answers",
        ),
        (
            Some(SettledBy::User),
            "You approved this approach.",
            "Your answers",
        ),
        (None, "This approach was approved.", "Answers"),
    ] {
        let mut decided = approach(1, &questions());
        decided.state = ApproachState::Approved;
        decided.answers = "right".into();
        decided.settled_by = by;
        change(&mut app, AssignmentState::NeedsInput, decided);
        app.show_view(View::Approach);
        let screen = shown(&app);
        assert!(screen.contains(expected), "{expected} in\n{screen}");
        assert!(screen.contains(comment), "{comment} in\n{screen}");
    }

    let mut work = app.assignments[0].clone();
    work.answered = vec![Answered {
        by: codex(),
        at: NOW,
        question: "Which side?".into(),
        answer: "left".into(),
        reason: "It is shorter".into(),
    }];
    event(&mut app, Event::AssignmentChanged { assignment: work });
    app.show_view(View::Output);
    let screen = shown(&app);
    assert!(
        screen.contains("Answered by Codex, a connected"),
        "{screen}"
    );
    assert!(screen.contains("It is shorter"), "{screen}");

    let mut app = planned_work(&[]);
    says(&mut app, 1, Speaker::Planner, "One?");
    for (id, speaker, by) in [
        (2, Speaker::User, SettledBy::User),
        (3, Speaker::Mcp, codex()),
    ] {
        says(&mut app, id, speaker, "Yes");
        let mut message = app.chat.messages.last().unwrap().clone();
        (message.closes, message.settled_by) = (Some(QuestionId(1)), Some(by));
        event(&mut app, Event::Chat { message });
    }
    says(&mut app, 4, Speaker::Mcp, "Something else");
    let screen = sized(&app, 180, 40);
    assert_eq!(screen.matches("Answered by").count(), 1, "{screen}");
    assert!(screen.contains("Answered by Codex, a connected agent"));
    assert!(screen.contains("Connected agent  "), "{screen}");
    let message = |question| {
        let answer = &app.chat.messages[question as usize];
        let mut message = answer.clone();
        message.closes = Some(QuestionId(question));
        message
    };
    let messages = [message(1), message(2)];

    let mut app = ideas();
    act(&mut app, KeyCode::Char('i'));
    let idea = app.ideas.chosen_id().unwrap();
    for message in messages {
        event(&mut app, Event::IdeaMessage { idea, message });
    }
    let decisions = [(1, "First"), (2, "Second")].map(|(id, text)| Decision {
        id: DecisionId(id),
        text: text.into(),
        by: Author::User,
        question: Some(QuestionId(id)),
    });
    let decisions = decisions.to_vec();
    event(&mut app, Event::IdeaDecisionsChanged { idea, decisions });
    let screen = sized(&app, 180, 40);
    assert!(screen.contains("First (you)"), "{screen}");
    let expected = "Second (Codex, a connected agent)";
    assert!(screen.contains(expected), "{screen}");
}

/// Fails unless the name of the connected agent, and the bar before it, have the color of agents.
fn assert_name_has_the_color_of_agents(app: &App, has_bar: bool) {
    let name: Vec<_> = "Codex, a connected".chars().map(String::from).collect();
    let (mut names, mut bars) = (0, 0);
    for row in cells(app, SIZE.0, SIZE.1) {
        let symbols: Vec<_> = row.iter().map(|cell| cell.symbol()).collect();
        let Some(start) = symbols.windows(name.len()).position(|w| w == name) else {
            continue;
        };
        for cell in &row[start..start + name.len()] {
            assert_ne!(cell.fg, theme::AGENT_MESSAGE, "{}", shown(app));
        }
        names += usize::from(row[start].fg == theme::AGENT);
        if let Some(bar) = row[..start]
            .iter()
            .rfind(|cell| cell.symbol() == "\u{258e}")
        {
            assert_eq!(bar.fg, theme::AGENT, "{}", shown(app));
            bars += 1;
        }
    }
    assert!(names > 0, "{}", shown(app));
    assert_eq!(bars > 0, has_bar, "{}", shown(app));
}

#[test]
fn the_names_of_connected_agents_can_be_read() {
    let list = listing(vec![decision(1)], false);
    assert_name_has_the_color_of_agents(&list, false);

    let mut app = reviewing();
    let mut assignment = app.assignments[0].clone();
    assignment.work_decisions = vec![WorkDecision {
        by: codex(),
        at: NOW,
        commit: "before".into(),
        is_approved: false,
        changes: "Add an index.".into(),
        reason: "It is slow.".into(),
    }];
    let work = assignment.clone();
    event(&mut app, Event::AssignmentChanged { assignment });
    assert_name_has_the_color_of_agents(&app, true);

    // The output of the merged work.
    let mut assignment = work;
    assignment.state = AssignmentState::Done;
    event(&mut app, Event::AssignmentChanged { assignment });
    assert_name_has_the_color_of_agents(&app, true);
}
