use super::*;
use crate::app::help::Help;
use crate::app::tests::press;
use crate::app::{App, Message, Selection, View};
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::view::tests::{cells, click, click_at, click_text, planned, sized};
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

const SIZE: (u16, u16) = (160, 50);

/// Four tasks after each other, in a terminal that can show pictures.
fn graph() -> App {
    let mut app = planned(&[&[], &[1], &[2], &[3]]);
    app.picture.support();
    app.panes.focus(Pane::Details);
    app
}

fn draw(app: &App) -> (String, Option<Job>) {
    sized(app, SIZE.0, SIZE.1);
    app.picture.settle("")
}

/// Sends everything that waits. Returns it.
fn send(app: &App) -> String {
    std::iter::from_fn(|| app.picture.send()).collect()
}

/// Draws until nothing changes any more. Returns what the terminal got.
fn settle(app: &App) -> String {
    let mut written = String::new();
    loop {
        written.push_str(&send(app));
        let (commands, job) = draw(app);
        written.push_str(&commands);
        match job {
            Some(job) => app.picture.drawn(job.run().unwrap()),
            None if app.picture.idle().is_none() => return written,
            None => {}
        }
    }
}

fn has_picture(app: &App) -> bool {
    let cells = cells(app, SIZE.0, SIZE.1);
    let mut cells = cells.iter().flatten();
    cells.any(|cell| graphics::is_placeholder(cell.symbol()))
}

/// A cell of the picture in which a click selects this task.
fn place(app: &App, task: i64) -> (u16, u16) {
    let cells = cells(app, SIZE.0, SIZE.1);
    let hits = app.hits.borrow();
    let mut all = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let is_there = |(x, y): &(u16, u16)| {
        let cell = &cells[usize::from(*y)][usize::from(*x)];
        let wanted = Target::Select(Selection::Task(TaskId(task)));
        graphics::is_placeholder(cell.symbol()) && hits.target((*x, *y).into()) == Some(wanted)
    };
    all.find(is_there).expect("the task is in the picture")
}

/// A cell in the middle of this task.
fn middle(app: &App, task: i64) -> (u16, u16) {
    let picture = picture(app);
    let targets = picture.targets.iter();
    let rows: Vec<_> = targets.filter(|(_, id)| id.0 == task).collect();
    let row = rows[rows.len() / 2].0;
    let (left, top) = corner(app);
    (left + row.x + row.width / 2, top + row.y)
}

fn shown(app: &App) -> Option<u8> {
    let state = app.picture.state.borrow();
    state.shown.as_ref().map(|(number, _)| *number)
}

#[test]
fn the_graph_is_a_picture_and_s_switches() {
    let mut app = graph();
    assert!(!has_picture(&app), "the text stays until it is ready");
    settle(&app);
    assert!(has_picture(&app));
    click(&mut app, "s Show as text");
    assert!(!has_picture(&app));
    assert!(sized(&app, SIZE.0, SIZE.1).contains("\u{256d}"));
    press(&mut app, 's');
    settle(&app);
    assert!(has_picture(&app));
    // The key belongs to the pane with the focus.
    app.panes.focus(Pane::Planner);
    press(&mut app, 's');
    assert!(app.shows_picture());
}

#[test]
fn nothing_changes_without_support() {
    let mut app = planned(&[&[], &[1]]);
    let before = sized(&app, SIZE.0, SIZE.1);
    assert!(!before.contains("Show as"), "{before}");
    press(&mut app, 's');
    assert_eq!(sized(&app, SIZE.0, SIZE.1), before);
    let (commands, job) = app.picture.settle("");
    assert!(commands.is_empty() && job.is_none());
    assert_eq!(app.picture.send(), None);
    assert_eq!(app.previews.used().end(), "");
}

#[test]
fn clicks_and_arrows_work_as_in_the_text() {
    let mut app = graph();
    settle(&app);
    let task = |id| Selection::Task(TaskId(id));
    let (x, y) = place(&app, 3);
    click_at(&mut app, x, y);
    assert_eq!(app.selection, Some(task(3)));
    assert_eq!(app.view(), View::Graph);
    settle(&app);
    app.update(crate::app::Message::Key(KeyCode::Left.into()));
    assert_eq!(app.selection, Some(task(2)));
    settle(&app);
    let (x, y) = place(&app, 2);
    click_at(&mut app, x, y);
    assert_ne!(app.view(), View::Graph, "the second click opens it");
}

#[test]
fn only_visible_changes_make_a_new_picture_and_older_ones_never_replace_it() {
    let mut app = graph();
    settle(&app);
    let before = shown(&app);
    assert!(draw(&app).1.is_none());
    app.selection = Some(Selection::Task(TaskId(2)));
    let older = draw(&app).1.unwrap();
    app.selection = Some(Selection::Task(TaskId(3)));
    let newer = draw(&app).1.unwrap();
    let expected = newer.picture.clone();
    app.picture.drawn(newer.run().unwrap());
    app.picture.drawn(older.run().unwrap());
    assert_eq!(shown(&app), before, "it stays until the next one is there");
    let sent = send(&app);
    assert!(!sent.contains("a=d"), "it is still visible");
    let (commands, job) = draw(&app);
    assert_eq!(commands, graphics::remove(before.unwrap()));
    assert!(job.is_none());
    let state = app.picture.state.borrow();
    assert!(Arc::ptr_eq(&state.shown.as_ref().unwrap().1, &expected));
}

