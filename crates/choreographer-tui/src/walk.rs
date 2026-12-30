//! Uses the TUI with only the mouse, and with only the keys. Everything is found by its text on
//! the screen.

use crate::app::help::Help;
use crate::app::tests::{assignment, event, opened, plan, project, question, respond, says};
use crate::app::{Action, App, Message};
use crate::mouse::Target;
use crate::panes::Pane;
use crate::pointer::Shape;
use crate::theme::{self, Color};
use crate::view::tests::{at, cells, click_at, screens, sized, texts};
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, Review};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Command, Event, Reply, Speaker};
use choreographer_core::question::{Answer, QuestionId};
use ratatui::crossterm::event::{KeyCode, MouseButton, MouseEventKind};
use ratatui::layout::Position;
use ratatui::style::Modifier;

const SIZE: (u16, u16) = (120, 40);

/// The column and the row where a text starts.
fn find(app: &App, text: &str) -> (u16, u16) {
    let rows = texts(&cells(app, SIZE.0, SIZE.1));
    let found = rows.iter().enumerate().find_map(|(row, line)| {
        let start = line.find(text)?;
        Some((line[..start].chars().count() as u16, row as u16))
    });
    found.unwrap_or_else(|| panic!("{text:?} is missing in\n{}", rows.join("\n")))
}

/// Uses the button with this text, which starts with its key: clicks on it, or presses the key.
fn use_button(app: &mut App, by_mouse: bool, text: &str) -> Vec<Action> {
    let (column, row) = find(app, text);
    if by_mouse {
        // The space at the start belongs to the button.
        return click_at(app, column + 1, row);
    }
    let key = match text.split_whitespace().next().unwrap() {
        "enter" => KeyCode::Enter,
        "esc" => KeyCode::Esc,
        key => KeyCode::Char(key.chars().next().unwrap()),
    };
    app.update(Message::Key(key.into()))
}

fn paste(app: &mut App, text: &str) {
    app.update(Message::Paste(text.into()));
}

fn walk(by_mouse: bool) {
    let app = &mut opened(ProjectState::Active, &["setup: npm install"]);
    let path = || "/work/demo".into();
    let go = |app: &mut App, text: &str| use_button(app, by_mouse, text);
    let sent = |actions: Vec<Action>, command: Command| {
        assert!(actions.contains(&Action::Send(command)), "{actions:?}");
    };

    // The project wants to run a command.
    let mut actions = go(app, " t allow these commands ");
    if by_mouse {
        assert_eq!(actions, []);
        actions = go(app, " y Yes, allow ");
    }
    let commands = vec!["setup: npm install".to_owned()];
    sent(
        actions,
        Command::Trust {
            path: path(),
            commands,
        },
    );
    let project = project(ProjectState::Active);
    event(app, Event::ProjectChanged { project });

    // The sentence names the key.
    go(app, " m and tell the planner ");
    paste(app, "Build a shop");
    let text = "Build a shop".to_owned();
    sent(
        go(app, " enter send "),
        Command::Tell {
            path: path(),
            text,
            images: Vec::new(),
        },
    );
    says(app, 1, Speaker::User, "Build a shop");

    // The planner asks.
    let asked = question(5, "Which database?", &["SQLite", "Postgres"]);
    let questions = vec![asked];
    event(app, Event::QuestionsChanged { questions });
    go(app, " o decide ");
    go(app, if by_mouse { "Postgres" } else { " 2 " });
    let actions = go(app, " enter Send ");
    let is_answer = |action: &Action| {
        matches!(action, Action::Send(Command::AnswerPlanner { question: QuestionId(5), answers, .. })
            if answers == &[Answer { options: vec![2], question: 1, ..Answer::default() }])
    };
    assert!(actions.iter().any(is_answer), "{actions:?}");
    let questions = Vec::new();
    event(app, Event::QuestionsChanged { questions });

    // It proposes a plan.
    event(app, Event::PlanChanged { plan: plan(7) });
    if app.shown_proposal().is_none() {
        go(app, " o ");
    }
    go(app, " a Accept ");
    let proposal = app.shown_proposal().unwrap().id;
    sent(
        go(app, " y Yes, accept "),
        Command::Accept {
            proposal,
            revision: 4,
        },
    );
    let mut plan = plan(7);
    plan.proposals.clear();
    plan.states[0].assignment = Some(AssignmentId(11));
    event(app, Event::PlanChanged { plan });

    // A worker works, asks and goes on.
    let id = AssignmentId(11);
    let work = |app: &mut App, state| {
        let title = "Base".into();
        let assignment = Assignment {
            group: Vec::new(),
            title,
            ..assignment(11, state)
        };
        event(app, Event::AssignmentChanged { assignment });
    };
    work(app, AssignmentState::Running);
    work(app, AssignmentState::NeedsInput);
    go(app, " o ");
    if app.form.is_none() {
        go(app, " a Answer ");
    }
    paste(app, "Because");
    let actions = go(app, " enter send ");
    let is_answer = |action: &Action| matches!(action, Action::Send(Command::Answer { assignment, .. }) if *assignment == id);
    assert!(actions.iter().any(is_answer), "{actions:?}");
    work(app, AssignmentState::Running);

    // The first review sends it back, and the second one approves.
    let review = |app: &mut App| {
        work(app, AssignmentState::InReview);
        let mut review = Review {
            assignment: id,
            ..crate::review::tests::review()
        };
        review
            .checks
            .iter_mut()
            .for_each(|check| check.passed = true);
        let commit = review.commit.clone();
        respond(app, 9, Reply::Review(Box::new(review)));
        commit
    };
    let commit = review(app);
    if app.reviewing().is_none() {
        go(app, " o ");
    }
    go(app, " r Request changes ");
    paste(app, "Add a test");
    let changes = Command::RequestChanges {
        assignment: id,
        commit,
        comment: "Add a test".into(),
    };
    sent(go(app, " enter send "), changes);
    work(app, AssignmentState::Running);
    let commit = review(app);
    go(app, " a Approve ");
    let approve = Command::Approve {
        assignment: id,
        commit,
    };
    sent(go(app, " y Yes, approve "), approve);
    work(app, AssignmentState::Done);

    // Looking around.
    go(app, " g Graph ");
    go(app, " enter details ");
    go(app, " b Board ");
    go(app, " b close board ");
    go(app, " ? help ");
    go(app, " ? All keys ");
    go(app, " esc close the help ");
    assert_eq!(go(app, " q leave "), [Action::Quit]);
}

