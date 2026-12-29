//! Tests of the whole movement. They set the time, so nothing waits.

use super::*;
use crate::animation::Animations;
use crate::app::Message;
use crate::app::tests::press;
use crate::board::tests::{hold, planned, work};
use crate::mouse::{Area, Target};
use crate::view::board::EDGE;
use crate::view::tests::{at, cells, click_at};
use choreographer_core::assignment::AssignmentState::{InReview, Running};
use choreographer_core::graph::TaskId;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
use std::time::{Duration, Instant};

const WIDE: (u16, u16) = (200, 40);
/// When a card has arrived, and when its highlight is over.
const ARRIVED: u64 = 250;
const END: u64 = 650;
const CAUTION: u64 = 400;

/// The open board at a time that only the test changes.
struct Stage {
    app: App,
    size: (u16, u16),
    start: Instant,
    now: u64,
}

impl Stage {
    fn new(mut app: App, size: (u16, u16)) -> Self {
        app.animations = Animations::new(true);
        app.pulse.has_shades = true;
        app.caution = Duration::from_millis(CAUTION);
        press(&mut app, 'b');
        let start = Instant::now();
        let mut stage = Self {
            app,
            size,
            start,
            now: 0,
        };
        stage.after(0);
        stage
    }

    /// So many tasks that can start.
    fn with(count: usize, size: (u16, u16)) -> Self {
        Self::new(planned(&vec![&[][..]; count]), size)
    }

    /// Draws a frame after this many milliseconds.
    fn after(&mut self, milliseconds: u64) -> Vec<Vec<Cell>> {
        self.now += milliseconds;
        let now = self.start + Duration::from_millis(self.now);
        self.app.animations.set_time(now);
        cells(&self.app, self.size.0, self.size.1)
    }

    /// Where the first line of a card is, and its background.
    fn find(&mut self, task: i64) -> Option<(u16, u16, theme::Color)> {
        // A narrow card has the rest of the title in the next line.
        let title: Vec<_> = format!(" {task} Task ").chars().map(String::from).collect();
        let rows = self.after(0);
        // The rows at the top mention tasks, too.
        let first = usize::from(self.top());
        (first..).zip(&rows[first..]).find_map(|(y, row)| {
            let is_title = |part: &[Cell]| part.iter().zip(&title).all(|(c, t)| c.symbol() == t);
            let x = row.windows(title.len()).position(is_title)?;
            // A badge can be in front of the title, so the edge of the card counts.
            let edge = row[..x].iter().rposition(|cell| cell.symbol() == EDGE)?;
            Some((edge as u16, y as u16, row[x].bg))
        })
    }

    fn top(&self) -> u16 {
        let hits = self.app.hits.borrow();
        let is_board = |y: &u16| matches!(hits.area((1, *y).into()), Some(Area::Column(_)));
        (0..self.size.1).find(is_board).unwrap_or(0)
    }

    fn place(&mut self, task: i64) -> Option<(u16, u16)> {
        self.find(task).map(|(x, y, _)| (x, y))
    }

    /// Which tasks move, without what is only highlighted or appears.
    fn moving(&self) -> Vec<(i64, Kind)> {
        let now = self.app.animations.now().unwrap();
        let glides = self.app.glides.all().into_iter();
        let glides = glides.filter(|glide| glide.is_moving(now));
        glides
            .map(|glide| (number(glide.selection), glide.kind))
            .collect()
    }

    fn is_idle(&self) -> bool {
        self.app.glides.all().is_empty()
    }
}

fn number(selection: Selection) -> i64 {
    match selection {
        Selection::Task(task) => task.0,
        Selection::Work(work) => -work.0,
    }
}

#[test]
fn a_card_glides_to_another_column_and_the_others_close_the_gap() {
    let mut stage = Stage::with(4, WIDE);
    let (old, below) = (stage.place(2).unwrap(), stage.place(3).unwrap());
    hold(&mut stage.app, 2, "");
    // The empty column gets wider, so the others start beside their old places at once.
    assert_eq!(stage.place(2), Some(old));
    assert_eq!(stage.place(3).unwrap().1, below.1);
    assert_eq!(stage.moving().len(), 3, "2 moves, 3 and 4 follow");
    let moved = [(2, Kind::Moved)];
    assert!(stage.moving().contains(&moved[0]));

    stage.after(80);
    let (x, _, color) = stage.find(2).unwrap();
    assert_eq!(color, theme::LIFTED);
    let half = stage.place(3).unwrap().1;
    stage.after(ARRIVED - 80);
    let (new, y, color) = stage.find(2).unwrap();
    assert!(new < x && x < old.0, "{new} {x} {old:?}");
    assert_eq!(color, theme::LIFTED, "the highlight begins");
    let last = stage.place(3).unwrap().1;
    assert_eq!(last, old.1);
    assert!((last..below.1).contains(&half));
    assert_eq!(stage.moving(), []);

    stage.after(END - ARRIVED);
    assert_eq!(stage.find(2), Some((new, y, theme::RAISED)));
    assert!(stage.is_idle());
    let now = stage.app.animations.now().unwrap();
    assert_eq!(stage.app.animations.idle(now), None);
}

