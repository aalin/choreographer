use crate::app::tests::{NOW, STILL, event, opened, project, says};
use crate::app::{App, Message};
use crate::view::tests::sized;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{ChatMessage, Event, PlannerNow, Speaker};
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

const SIZE: (u16, u16) = (120, 30);

fn planning() -> App {
    let mut app = opened(ProjectState::Active, &[]);
    says(&mut app, 1, Speaker::User, "Explain it");
    let mut project = project(ProjectState::Active);
    project.planning = true;
    event(&mut app, Event::ProjectChanged { project });
    app
}

fn writes(app: &mut App, from: usize, text: &str) {
    let text = text.into();
    event(app, Event::PlannerText { from, text });
}

fn does(app: &mut App, running: Option<&str>, since: i64) {
    let running = running.map(str::to_owned);
    let now = PlannerNow { running, since };
    event(app, Event::PlannerNow { now });
}

fn shown(app: &App) -> String {
    sized(app, SIZE.0, SIZE.1)
}

/// The row with this text.
fn row(app: &App, text: &str) -> Option<usize> {
    shown(app).lines().position(|line| line.contains(text))
}

#[test]
fn the_end_of_the_chat_says_what_the_planner_does_until_it_writes() {
    let mut app = planning();
    does(&mut app, None, NOW - 3_000);
    assert!(shown(&app).contains("Thinking, 3s"));
    assert!(app.shows_running(), "the time goes on");
    does(&mut app, Some("> Read: /work/demo/view.rs"), NOW - 12_000);
    assert!(shown(&app).contains("Reading view.rs, 12s"));
    // While it writes, the text is the status.
    writes(&mut app, 0, "Some **wor");
    let screen = shown(&app);
    assert!(screen.contains("Some wor") && !screen.contains("Reading view.rs"));
    // A message of somebody else in between comes first.
    says(&mut app, 2, Speaker::Event, "Task 1 is merged");
    writes(&mut app, 10, "ds** here");
    assert!(row(&app, "Task 1 is merged") < row(&app, "Some words here"));

    // The whole message counts, whatever arrived before.
    says(&mut app, 3, Speaker::Planner, "Other words.");
    let screen = shown(&app);
    assert!(screen.contains("Other words.") && !screen.contains("Some words"));
    assert!(!screen.contains("Thinking") && !app.shows_running());
    does(&mut app, None, NOW);
    assert!(shown(&app).contains("Thinking, 0s"));
    let mut message = app.chat[2].clone();
    message.is_unfinished = true;
    event(&mut app, Event::Chat { message });
    assert_eq!(app.chat.len(), 3);
    assert!(shown(&app).contains("Not finished"));
    let project = project(ProjectState::Active);
    event(&mut app, Event::ProjectChanged { project });
    assert!(!shown(&app).contains("Thinking"));
}

#[test]
fn the_whole_message_replaces_the_text_without_a_visible_change() {
    let mut app = planning();
    let text = "# Title\n\nSee [a](https://a.example), **b**.\n\n| A | B |\n|--|--|\n| 1 | 2 |\n\n\
                1. one\n\n2. two\n\n```rust\nlet a = 1;\n```\n\nEnd";
    let mut at = 0;
    for piece in text.split_inclusive(' ') {
        writes(&mut app, at, piece);
        at += piece.len();
        shown(&app);
    }
    // NOW shows the last message.
    let panes = |app: &App| shown(app).lines().skip(3).collect::<Vec<_>>().join("\n");
    let before = panes(&app);
    assert!(before.contains("End"));
    says(&mut app, 2, Speaker::Planner, text);
    assert_eq!(panes(&app), before);
}

#[test]
fn a_growing_text_follows_only_if_the_user_is_at_the_end() {
    let lines = |from: usize, to: usize| -> String {
        (from..to).map(|line| format!("Line {line}.\n\n")).collect()
    };
    let mut app = planning();
    let start = lines(100, 150);
    writes(&mut app, 0, &start);
    assert!(row(&app, "Line 149.").is_some());
    let more = lines(150, 170);
    writes(&mut app, start.len(), &more);
    assert!(row(&app, "Line 169.").is_some(), "it follows");

    // Inside the text that grows, also when it gets complete.
    app.chat_follow.move_by(-40);
    let before = shown(&app);
    let place = row(&app, "Line 145.");
    assert!(place.is_some() && !before.contains("Line 169."));
    let end = lines(170, 200);
    writes(&mut app, start.len() + more.len(), &end);
    assert_eq!(row(&app, "Line 145."), place);
    says(
        &mut app,
        2,
        Speaker::Planner,
        (start + &more + &end).trim_end(),
    );
    assert_eq!(row(&app, "Line 145."), place);
}

#[test]
fn nothing_moves_while_the_user_selects_text() {
    let mut app = planning();
    let text = "First words here\n\nand the last line grows";
    writes(&mut app, 0, text);
    let screen = shown(&app);
    let at = |text: &str| {
        let (row, line) = screen
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains(text))
            .unwrap();
        let column = line[..line.find(text).unwrap()].chars().count();
        // Each line of the screen begins with a quote.
        (column as u16 - 1, row as u16)
    };
    let mouse = |app: &mut App, kind, (column, row)| {
        app.update(Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }))
    };
    let (start, end) = (at("First"), at("line grows"));
    mouse(&mut app, MouseEventKind::Down(MouseButton::Left), start);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), end);
    shown(&app);
    writes(&mut app, text.len(), " longer\n\nand longer");
    assert!(!shown(&app).contains("longer"));
    let actions = mouse(&mut app, MouseEventKind::Up(MouseButton::Left), end);
    let expected = "First words here\n\nand the last l";
    assert_eq!(actions, [crate::app::Action::Copy(expected.into())]);
    // Then it goes on.
    assert!(shown(&app).contains("and longer"));
}

#[test]
fn a_client_that_connects_in_the_middle_goes_on_with_the_rest() {
    let mut app = planning();
    let message = |text: &str| ChatMessage {
        text: text.into(),
        ..app.chat[0].clone()
    };
    let opened = choreographer_core::protocol::Opened {
        project: app.project.clone().unwrap(),
        assignments: Vec::new(),
        history: Vec::new(),
        plan: app.plan.clone(),
        chat: vec![message("Explain it")],
        questions: Vec::new(),
        planner_activity: None,
        planner_now: None,
        planner_text: "So far".into(),
        limits: app.limits.clone(),
        settings: STILL,
    };
    writes(&mut app, 0, "Something old");
    let reply = choreographer_core::protocol::Reply::Opened(Box::new(opened));
    crate::app::tests::respond(&mut app, 1, reply);
    assert!(shown(&app).contains("So far"));
    // An update can repeat what is known already.
    writes(&mut app, 3, "far, so good");
    assert!(shown(&app).contains("So far, so good"));
}