#[test]
fn a_new_project_can_be_used_with_the_mouse_only() {
    walk(true);
}

#[test]
fn a_new_project_can_be_used_with_the_keys_only() {
    walk(false);
}

#[test]
fn everything_that_looks_like_a_button_is_one() {
    let mut count = 0;
    let mut check = |app: &App, size: (u16, u16)| {
        let rows = cells(app, size.0, size.1);
        let hits = app.hits.borrow();
        let shown = || texts(&rows).join("\n");
        for (y, row) in rows.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                let position = Position::new(x as u16, y as u16);
                let target = hits.target(position);
                let buttons = [
                    theme::TAB,
                    theme::BUTTON,
                    theme::NEEDS_YOU_BUTTON,
                    theme::FAILED_BUTTON,
                ];
                let symbol = cell.symbol();
                // In a text, the numbers of options look like keys, and choose them in the list.
                let is_key = cell.fg == theme::KEY
                    && cell.modifier.contains(Modifier::BOLD)
                    && symbol.contains(|c: char| c != ' ' && !c.is_ascii_digit());
                if buttons.contains(&cell.bg) || is_key {
                    count += 1;
                    let reacts = target.is_some() || hits.link(position).is_some();
                    assert!(
                        reacts,
                        "{symbol:?} at {position} of {size:?} in\n{}",
                        shown()
                    );
                }
                if let Some(Target::Key(_) | Target::Typed(_) | Target::Trust | Target::Reject) =
                    target
                {
                    // The edges of large buttons, and the place for messages.
                    let is_edge = ["\u{2584}", "\u{2580}"].contains(&symbol);
                    let looks = theme::BUTTONS.contains(&cell.bg)
                        || [theme::TAB, theme::RAISED].contains(&cell.bg);
                    assert!(
                        looks || is_edge,
                        "{symbol:?} at {position} of {size:?} in\n{}",
                        shown()
                    );
                }
            }
        }
    };
    let trusted = opened(ProjectState::Active, &["setup: a"]);
    for app in screens()
        .iter()
        .chain([&trusted])
        .filter(|app| app.help != Help::Complete)
    {
        for size in [SIZE, (200, 60), (80, 24), (50, 24)] {
            check(app, size);
        }
    }
    assert!(count > 1000, "no buttons were found");
}

fn background(app: &App, (x, y): (u16, u16)) -> Color {
    cells(app, SIZE.0, SIZE.1)[usize::from(y)][usize::from(x)].bg
}