#[test]
fn a_change_on_the_way_goes_on_from_the_present_place() {
    let mut stage = Stage::with(3, WIDE);
    hold(&mut stage.app, 2, "");
    stage.after(0);
    stage.after(60);
    let before = stage.place(2).unwrap();
    work(&mut stage.app, 2, Running);
    // The sizes of the columns change, but not the place of the card.
    assert_eq!(stage.place(2), Some(before));
    assert!(stage.moving().contains(&(2, Kind::Moved)));
    stage.after(END);
    assert!(stage.is_idle());
    assert!(stage.place(2).unwrap().0 > before.0);
}

#[test]
fn a_card_disappears_at_the_edge_of_a_column_that_does_not_show_it() {
    // One column is closed, one is full, and one is beyond the edge of the screen.
    let closed = |stage: &mut Stage| hold(&mut stage.app, 1, "");
    let full = |stage: &mut Stage| work(&mut stage.app, 14, InReview);
    // The oldest work is at the top there, so this one is below the visible part.
    type Change = fn(&mut Stage);
    let cases: [((u16, u16), i64, Change); 3] = [
        ((112, 40), 1, closed),
        ((80, 24), 14, full),
        ((50, 24), 14, full),
    ];
    for (size, task, change) in cases {
        let mut app = planned(&[&[][..]; 40]);
        // The columns that the card goes to.
        for other in 20..30 {
            hold(&mut app, other, "");
        }
        for other in 2..13 {
            work(&mut app, other, InReview);
        }
        app.selection = Some(Selection::Task(TaskId(15)));
        let mut stage = Stage::new(app, size);
        let old = stage.place(task).unwrap_or_else(|| panic!("{size:?}"));
        change(&mut stage);
        assert_eq!(stage.place(task), Some(old), "{size:?}");
        stage.after(60);
        assert!(stage.moving().contains(&(task, Kind::Moved)), "{size:?}");
        stage.after(ARRIVED - 60);
        let is_gone = stage
            .app
            .glides
            .all()
            .iter()
            .all(|one| number(one.selection) != task);
        assert!(is_gone, "without a highlight, {size:?}");
    }
}

#[test]
fn keys_and_clicks_mean_the_new_places() {
    let new = || {
        let mut stage = Stage::with(4, WIDE);
        let places = [1, 2, 3].map(|task| stage.place(task).unwrap());
        hold(&mut stage.app, 2, "");
        stage.after(0);
        (stage, places)
    };
    let selected = |stage: &Stage| stage.app.selected_id().map(|task| task.0);
    // The keys do not wait.
    let (mut stage, _) = new();
    stage.app.update(Message::Key(KeyCode::Down.into()));
    let first = selected(&stage);
    stage.app.update(Message::Key(KeyCode::Down.into()));
    assert_ne!(selected(&stage), first);

    // A card that has not moved can be clicked.
    let (mut stage, _) = new();
    let place = stage.place(1).unwrap();
    click_at(&mut stage.app, place.0, place.1);
    assert_eq!(selected(&stage), Some(1));

    // One that moves cannot, and neither can the one that belongs there.
    let (mut stage, [_, second, _]) = new();
    for time in [0, 40, 100, ARRIVED, CAUTION - 1] {
        stage.after(time.saturating_sub(stage.now));
        for task in [2, 3] {
            if let Some(place) = stage.place(task).filter(|_| time < ARRIVED) {
                click_at(&mut stage.app, place.0, place.1);
                assert_eq!(selected(&stage), None, "{task} after {time}");
            }
        }
        let place = stage.place(4).unwrap();
        // Where 2 was, 3 is now.
        click_at(&mut stage.app, place.0, second.1);
        assert_eq!(selected(&stage), None, "after {time}");
    }
    stage.after(END);
    let place = stage.place(3).unwrap();
    assert_eq!(place.1, second.1);
    click_at(&mut stage.app, place.0, place.1);
    assert_eq!(selected(&stage), Some(3));

    // Where nothing was before, a click cannot be meant for anything else.
    let (mut stage, _) = new();
    stage.after(120);
    let target = Target::Select(Selection::Task(TaskId(2)));
    let screen = Rect::new(0, 0, WIDE.0, WIDE.1);
    let free = screen.positions().find(|place| {
        let hits = stage.app.hits.borrow();
        hits.target(*place) == Some(target) && !hits.has_slid(*place, stage.app.animations.now())
    });
    let free = free.unwrap();
    click_at(&mut stage.app, free.x, free.y);
    assert_eq!(selected(&stage), Some(2));
}