#[test]
fn a_picture_that_is_wanted_again_replaces_one_that_is_still_drawn() {
    let mut app = graph();
    app.selection = Some(Selection::Task(TaskId(1)));
    settle(&app);
    let before = shown(&app);
    app.selection = Some(Selection::Task(TaskId(2)));
    let other = draw(&app).1.unwrap();
    app.selection = Some(Selection::Task(TaskId(1)));
    assert!(draw(&app).1.is_none(), "it is there already");
    app.picture.drawn(other.run().unwrap());
    assert_eq!(app.picture.send(), None);
    assert_eq!(shown(&app), before);
}

#[test]
fn it_is_removed_when_the_graph_is_not_visible() {
    let mut app = graph();
    settle(&app);
    for cover in [true, false] {
        match cover {
            true => app.help = Help::Complete,
            false => press(&mut app, 'g').truncate(0),
        }
        let number = shown(&app).unwrap();
        assert_eq!(draw(&app).0, graphics::remove(number));
        assert_eq!(shown(&app), None);
        match cover {
            true => app.help = Help::default(),
            false => press(&mut app, 'g').truncate(0),
        }
        // Nothing has changed, so it is sent without being drawn again.
        assert!(draw(&app).1.is_none());
        assert!(send(&app).contains("a=T"));
        assert!(has_picture(&app));
    }
    // The user's own editor has removed everything.
    let end = app.previews.used().end();
    assert!(end.contains(&graphics::remove(shown(&app).unwrap())));
    app.picture.lost();
    assert!(!has_picture(&app));
    assert!(settle(&app).contains("a=T"));
    assert!(has_picture(&app));
}

#[test]
fn other_pictures_wait_until_the_last_piece_is_sent() {
    let app = graph();
    let job = draw(&app).1.unwrap();
    app.picture.drawn(Drawn {
        number: job.number,
        picture: job.picture,
        data: "A".repeat(300_000),
    });
    let first = app.picture.send().unwrap();
    assert!(first.contains("o=z") && !first.contains("m=0"));
    // Ghostty would take the next picture for the rest of this one.
    assert!(app.previews.used().end().contains("\x1b_Gq=2,m=0;"));
    let other = graphics::remove(9);
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.picture.settle(&other).0, "");
    let rest = send(&app);
    assert!(rest.ends_with(&other) && rest.contains("m=0;"));
    assert!(!app.previews.used().end().contains("\x1b_Gq=2,m=0;"));
    assert!(has_picture(&app));
}

fn mouse(app: &mut App, kind: MouseEventKind, (column, row): (u16, u16)) {
    app.update(Message::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }));
}

/// What the terminal has now.
fn picture(app: &App) -> Arc<Picture> {
    let state = app.picture.state.borrow();
    state.shown.as_ref().unwrap().1.clone()
}

/// The first cell of the graph.
fn corner(app: &App) -> (u16, u16) {
    let hits = app.hits.borrow();
    let mut all = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let first = all.find(|place| hits.area((*place).into()) == Some(Area::Graph));
    first.unwrap()
}

/// The place in the arrangement that is visible at a cell of the screen.
fn below(app: &App, (column, row): (u16, u16)) -> (f64, f64) {
    let (left, top) = corner(app);
    let part = picture(app).part;
    let unit = part.unit();
    (
        ((f64::from(column - left) + 0.5) * part.cell.0 - part.left) / unit.0,
        ((f64::from(row - top) + 0.5) * part.cell.1 - part.top) / unit.1,
    )
}

fn scale(app: &App) -> f64 {
    picture(app).part.scale
}

#[test]
fn the_wheel_zooms_to_the_pointer_within_limits() {
    let mut app = graph();
    settle(&app);
    let whole = scale(&app);
    let pointer = middle(&app, 3);
    let before = below(&app, pointer);
    for _ in 0..4 {
        mouse(&mut app, MouseEventKind::ScrollUp, pointer);
    }
    settle(&app);
    let after = below(&app, pointer);
    assert!(scale(&app) > whole * 1.4);
    assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
    // What is far outside never reaches the painter.
    for _ in 0..50 {
        mouse(&mut app, MouseEventKind::ScrollUp, pointer);
    }
    settle(&app);
    assert!((scale(&app) - 2.0).abs() < 0.01);
    assert!(picture(&app).scene.cards.len() < 4);
    click_at(&mut app, pointer.0, pointer.1);
    assert_eq!(app.selection, Some(Selection::Task(TaskId(3))));
    for _ in 0..50 {
        mouse(&mut app, MouseEventKind::ScrollDown, pointer);
    }
    assert!(!app.graph_view.is_zoomed());
    settle(&app);
    assert_eq!(picture(&app).scene.cards.len(), 4);
}