#[test]
fn moving_the_mouse_highlights_what_a_click_would_press() {
    let mut app = opened(ProjectState::Active, &[]);
    app.pulse.has_shades = true;
    app.notice = Some("Something is wrong".into());
    let (x, y) = find(&app, " b Board ");
    let point = |app: &mut App, x| app.point(Position::new(x, y));
    let plain = background(&app, (x, y));
    assert!(!point(&mut app, x - 1), "there is nothing");
    assert!(point(&mut app, x));
    let bright = background(&app, (x, y));
    assert_ne!(bright, plain);
    assert_eq!(background(&app, (x + 8, y)), bright);
    assert_eq!(app.pointer.shape(), Shape::Hand);
    for column in x..x + 9 {
        assert!(!point(&mut app, column), "it is the same button");
    }
    assert!(app.notice.is_some(), "a movement is no activity");
    assert!(point(&mut app, x + 9), "it leaves the button");
    assert_eq!(background(&app, (x, y)), plain);
    assert_eq!(app.pointer.shape(), Shape::Default);

    // A key hides it, and so does a drag.
    point(&mut app, x);
    for _ in 0..3 {
        app.update(Message::Key(KeyCode::Char('?').into()));
    }
    assert_eq!(background(&app, (x, y)), plain);
    let left = MouseButton::Left;
    app.update(at((x, y), MouseEventKind::Down(left)));
    app.update(at((x + 1, y), MouseEventKind::Drag(left)));
    assert_eq!(background(&app, (x, y)), plain);
    app.update(at((x + 1, y), MouseEventKind::Up(left)));
    assert_eq!(background(&app, (x, y)), bright);

    // While a question is open, everything else means no.
    app.update(Message::Key(KeyCode::Char('S').into()));
    sized(&app, SIZE.0, SIZE.1);
    assert!(!app.point(Position::new(x, y)));
    let (x, y) = find(&app, " y Yes");
    app.point(Position::new(x, y));
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Hand);
    app.update(Message::Key(KeyCode::Char('n').into()));

    // The other shapes.
    app.update(Message::Key(KeyCode::Char('m').into()));
    let (x, y) = find(&app, " enter send ");
    app.point(Position::new(x, y - 1));
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Text);
    let border = (0..SIZE.0).map(|x| Position::new(x, 20)).find(|position| {
        let target = app.hits.borrow().target(*position);
        matches!(target, Some(Target::Border(_)))
    });
    app.point(border.unwrap());
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Resize);
}

#[test]
fn links_can_be_opened_with_the_keys() {
    let mut app = crate::app::tests::planned_work(&[AssignmentState::Done]);
    says(
        &mut app,
        1,
        Speaker::Planner,
        "See https://a.example/x and task 1",
    );
    let key = |app: &mut App, code: KeyCode| app.update(Message::Key(code.into()));
    let link = |app: &mut App| {
        sized(app, SIZE.0, SIZE.1);
        key(app, KeyCode::Char('L'))
    };
    key(&mut app, KeyCode::Char('3'));
    link(&mut app);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains(" enter open link "), "{shown}");
    let (x, y) = find(&app, "https://a");
    assert_eq!(background(&app, (x, y)), theme::SELECTED_TEXT);
    let address = crate::links::Address::new("https://a.example/x").unwrap();
    assert_eq!(key(&mut app, KeyCode::Enter), [Action::Open(address)]);
    // The next one is a task, and then it starts again.
    for verb in [
        " enter open task ",
        " enter open link ",
        " enter open task ",
    ] {
        link(&mut app);
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(shown.contains(verb), "{verb} in\n{shown}");
    }
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.selected_id().map(|task| task.0), Some(1));

    // Another key does what it always does.
    key(&mut app, KeyCode::Char('3'));
    link(&mut app);
    key(&mut app, KeyCode::Esc);
    assert!(app.linked.is_none());
    key(&mut app, KeyCode::Enter);
    assert!(app.form.is_some(), "enter writes to the planner");
    assert_eq!(app.panes.focused(), Pane::Planner);
}

#[test]
fn an_image_in_a_message_is_a_button_inside_the_text_box() {
    let (_temp, _, drafts) = crate::arrival::temporary();
    let mut app = opened(ProjectState::Active, &[]);
    let image = drafts.add(&(b"GIF89a".to_vec(), "gif"), "a.gif").unwrap();
    app.update(Message::Key(KeyCode::Char('m').into()));
    app.form.as_mut().unwrap().images.push(image);
    let (x, y) = find(&app, "[image 1: a.gif");
    app.point(Position::new(x, y));
    cells(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Hand);
    app.point(Position::new(x, y + 1));
    cells(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Text);
}