/// The card below the pointer is dropped below the next one.
fn drop_first(stage: &mut Stage) {
    let ((x, from), (_, to)) = (stage.place(1).unwrap(), stage.place(2).unwrap());
    let button = MouseButton::Left;
    for (kind, y) in [
        (MouseEventKind::Down(button), from),
        (MouseEventKind::Drag(button), to + 1),
        (MouseEventKind::Up(button), to + 1),
    ] {
        stage.app.update(at((x, y), kind));
        stage.after(0);
    }
}

#[test]
fn only_a_new_order_moves_cards() {
    type Change = fn(&mut Stage);
    let none: &[i64] = &[];
    let cases: [(&str, Change, &[i64]); 10] = [
        ("nothing", |_| {}, none),
        (
            "another size",
            |stage| {
                stage.size = (180, 38);
                hold(&mut stage.app, 2, "");
            },
            none,
        ),
        (
            "scrolling",
            |stage| stage.app.board.scroll(Column::Next, 3),
            none,
        ),
        (
            "a selection",
            |stage| {
                press(&mut stage.app, 'j');
                press(&mut stage.app, 'j');
            },
            none,
        ),
        (
            "opening the board",
            |stage| {
                press(&mut stage.app, 'b');
                hold(&mut stage.app, 2, "");
                stage.after(0);
                press(&mut stage.app, 'b');
            },
            none,
        ),
        (
            "a new connection",
            |stage| {
                hold(&mut stage.app, 2, "");
                stage.app.glides.stop();
            },
            none,
        ),
        (
            "many cards",
            |stage| (1..7).for_each(|task| hold(&mut stage.app, task, "")),
            none,
        ),
        (
            "no animations",
            |stage| {
                stage.app.animations = Animations::new(false);
                hold(&mut stage.app, 2, "");
                stage.after(0);
                stage.app.animations = Animations::new(true);
            },
            none,
        ),
        ("a dropped card", drop_first, &[2]),
        (
            "a card moved with the keys",
            |stage| {
                stage.app.selection = Some(Selection::Task(TaskId(1)));
                let key = KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT);
                stage.app.update(Message::Key(key));
            },
            &[1, 2],
        ),
    ];
    for (name, change, expected) in cases {
        let mut stage = Stage::with(20, WIDE);
        change(&mut stage);
        stage.after(0);
        let mut moving: Vec<_> = stage.moving().into_iter().map(|(task, _)| task).collect();
        moving.sort_unstable();
        assert_eq!(moving, expected, "{name}");
        if name.contains("keys") {
            assert!(
                stage.moving().contains(&(1, Kind::Moved)),
                "not the other one"
            );
        }
    }
}

#[test]
fn a_new_card_appears_softly_if_the_terminal_has_shades() {
    for has_shades in [true, false] {
        let mut stage = Stage::with(2, WIDE);
        stage.app.pulse.has_shades = has_shades;
        let mut plan = planned(&[&[][..]; 3]).plan;
        plan.revision += 1;
        crate::app::tests::event(
            &mut stage.app,
            choreographer_core::protocol::Event::PlanChanged { plan },
        );
        let (x, y, color) = stage.find(3).unwrap();
        assert_eq!(color == theme::RAISED, !has_shades);
        stage.after(ARRIVED);
        assert_eq!(stage.find(3), Some((x, y, theme::RAISED)));
        assert!(stage.is_idle());

        // Without shades, a card still moves, and its highlight has one strength.
        hold(&mut stage.app, 3, "");
        assert_eq!(stage.place(3), Some((x, y)));
        stage.after(ARRIVED + 200);
        assert_eq!(stage.find(3).unwrap().2 == theme::LIFTED, !has_shades);
        stage.after(END);
        assert!(stage.is_idle());
    }
}