#[test]
fn dragging_moves_the_picture_at_once_and_never_out_of_sight() {
    let mut app = graph();
    settle(&app);
    let start = middle(&app, 2);
    for _ in 0..8 {
        mouse(&mut app, MouseEventKind::ScrollUp, start);
    }
    settle(&app);
    let held = below(&app, start);
    let button = MouseButton::Left;
    let end = (start.0 + 7, start.1 + 1);
    mouse(&mut app, MouseEventKind::Down(button), start);
    mouse(&mut app, MouseEventKind::Drag(button), end);
    // The next picture is not ready, and clicks already follow the one that is visible.
    let job = draw(&app).1.unwrap();
    let target = app.hits.borrow().target(end.into());
    assert_eq!(target, Some(Target::Select(Selection::Task(TaskId(2)))));
    mouse(&mut app, MouseEventKind::Up(button), end);
    assert_eq!(app.selection, None, "this was no click");
    app.picture.drawn(job.run().unwrap());
    settle(&app);
    let now = below(&app, end);
    assert!((held.0 - now.0).abs() < 0.01 && (held.1 - now.1).abs() < 0.01);
    for (x, y) in [(-500, 0), (0, 500), (500, 0), (0, -500)] {
        app.graph_view.pan(x, y);
        settle(&app);
        let scene = &picture(&app).scene;
        assert!(!scene.cards.is_empty() || !scene.ways.is_empty());
    }
}

#[test]
fn the_keys_zoom_only_the_picture_and_a_selected_task_is_shown() {
    let mut app = graph();
    settle(&app);
    let widths = app.panes.layout();
    for _ in 0..4 {
        press(&mut app, '+');
    }
    settle(&app);
    assert_eq!(app.panes.layout(), widths);
    let zoomed = scale(&app);
    for (key, task) in [(KeyCode::Left, 1), (KeyCode::Right, 2), (KeyCode::Right, 3)] {
        app.update(Message::Key(key.into()));
        settle(&app);
        assert_eq!(app.selection, Some(Selection::Task(TaskId(task))));
        place(&app, task);
        assert!((scale(&app) - zoomed).abs() < 1e-9);
    }
    // The place is kept while the graph is closed.
    app.graph_view.pan(-60, 0);
    settle(&app);
    let before = picture(&app).part;
    press(&mut app, 'g');
    draw(&app);
    press(&mut app, 'g');
    settle(&app);
    assert_eq!(picture(&app).part, before);
    // There is room for the names of the buttons.
    press(&mut app, 'f');
    click_text(&mut app, SIZE, "= Show all");
    press(&mut app, 'f');
    assert!(!app.graph_view.is_zoomed());
    press(&mut app, '+');
    press(&mut app, '-');
    assert!(!app.graph_view.is_zoomed());
    // Elsewhere, the keys are about the panes.
    app.panes.focus(Pane::Planner);
    press(&mut app, '+');
    assert_ne!(app.panes.layout(), widths);
    app.panes.focus(Pane::Details);
    press(&mut app, '=');
    assert_ne!(app.panes.layout(), widths);
    press(&mut app, 's');
    press(&mut app, '=');
    assert_eq!(app.panes.layout(), widths);
    press(&mut app, '+');
    assert_ne!(app.panes.layout(), widths);
}

#[test]
fn a_changed_plan_leaves_the_selected_task_where_it_was() {
    let mut app = graph();
    app.selection = Some(Selection::Task(TaskId(4)));
    for state in &mut app.plan.states[..2] {
        state.progress = choreographer_core::graph::Progress::Satisfied;
    }
    settle(&app);
    for _ in 0..5 {
        press(&mut app, '+');
    }
    settle(&app);
    let place_of = |app: &App| {
        let picture = picture(app);
        let node = *picture.layout.node(TaskId(4)).unwrap();
        (node.x, picture.part.frame(&node))
    };
    let (x, before) = place_of(&app);
    press(&mut app, 'd');
    settle(&app);
    let (now, after) = place_of(&app);
    assert_ne!(x, now);
    assert!((before.left - after.left).abs() < 0.01 && (before.top - after.top).abs() < 0.01);
}

#[test]
fn the_full_window_keeps_the_zoom_and_the_middle() {
    let mut app = graph();
    settle(&app);
    let whole = scale(&app);
    press(&mut app, 'f');
    settle(&app);
    assert!(scale(&app) > whole, "everything is shown at the new size");
    press(&mut app, 'f');
    for _ in 0..5 {
        press(&mut app, '+');
    }
    app.graph_view.pan(9, 0);
    settle(&app);
    let before = app.graph_view.place();
    press(&mut app, 'f');
    settle(&app);
    assert!(app.graph_view.is_zoomed());
    assert_eq!(app.graph_view.place(), before);
}

#[test]
fn narrow_panes_keep_the_other_buttons() {
    let mut app = graph();
    app.plan.states[0].progress = choreographer_core::graph::Progress::Satisfied;
    let shown = sized(&app, 40, 40);
    let texts = ["d Show 1 finished", "s Show as text"];
    assert!(texts.iter().all(|text| shown.contains(text)), "{shown}");
    assert!(!shown.contains("Zoom") && !shown.contains("Fill window"));
}
