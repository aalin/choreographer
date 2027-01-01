use super::{Body, Status, day_name, entries, entry_lines, room};
use crate::app::tests::{NOW, STILL, event, opened, planned_work, press, project, respond, says};
use crate::app::{Action, App, Message};
use crate::view::tests::{at, cells, sized, texts};
use choreographer_core::assignment::{AssignmentState, Question};
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::Reply;
use choreographer_core::protocol::{ChatMessage, Event, PlannerNow, Speaker};
use choreographer_core::question::{Choice, Part, QuestionId};
use jiff::civil::date;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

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
    let mut message = app.chat.messages[2].clone();
    message.is_unfinished = true;
    event(&mut app, Event::Chat { message });
    assert_eq!(app.chat.messages.len(), 3);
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
    let panes = |app: &App| shown(app).lines().skip(6).collect::<Vec<_>>().join("\n");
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
    app.chat.follow.move_by(-40);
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
        ..app.chat.messages[0].clone()
    };
    let opened = choreographer_core::protocol::Opened {
        project: app.project.clone().unwrap(),
        assignments: Vec::new(),
        history: Vec::new(),
        plan: app.plan.clone(),
        chat: vec![message("Explain it")],
        planner_read: None,
        questions: Vec::new(),
        ideas: Vec::new(),
        unread_settled: 0,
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

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// Somebody says something so many milliseconds before now.
fn said(app: &mut App, id: i64, speaker: Speaker, before: i64, text: &str) {
    says(app, id, speaker, text);
    app.chat.messages.last_mut().unwrap().at = NOW - before;
}

/// Writes to the planner. The daemon answers later, with this number.
fn write(app: &mut App, text: &str, request: u64) {
    press(app, 'm');
    app.update(Message::Paste(text.into()));
    app.update(Message::Key(KeyCode::Enter.into()));
    app.requested(Some(request));
}

/// Clicks on the first cell of a text.
fn click(app: &mut App, text: &str) -> Vec<Action> {
    let rows = texts(&cells(app, SIZE.0, SIZE.1));
    let found = rows.iter().enumerate().find_map(|(row, line)| {
        let column = line[..line.find(text)?].chars().count();
        Some((column as u16, row as u16))
    });
    let place = found.unwrap_or_else(|| panic!("{text} is missing in\n{}", rows.join("\n")));
    click_at(app, place)
}

fn click_at(app: &mut App, place: (u16, u16)) -> Vec<Action> {
    app.update(at(place, MouseEventKind::Down(MouseButton::Left)));
    app.update(at(place, MouseEventKind::Up(MouseButton::Left)))
}

/// A conversation with everything that can be in it.
fn everything() -> App {
    let mut app = planned_work(&[AssignmentState::Done, AssignmentState::Failed]);
    let long = "Many words about `code` and more. ".repeat(9);
    let blocks = format!("# Title\n\n{long}\n\n```rust\nlet a = 1;\n```\n\n|A|B|\n|-|-|\n|1|2|");
    said(&mut app, 1, Speaker::User, 2 * DAY, "Hello");
    said(&mut app, 2, Speaker::Planner, 2 * DAY, &blocks);
    said(
        &mut app,
        3,
        Speaker::Event,
        DAY,
        "Task 1 (A (b) c) is merged. The worker reports: x",
    );
    said(
        &mut app,
        4,
        Speaker::Event,
        DAY,
        &format!("Task 2 (B) failed: {long}"),
    );
    said(&mut app, 5, Speaker::Mcp, DAY, &long);
    said(&mut app, 6, Speaker::Planner, 9 * MINUTE, "One");
    said(&mut app, 7, Speaker::Planner, 8 * MINUTE, "Two");
    app.chat.messages.last_mut().unwrap().is_unfinished = true;
    says(&mut app, 8, Speaker::Planner, "not shown");
    let mut part = Part::new("Which one?", &["left"]);
    part.options.push(Choice::new(&long));
    let asks = vec![part];
    app.chat.messages.last_mut().unwrap().asks.clone_from(&asks);
    app.chat.questions = vec![Question::new(QuestionId(8), asks)];
    says(&mut app, 9, Speaker::Planner, "Meanwhile");
    says(&mut app, 10, Speaker::User, "left");
    app.chat.messages.last_mut().unwrap().closes = Some(QuestionId(8));
    write(&mut app, &long, 5);
    write(&mut app, "Refused", 6);
    let message = "a reason that is long enough for more than one line".into();
    respond(&mut app, 6, Reply::Error { message });
    writes(&mut app, 0, &long);
    app
}

#[test]
fn heights_and_lines_agree_at_every_width() {
    let app = everything();
    for width in [1, 9, 20, 34, 49, 50, 70, 150] {
        let mut writing = app.chat.writing.borrow_mut();
        writing.format(room(width));
        let status = Status {
            lines: vec!["Thinking".into()],
            stop: None,
        };
        for writing in [writing.lines(), &[]] {
            let entries = entries(&app, width, writing, &status);
            // A line about a fresh start can also be below a text that grows.
            assert_eq!(entries.len(), 13 + usize::from(!writing.is_empty()));
            for entry in &entries {
                let all = entry_lines(&app, entry, width, 0..usize::MAX);
                assert_eq!(all.len(), entry.height(), "{} at {width}", entry.id);
                // Every part is the same as in the whole.
                for start in 0..all.len() {
                    let part = entry_lines(&app, entry, width, start..start + 2);
                    assert_eq!(part, all[start..all.len().min(start + 2)]);
                }
                let widest = all.iter().map(ratatui::text::Line::width).max();
                // The status and the text of the narrowest bubble need a few columns.
                let is_status = matches!(entry.body, Body::Status(_));
                assert!(is_status || width < 20 || widest <= Some(width + 1));
            }
        }
    }
}

#[test]
fn messages_of_one_speaker_are_a_group_and_a_line_separates_days() {
    let mut app = opened(ProjectState::Active, &[]);
    said(&mut app, 1, Speaker::User, 18 * DAY, "Long ago");
    said(&mut app, 2, Speaker::User, DAY, "Before");
    said(&mut app, 3, Speaker::Planner, 7 * MINUTE, "First");
    said(&mut app, 4, Speaker::Planner, 3 * MINUTE, "Second");
    said(
        &mut app,
        5,
        Speaker::Event,
        2 * MINUTE,
        "Something happened",
    );
    said(&mut app, 6, Speaker::Planner, MINUTE, "Third");
    let rows = texts(&cells(&app, SIZE.0, SIZE.1));
    let chat = rows
        .iter()
        .map(|row| row.chars().skip(82).collect::<String>());
    let trimmed = chat.map(|row| row.trim_matches([' ', '\u{2500}', '\u{258e}']).to_owned());
    let chat: Vec<_> = trimmed.collect();
    let expected = [
        "Mon 28 December 2026",
        "You  08:00",
        "Long ago",
        "",
        "Yesterday",
        "You  08:00",
        "Before",
        "\u{2713} Sent",
        "Today",
        "Planner  07:53",
        "First",
        "",
        "Second",
        "",
        "\u{b7} Something happened  07:58",
        "Planner  07:59",
        "Third",
    ];
    let shown: Vec<_> = chat[7..]
        .iter()
        .map(|row| row.trim_matches('\u{2580}'))
        .collect();
    // The first one is not read either.
    let mut expected = expected.to_vec();
    expected[3] = "\u{2713} Sent";
    assert_eq!(shown[..expected.len()], expected);
    let today = date(2027, 1, 1);
    assert_eq!(day_name(date(2026, 12, 31), today), "Yesterday");
    assert_eq!(day_name(date(2027, 3, 2), today), "Tue 2 March");
}

#[test]
fn a_sent_message_is_there_at_once_and_becomes_read_without_a_jump() {
    let mut app = opened(ProjectState::Active, &[]);
    says(&mut app, 1, Speaker::User, "Before");
    event(&mut app, Event::PlannerRead { message: 1 });
    write(&mut app, "My text", 5);
    // Everything except the state, which only the newest message has.
    let without = |app: &App, state: &str| {
        let shown = shown(app);
        assert!(shown.contains(state), "{state} is missing in\n{shown}");
        assert_eq!(shown.matches("My text").count(), 1, "{shown}");
        let states =
            ["Sending", "Sent", "Read"].map(|name| shown.matches(&format!("{name} \"")).count());
        assert_eq!(states.iter().sum::<usize>(), 1, "{shown}");
        shown.replace(state, &" ".repeat(state.chars().count()))
    };
    let before = without(&app, "\u{25cb} Sending");
    says(&mut app, 2, Speaker::User, "My text");
    respond(&mut app, 5, Reply::Done);
    assert!(app.chat.sent.is_empty());
    assert_eq!(without(&app, "\u{2713} Sent"), before);
    event(&mut app, Event::PlannerRead { message: 2 });
    assert_eq!(without(&app, "\u{2713}\u{2713} Read"), before);
}

#[test]
fn a_message_that_was_not_sent_says_so_and_can_be_written_again() {
    let mut app = opened(ProjectState::Active, &[]);
    write(&mut app, "My text", 5);
    let message = "disk full".into();
    respond(&mut app, 5, Reply::Error { message });
    let screen = shown(&app);
    assert!(
        screen.contains("My text") && screen.contains("Not sent: disk full"),
        "{screen}"
    );
    click(&mut app, "Write again");
    assert_eq!(app.form.as_ref().unwrap().text(), "My text");
    assert!(app.chat.sent.is_empty());
}

#[test]
fn a_button_counts_new_messages_and_leads_to_the_first() {
    let mut app = opened(ProjectState::Active, &[]);
    for id in 1..=40 {
        says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
    }
    assert!(!shown(&app).contains('\u{2193}'), "the end is visible");
    app.chat.follow.move_by(-30);
    let before = row(&app, "Message 20.");
    assert!(before.is_some() && shown(&app).contains("\u{2193} To the end"));
    says(&mut app, 41, Speaker::Event, "Something happened");
    says(&mut app, 42, Speaker::User, "From another terminal");
    assert!(shown(&app).contains("\u{2193} To the end"));
    says(
        &mut app,
        43,
        Speaker::Planner,
        &"First new one. ".repeat(100),
    );
    assert!(shown(&app).contains("\u{2193} 1 new message "));
    says(&mut app, 44, Speaker::Mcp, &"Second new one. ".repeat(100));
    assert!(shown(&app).contains("\u{2193} 2 new messages"));
    assert_eq!(row(&app, "Message 20."), before, "nothing moves");

    // The user goes on writing.
    press(&mut app, 'm');
    app.update(Message::Paste("My text".into()));
    shown(&app);
    click(&mut app, "2 new messages");
    assert_eq!(app.form.as_ref().unwrap().text(), "My text");
    let screen = shown(&app);
    assert!(screen.contains("From another terminal") && screen.contains("First new one."));
    assert!(screen.contains("\u{2193} 1 new message "), "{screen}");
    app.update(Message::Key(KeyCode::Esc.into()));
    press(&mut app, 'G');
    let screen = shown(&app);
    assert!(screen.contains("Second new one.") && !screen.contains('\u{2193}'));
}

#[test]
fn an_event_has_the_color_of_its_result_and_opens_its_task() {
    use crate::theme;
    let mut app = planned_work(&[AssignmentState::Done, AssignmentState::Failed]);
    let title = "A failed (very) long title that would take all of the room here";
    let report = format!("is merged. The worker reports: {}", "word ".repeat(40));
    let text = format!("Task 1 ({title}) {report}\n\nSecond line");
    says(&mut app, 1, Speaker::Event, &text);
    says(&mut app, 2, Speaker::Event, "Task 2 (B) failed, see task 9");
    says(
        &mut app,
        3,
        Speaker::Event,
        "The worker on task 1 (C) asks:\n\nWhy?",
    );
    let rows = cells(&app, SIZE.0, SIZE.1);
    let has = |symbol: &str, color| {
        let mut cells = rows.iter().flatten();
        cells.any(|cell| cell.symbol() == symbol && cell.fg == color)
    };
    assert!(has("\u{2713}", theme::DONE) && has("\u{2717}", theme::FAILED));
    assert!(has("?", theme::NEEDS_YOU));
    let screen = shown(&app);
    assert!(
        screen.contains("merged") && !screen.contains("Second line"),
        "{screen}"
    );
    let copied = click(&mut app, "2 (B)");
    assert_eq!(
        (copied.is_empty(), app.selected_id()),
        (false, Some(TaskId(2)))
    );
    // This task does not exist.
    click(&mut app, "9   ");
    assert_eq!(app.selected_id(), Some(TaskId(2)));
}

#[test]
fn a_click_beside_a_bubble_does_nothing() {
    let mut app = opened(ProjectState::Active, &[]);
    let asks = vec![Part::new("Which one?", &["left"])];
    says(&mut app, 1, Speaker::Planner, "not shown");
    app.chat.messages[0].asks.clone_from(&asks);
    let questions = vec![Question::new(QuestionId(1), asks)];
    event(&mut app, Event::QuestionsChanged { questions });
    let row = row(&app, "Which one?").unwrap() as u16;
    assert_eq!(click_at(&mut app, (SIZE.0 - 4, row)), []);
    assert!(app.choosing().is_none());
    click(&mut app, "Which one?");
    assert!(app.choosing().is_some());
}

#[test]
fn text_from_two_bubbles_is_copied_as_it_was_written() {
    let mut app = opened(ProjectState::Active, &[]);
    said(&mut app, 1, Speaker::User, DAY, "My question");
    says(
        &mut app,
        2,
        Speaker::Planner,
        "The answer\n\nwith two parts",
    );
    says(&mut app, 3, Speaker::Planner, "And more");
    shown(&app);
    let from = row(&app, "My question").unwrap();
    // NOW shows the last message, too.
    let to = shown(&app)
        .lines()
        .skip(3)
        .position(|line| line.contains("And more"));
    let to = to.unwrap() + 3;
    // Beside the bubble, where nothing can be clicked.
    let start = (84, from as u16);
    app.update(at(start, MouseEventKind::Down(MouseButton::Left)));
    let end = (SIZE.0 - 2, to as u16);
    app.update(at(end, MouseEventKind::Drag(MouseButton::Left)));
    shown(&app);
    let copied = app.update(at(end, MouseEventKind::Up(MouseButton::Left)));
    let expected = "My question\n\nThe answer\n\nwith two parts\n\nAnd more";
    assert_eq!(copied, [Action::Copy(expected.into())]);
}
