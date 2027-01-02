use super::*;
use crate::app::tests::{
    choose, event, opened, planned_work, press, project, question, reviewing, says, working,
};
use crate::app::{Message, View};
use crate::form::Purpose;
use crate::review::Reviewing;
use crate::theme;
use crate::view::tests::{at, cells, sized};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::graph::TaskId;
use choreographer_core::project::{MergedWork, ProjectState, ReadyForMain};
use choreographer_core::protocol::{Event, Speaker};
use choreographer_core::so_far::SoFar;
use ratatui::crossterm::event::KeyCode;

const SIZE: (u16, u16) = (120, 30);
const DOWN: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const DRAG: MouseEventKind = MouseEventKind::Drag(MouseButton::Left);
const UP: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

fn screen(app: &App) -> String {
    sized(app, SIZE.0, SIZE.1)
}

/// Does something with the mouse and draws the result.
fn act(app: &mut App, kind: MouseEventKind, place: (u16, u16)) -> String {
    assert!(app.update(at(place, kind)).is_empty());
    screen(app)
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn bar(app: &App, scrolled: Scrolled) -> Bar {
    let shown = screen(app);
    let bar = app.hits.borrow().scrollbars.bar(scrolled);
    bar.unwrap_or_else(|| panic!("no bar for {scrolled:?} in\n{shown}"))
}

fn numbered(count: usize) -> String {
    let lines: Vec<_> = (1..=count).map(|line| format!("Line {line}.")).collect();
    lines.join("\n\n")
}

fn talking() -> App {
    let mut app = opened(ProjectState::Active, &[]);
    for id in 1..=60 {
        says(&mut app, id, Speaker::Planner, &format!("Line {id}."));
    }
    app
}

fn review_of(diff: String) -> App {
    let mut app = reviewing();
    let id = AssignmentId(1);
    let mut review = app.reviews[&id].review.clone();
    review.diff = diff;
    app.reviews
        .insert(id, Reviewing::new(review, "Line 1.", &[], &[]));
    app
}

fn diff(lines: &[&str]) -> String {
    let text: String = lines.iter().map(|line| format!("+{line}\n")).collect();
    format!("diff --git a/a b/a\n@@ -0,0 +1,{} @@\n{text}", lines.len())
}

fn asking(text: &str, options: &[&str]) -> App {
    let mut app = planned_work(&[AssignmentState::NeedsInput]);
    app.assignments[0].question = Some(question(7, text, options));
    press(&mut app, 'o');
    app
}

/// Every view with a scrollbar, with a text at its start and one at its end.
fn views() -> Vec<(Scrolled, App, &'static str, &'static str)> {
    let mut views = Vec::new();
    let states = [AssignmentState::Running; 40];

    let mut app = planned_work(&states);
    app.plan.graph.tasks[0].title = "The first".into();
    app.plan.graph.tasks[39].title = "The last".into();
    views.push((Scrolled::Tasks, app, "The first", "The last"));

    let mut app = planned_work(&states[..1]);
    press(&mut app, 'j');
    app.plan.graph.tasks[0].description = numbered(60);
    while app.view() != View::Instructions {
        press(&mut app, 'v');
    }
    views.push((Scrolled::Details, app, "Line 1.", "The planner writes them"));

    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    app.output.show((1..=90).map(|id| format!("Line {id}.")));
    views.push((Scrolled::Output, app, "Line 1.", "Line 90."));
    views.push((Scrolled::Conversation, talking(), "Line 1.", "Line 60."));

    let lines: Vec<_> = (1..=90).map(|line| format!("Row {line}.")).collect();
    let lines: Vec<_> = lines.iter().map(String::as_str).collect();
    let app = review_of(diff(&lines));
    views.push((Scrolled::Changes, app, "Line 1.", "Row 90."));
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    choose(&mut app, AssignmentId(1));
    app.output.show(["Something"]);
    press(&mut app, 'v');
    assert_eq!(app.view(), View::SoFar);
    let changes = SoFar {
        diff: diff(&lines),
        ..SoFar::default()
    };
    let changes = Event::SoFar {
        assignment: AssignmentId(1),
        changes: Ok(Box::new(changes)),
    };
    event(&mut app, changes);
    views.push((Scrolled::Changes, app, "Row 1.", "Row 90."));

    let mut app = crate::view::tests::planned(&[&[][..]; 30]);
    app.plan.graph.tasks[0].title = "The first".into();
    app.plan.graph.tasks[29].title = "The last".into();
    app.panes.focus(crate::panes::Pane::Details);
    views.push((Scrolled::Graph, app, "1 ", "30 "));

    let mut app = planned_work(&states);
    app.plan.graph.tasks[0].title = "The first".into();
    app.plan.graph.tasks[39].title = "The last".into();
    press(&mut app, 'b');
    let working = Scrolled::Column(Column::Working);
    views.push((working, app, "The first", "The last"));

    let mut app = opened(ProjectState::Active, &[]);
    press(&mut app, '?');
    press(&mut app, '?');
    views.push((Scrolled::Help, app, "How it works", "cancelled"));

    let commands: Vec<_> = (1..=40).map(|id| format!("Line {id}.")).collect();
    let commands: Vec<_> = commands.iter().map(String::as_str).collect();
    let app = opened(ProjectState::Active, &commands);
    views.push((Scrolled::Notices, app, "Line 1.", "Line 40."));

    let app = asking(&numbered(60), &["left", "right"]);
    views.push((Scrolled::Question, app, "Line 1.", "Line 60."));
    let options: Vec<_> = (1..=50).map(|id| format!("Option {id}.")).collect();
    let options: Vec<_> = options.iter().map(String::as_str).collect();
    let app = asking("Which one?", &options);
    views.push((Scrolled::Options, app, "Option 1.", "Option 50."));

    let mut app = planned_work(&states);
    app.plan.graph.tasks[0].title = "Find the first".into();
    app.plan.graph.tasks[39].title = "Find the last".into();
    press(&mut app, '/');
    views.push((Scrolled::Find, app, "Find the first", "Find the last"));

    let mut app = opened(ProjectState::Active, &[]);
    let work = (1..=40).map(|id| MergedWork {
        assignment: AssignmentId(id),
        task: Some(TaskId(id)),
        title: format!("Line {id}."),
    });
    let mut project = project(ProjectState::Active);
    project.ready_for_main = Some(Box::new(ReadyForMain {
        main: Some("main".into()),
        commit: "abc".into(),
        commits: 40,
        work: work.collect(),
    }));
    event(&mut app, Event::ProjectChanged { project });
    press(&mut app, 'P');
    views.push((Scrolled::Ready, app, "Line 1.", "Line 40."));

    let files = (1..=60).map(|id| format!("diff --git a/File{id}. b/File{id}.\n"));
    let mut app = review_of(files.collect());
    press(&mut app, 'f');
    views.push((Scrolled::Files, app, "File1.", "File60."));

    let mut app = opened(ProjectState::Active, &[]);
    press(&mut app, 'm');
    app.update(Message::Paste(numbered(40)));
    views.push((Scrolled::Form, app, "Line 1.", "Line 40."));
    let mut app = opened(ProjectState::Active, &[]);
    press(&mut app, 'm');
    app.update(Message::Paste(numbered(40)));
    key(&mut app, KeyCode::Esc);
    assert!(app.draft(&Purpose::Message).is_some());
    views.push((Scrolled::Draft, app, "Line 1.", "Line 40."));
    views
}

/// The cells of the bar that are the handle, and whether they are bright.
fn handle(app: &App, area: Rect) -> (Vec<u16>, bool) {
    let rows = cells(app, SIZE.0, SIZE.1);
    let mut column =
        (area.y..area.bottom()).map(|y| (y, &rows[usize::from(y)][usize::from(area.x)]));
    let is_bright = column.any(|(_, cell)| cell.symbol() == "\u{2590}" && cell.fg == theme::TEXT);
    let column = (area.y..area.bottom()).map(|y| (y, &rows[usize::from(y)][usize::from(area.x)]));
    let handle = column.filter(|(_, cell)| cell.symbol() == "\u{2590}");
    (handle.map(|(y, _)| y).collect(), is_bright)
}

#[test]
fn every_scrollbar_can_be_dragged_from_end_to_end() {
    for (scrolled, mut app, start, end) in views() {
        let area = bar(&app, scrolled).area;
        let selection = app.selection;
        let (cells, is_bright) = handle(&app, area);
        assert!(!is_bright, "{scrolled:?}");
        // At first some texts show their end.
        act(&mut app, DOWN, (area.x, cells[0]));
        assert_eq!(handle(&app, area), (cells, true), "{scrolled:?}");
        for (rows, text) in [(0, start), (SIZE.1, end), (0, start), (SIZE.1, end)] {
            // The pointer has left the column.
            let shown = act(&mut app, DRAG, (0, rows));
            assert!(shown.contains(text), "{scrolled:?}: {text} in\n{shown}");
            let area = bar(&app, scrolled).area;
            let (cells, is_bright) = handle(&app, area);
            let edge = if rows == 0 { area.y } else { area.bottom() - 1 };
            assert!(is_bright && cells.contains(&edge), "{scrolled:?}\n{shown}");
        }
        let shown = act(&mut app, UP, (2, 3));
        assert!(shown.contains(end), "{scrolled:?}: {end} in\n{shown}");
        assert!(!handle(&app, area).1, "{scrolled:?}");
        // Nothing below the pointer was pressed, and nothing was selected.
        assert_eq!(app.selection, selection, "{scrolled:?}");
        assert_eq!(app.selecting.get_mut().dragged(), None);
        assert!(app.confirming.is_none() && app.pressed.is_none());
    }
}

#[test]
fn the_wheel_scrolls_every_view() {
    for (scrolled, mut app, start, end) in views() {
        let area = bar(&app, scrolled).area;
        let place = (area.x.saturating_sub(4), area.y);
        for (kind, text) in [
            (MouseEventKind::ScrollUp, start),
            (MouseEventKind::ScrollDown, end),
        ] {
            let mut shown = screen(&app);
            for _ in 0..200 {
                if shown.contains(text) {
                    break;
                }
                app.update(at(place, kind));
                shown = screen(&app);
            }
            assert!(shown.contains(text), "{scrolled:?}: {text} in\n{shown}");
        }
    }
}

#[test]
fn a_click_beside_the_handle_moves_it_there_and_a_drag_goes_on() {
    for (scrolled, mut app, _, end) in views() {
        let Bar { area, handle, .. } = bar(&app, scrolled);
        if usize::from(area.height) < handle.1 + 4 {
            continue;
        }
        let place = (area.x, area.y + area.height / 2);
        act(&mut app, DOWN, place);
        let area = bar(&app, scrolled).area;
        assert!(handle_at(&app, area, place.1), "{scrolled:?}");
        // The same cell stays below the pointer.
        let before = self::handle(&app, area).0;
        act(&mut app, DRAG, (place.0, place.1 + 1));
        let after = self::handle(&app, area).0;
        assert_eq!(after[0], before[0] + 1, "{scrolled:?}");
        let shown = act(&mut app, DRAG, (place.0, SIZE.1));
        assert!(shown.contains(end), "{scrolled:?}: {end} in\n{shown}");
        act(&mut app, UP, place);
    }
}

fn handle_at(app: &App, area: Rect, y: u16) -> bool {
    handle(app, area).0.contains(&y)
}

#[test]
fn new_messages_do_not_move_a_text_whose_handle_is_held() {
    let mut app = talking();
    let area = bar(&app, Scrolled::Conversation).area;
    let middle = (area.x, area.y + area.height / 2);
    act(&mut app, DOWN, middle);
    let first = |app: &App| {
        let shown = screen(app);
        let line = shown.lines().find(|line| line.contains("Line "));
        line.map(|line| line[line.find("Line ").unwrap()..][..8].to_owned())
    };
    let before = (first(&app), handle(&app, area));
    says(&mut app, 61, Speaker::Planner, &numbered(30));
    assert_eq!((first(&app), handle(&app, area)), before);

    // Also at the end, until the button is released there.
    let shown = act(&mut app, DRAG, (area.x, SIZE.1));
    assert!(shown.contains("Line 30."), "{shown}");
    says(&mut app, 62, Speaker::Planner, "Something new.");
    assert!(!screen(&app).contains("Something new."));
    let shown = act(&mut app, UP, (area.x, SIZE.1 - 1));
    assert!(shown.contains("Something new."), "{shown}");
    says(&mut app, 63, Speaker::Planner, "It follows again.");
    assert!(screen(&app).contains("It follows again."));
}

#[test]
fn a_text_that_was_dragged_over_quickly_is_not_read() {
    let commands: Vec<_> = (1..=40).map(|id| format!("Line {id}.")).collect();
    let commands: Vec<_> = commands.iter().map(String::as_str).collect();
    let mut app = opened(ProjectState::Active, &commands);
    let area = bar(&app, Scrolled::Notices).area;
    act(&mut app, DOWN, (area.x, area.y));
    let shown = act(&mut app, DRAG, (area.x, SIZE.1));
    assert!(shown.contains("Line 40.") && shown.contains(" t read more "));
    act(&mut app, UP, (area.x, SIZE.1));
    let text = app.notice_text();
    assert!(!app.notices.is_complete(&text));
    assert_eq!(press(&mut app, 't'), []);
}

#[test]
fn a_long_line_and_a_long_comment_can_be_read_to_their_ends() {
    let words = |name: &str| {
        let words: Vec<_> = (1..=400).map(|word| format!("{name}{word}.")).collect();
        words.join(" ")
    };
    let (line, comment) = (words("word"), words("note"));
    let mut app = review_of(diff(&["before", &line, "between", "commented", "after"]));
    let id = AssignmentId(1);
    let reviewing = app.reviews.get_mut(&id).unwrap();
    let mut rows = reviewing.rows.iter();
    let row = rows.position(|row| row.text == "commented").unwrap();
    reviewing.comments.insert(row, comment);
    let area = bar(&app, Scrolled::Changes).area;
    let inside = (area.x - 5, area.y + 2);
    let all = |name: &str| {
        (1..=400)
            .map(|word| format!("{name}{word}."))
            .collect::<Vec<_>>()
    };
    let mut wanted = all("word");
    wanted.extend(all("note"));
    wanted.extend(["before", "between", "commented", "after"].map(String::from));

    let forward: [&dyn Fn(&mut App); 3] = [
        &|app| key(app, KeyCode::Down),
        &|app| key(app, KeyCode::PageDown),
        &|app| drop(app.update(at(inside, MouseEventKind::ScrollDown))),
    ];
    let back: [&dyn Fn(&mut App); 2] = [&|app| key(app, KeyCode::PageUp), &|app| {
        drop(app.update(at(inside, MouseEventKind::ScrollUp)))
    }];
    let moves = forward.map(|go| (true, go)).into_iter();
    for (is_forward, go) in moves.chain(back.map(|go| (false, go))) {
        let reviewing = app.reviews.get_mut(&id).unwrap();
        reviewing.show_row(if is_forward { 0 } else { END });
        let mut left = wanted.clone();
        for _ in 0..400 {
            let shown = screen(&app);
            left.retain(|text| !shown.contains(text.as_str()));
            if left.is_empty() {
                break;
            }
            go(&mut app);
        }
        assert!(left.is_empty(), "forward {is_forward}: {left:?}");
    }

    // The wheel sideways stays in the line, and a mark says that it goes on.
    let reviewing = app.reviews.get_mut(&id).unwrap();
    reviewing.show_row(0);
    let shown = screen(&app);
    assert!(
        shown.contains("\u{2193}   ") && !shown.contains("word400."),
        "{shown}"
    );
    let turn = |app: &mut App, kind, end: &str| {
        for _ in 0..200 {
            app.update(at(inside, kind));
            if screen(app).contains(end) {
                break;
            }
        }
    };
    turn(&mut app, MouseEventKind::ScrollRight, "word400.");
    // Nothing moves any more at the end of the line.
    for _ in 0..10 {
        app.update(at(inside, MouseEventKind::ScrollRight));
        screen(&app);
    }
    let shown = screen(&app);
    assert!(
        shown.contains("word400.") && !shown.contains("between"),
        "{shown}"
    );
    assert!(shown.contains("\u{2191}   "), "{shown}");
    turn(&mut app, MouseEventKind::ScrollLeft, "word1.");
    assert!(screen(&app).contains("word1."));
}
