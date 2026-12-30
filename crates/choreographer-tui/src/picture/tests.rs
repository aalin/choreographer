use super::*;
use crate::app::help::Help;
use crate::app::tests::press;
use crate::app::{App, Selection, View};
use crate::mouse::Target;
use crate::panes::Pane;
use crate::view::tests::{cells, click, click_at, planned, sized};
use ratatui::crossterm::event::KeyCode;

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
