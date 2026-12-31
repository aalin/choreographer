//! The board: how much space each column gets, and how the user moves around. Which card belongs
//! where is in the core. Nothing here draws.

use crate::app::Selection;
pub use choreographer_core::board::{Card, Cards, Column};
use std::cell::Cell;

/// The space between two columns.
pub const GAP: u16 = 1;
/// The width of a column without cards, and of one that shows only its title.
const EMPTY: u16 = 15;
const CLOSED: u16 = 12;
/// Columns are closed if the others would be narrower than this. No column is wider than the
/// other number, because long lines are hard to read.
const NARROW: u16 = 28;
const WIDE: u16 = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Cards,
    /// There are no cards, so a few words are enough.
    Empty,
    /// Only the title. It can be opened.
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub column: Column,
    pub shape: Shape,
    pub width: u16,
}

/// The columns that fit next to each other. `kept` is always one of them, and open.
pub fn places(width: u16, counts: [usize; 5], kept: Column) -> Vec<Place> {
    let columns = match width {
        0..60 => &Column::ALL[kept as usize..=kept as usize],
        // Three neighbors. Those that matter most are in the middle.
        60..110 => {
            let first = match kept {
                Column::OnHold => 0,
                Column::Next | Column::Working | Column::NeedsYou => 1,
                Column::Done => 2,
            };
            &Column::ALL[first..first + 3]
        }
        _ => &Column::ALL[..],
    };
    let mut places: Vec<_> = columns
        .iter()
        .map(|&column| Place {
            column,
            shape: match counts[column as usize] {
                0 => Shape::Empty,
                _ => Shape::Cards,
            },
            width: 0,
        })
        .collect();
    let gaps = (places.len() as u16 - 1) * GAP;
    let width = width.saturating_sub(gaps);
    if places.len() == Column::ALL.len() {
        // Nothing happens to what is on hold, so it goes first.
        for column in [Column::OnHold, Column::Done] {
            let (room, count) = room(width, &places);
            let place = &mut places[column as usize];
            if room < NARROW * count && place.shape == Shape::Cards && column != kept {
                place.shape = Shape::Closed;
            }
        }
    }

    let (mut room, count) = room(width, &places);
    if count == 0 {
        let count = places.len() as u16;
        for (index, place) in places.iter_mut().enumerate() {
            place.width = width / count + u16::from((index as u16) < width % count);
        }
        return places;
    }
    let least = NARROW.min(room / count);
    room -= least * count;
    // Work that goes on and what needs the user say the most.
    let weight = |column| match column {
        Column::Working | Column::NeedsYou => 2,
        Column::OnHold | Column::Next | Column::Done => 1,
    };
    let is_open = |place: &&mut Place| place.shape == Shape::Cards;
    let mut weights: u16 = places
        .iter_mut()
        .filter(is_open)
        .map(|place| weight(place.column))
        .sum();
    for place in &mut places {
        place.width = match place.shape {
            Shape::Empty => EMPTY,
            Shape::Closed => CLOSED,
            Shape::Cards => {
                let weight = weight(place.column);
                let extra = room * weight / weights;
                room -= extra;
                weights -= weight;
                let most = if columns.len() == 1 { u16::MAX } else { WIDE };
                (least + extra).min(most)
            }
        };
    }
    places
}

/// What is left for the open columns, and how many there are.
fn room(width: u16, places: &[Place]) -> (u16, u16) {
    let mut count = 0;
    let used = places.iter().map(|place| match place.shape {
        Shape::Empty => EMPTY,
        Shape::Closed => CLOSED,
        Shape::Cards => {
            count += 1;
            0
        }
    });
    let used: u16 = used.sum();
    (width.saturating_sub(used), count)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// This many cards down.
    Down(isize),
    Left,
    Right,
}

/// What the board remembers. What is selected is the same as everywhere else.
#[derive(Debug)]
pub struct Board {
    is_open: bool,
    /// The user opened this column. Otherwise the one with the selection is current.
    chosen: Option<Column>,
    /// This column stays open, so that nothing moves away under the mouse when the user selects
    /// something in another one that is visible.
    kept: Cell<Column>,
    /// The first visible line of each column. Drawing limits it.
    tops: [Cell<usize>; 5],
    /// The selection has to be moved into view with the next drawing.
    reveal: Cell<bool>,
    /// Where the selection was last.
    at: Option<(Selection, Column)>,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            is_open: false,
            chosen: None,
            kept: Cell::new(Column::NeedsYou),
            tops: Default::default(),
            reveal: Cell::new(false),
            at: None,
        }
    }
}

impl Board {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self, cards: &Cards, selection: Option<Selection>) {
        self.is_open = true;
        self.chosen = None;
        self.reveal.set(true);
        let selected = cards.find(selection).map(|(column, _)| column);
        self.kept
            .set(selected.unwrap_or_else(|| cards.most_urgent()));
        self.at = selection.zip(selected);
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }

    /// The column in which the arrows move.
    pub fn current(&self, cards: &Cards, selection: Option<Selection>) -> Column {
        let selected = || cards.find(selection).map(|(column, _)| column);
        let current = self.chosen.or_else(selected);
        current.unwrap_or(self.kept.get())
    }

    pub fn places(&self, width: u16, cards: &Cards, selection: Option<Selection>) -> Vec<Place> {
        let current = self.current(cards, selection);
        let shown = places(width, cards.counts(), self.kept.get());
        let is_visible = |place: &Place| place.column == current && place.shape != Shape::Closed;
        if shown.iter().any(is_visible) {
            return shown;
        }
        self.kept.set(current);
        places(width, cards.counts(), current)
    }

    pub fn top(&self, column: Column) -> &Cell<usize> {
        &self.tops[column as usize]
    }

    /// Whether this drawing has to move the selection into view.
    pub fn reveals(&self) -> bool {
        self.reveal.get()
    }

    /// Moves the selection into view with the next drawing.
    pub fn reveal(&self) {
        self.reveal.set(true);
    }

    pub fn drawn(&self) {
        self.reveal.set(false);
    }

    pub fn scroll(&self, column: Column, step: isize) {
        let top = self.top(column);
        top.set(top.get().saturating_add_signed(step));
    }

    /// Opens a column that is hidden or shows only its title.
    pub fn choose(&mut self, column: Column) {
        self.chosen = Some(column);
    }

    /// The user clicked on a card. It stays where it is, so that a second click hits it, too.
    pub fn clicked(&mut self) {
        self.chosen = None;
    }

    /// The card that the arrows lead to. From a column without the selection, they start at its
    /// first card.
    pub fn step(&mut self, cards: &Cards, from: Option<Selection>, step: Step) -> Option<Card> {
        let current = self.current(cards, from);
        let index = cards.find(from).filter(|(column, _)| *column == current);
        let index = index.map(|(_, index)| index);
        let has_cards = |column: &Column| !cards.column(*column).is_empty();
        let place = current as usize;
        let (column, index) = match step {
            Step::Down(step) => (
                current,
                index.map_or(0, |index| index.saturating_add_signed(step)),
            ),
            Step::Left => (
                *Column::ALL[..place].iter().rev().find(|c| has_cards(c))?,
                index.unwrap_or(0),
            ),
            Step::Right => (
                *Column::ALL[place + 1..].iter().find(|c| has_cards(c))?,
                index.unwrap_or(0),
            ),
        };
        let cards = cards.column(column);
        let card = cards.get(index).or(cards.last())?;
        self.chosen = None;
        self.reveal.set(true);
        Some(card.clone())
    }

    /// Follows the selection into another column, or stays in its column if it is gone.
    pub fn follow(&mut self, cards: &Cards, selection: Option<Selection>) {
        let at = selection.zip(cards.find(selection).map(|(column, _)| column));
        if let (Some(before), Some(now)) = (self.at, at)
            && before.0 == now.0
            && before.1 != now.1
        {
            self.reveal.set(true);
        }
        // The arrows go on where the card was.
        if let (Some((_, column)), None) = (self.at, at) {
            self.chosen = Some(column);
        }
        self.at = at;
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::App;
    use crate::app::Message;
    use crate::app::tests::{assignment, event, opened, press, proposing};
    use crate::view::tests::sized;
    use choreographer_core::assignment::{AssignmentId, AssignmentState};
    use choreographer_core::graph::{Group, Progress, Readiness, TaskId};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::{Event, TaskState};
    use ratatui::crossterm::event::KeyCode;

    /// Tasks 1, 2 and so on without work. They are ready, except that those with needs wait.
    pub fn planned(needs: &[&[i64]]) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        let mut plan = proposing().plan;
        plan.proposals.clear();
        plan.graph = crate::app::tests::connected(needs);
        let state = plan.states[0].clone();
        let states = plan.graph.tasks.iter().map(|task| TaskState {
            task: task.id,
            readiness: match task.depends_on.len() {
                0 => Readiness::Ready,
                _ => Readiness::Blocked,
            },
            ..state
        });
        plan.states = states.collect();
        for task in &mut plan.graph.tasks {
            task.specification = Some("Do it".into());
        }
        event(&mut app, Event::PlanChanged { plan });
        app
    }

    /// Makes these tasks a group.
    pub fn group(app: &mut App, tasks: &[i64]) {
        let mut plan = app.plan.clone();
        plan.graph.groups.push(Group {
            tasks: tasks.iter().copied().map(TaskId).collect(),
            text: "The same view".into(),
        });
        event(app, Event::PlanChanged { plan });
    }

    /// Puts a task on hold.
    pub fn hold(app: &mut App, task: i64, reason: &str) {
        let mut plan = app.plan.clone();
        let index = task as usize - 1;
        plan.graph.tasks[index].on_hold = Some(reason.into());
        plan.states[index].readiness = Readiness::OnHold;
        event(app, Event::PlanChanged { plan });
    }

    /// Gives a task work in this state. Its number is 10 higher.
    pub fn work(app: &mut App, task: i64, state: AssignmentState) {
        let assignment = assignment(task + 10, state);
        event(app, Event::AssignmentChanged { assignment });
        let mut plan = app.plan.clone();
        let now = &mut plan.states[task as usize - 1];
        now.progress = Progress::of(Some(state));
        now.assignment = Some(AssignmentId(task + 10));
        event(app, Event::PlanChanged { plan });
    }

    fn selected(app: &App) -> i64 {
        app.selected_id().map_or(0, |task| task.0)
    }

    fn key(app: &mut App, code: KeyCode) {
        app.update(Message::Key(code.into()));
    }

    #[test]
    fn arrows_move_between_cards_and_skip_empty_columns() {
        // On hold: 4, 5. Next: 1, 2, 3. Done: 6.
        let mut app = planned(&[&[], &[], &[], &[], &[4], &[]]);
        hold(&mut app, 4, "");
        work(&mut app, 6, AssignmentState::Done);
        press(&mut app, 'b');
        assert_eq!(selected(&app), 0, "opening it selects nothing");
        let steps = [
            (KeyCode::Down, 1),
            (KeyCode::Char('j'), 2),
            (KeyCode::Char('h'), 5),
            (KeyCode::Left, 5),
            (KeyCode::Down, 5),
            (KeyCode::Char('k'), 4),
            (KeyCode::Up, 4),
            (KeyCode::Right, 1),
            (KeyCode::PageDown, 3),
            (KeyCode::Char('l'), 6),
            (KeyCode::Right, 6),
            (KeyCode::BackTab, 1),
            (KeyCode::Tab, 6),
        ];
        for (index, (code, expected)) in steps.into_iter().enumerate() {
            key(&mut app, code);
            assert_eq!(selected(&app), expected, "step {index}");
        }
        assert!(app.board.is_open());
    }

    #[test]
    fn an_empty_column_can_be_left_in_both_directions() {
        for (step, expected) in [(Step::Left, 1), (Step::Right, 2)] {
            let mut app = planned(&[&[], &[]]);
            work(&mut app, 2, AssignmentState::Done);
            press(&mut app, 'b');
            app.board.choose(Column::Working);
            let cards = Cards::of(app.known());
            assert_eq!(app.board.current(&cards, None), Column::Working);
            assert_eq!(app.board.step(&cards, None, Step::Down(1)), None);
            let card = app.board.step(&cards, None, step).unwrap();
            assert_eq!(card.subject, Selection::Task(TaskId(expected)));
        }
        // Nothing to move to.
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'b');
        for code in [KeyCode::Down, KeyCode::Left, KeyCode::Right, KeyCode::Enter] {
            key(&mut app, code);
            assert!(app.board.is_open() && app.selection.is_none());
        }
    }

    #[test]
    fn the_selection_follows_a_card_and_survives_its_end() {
        let mut app = planned(&[&[], &[], &[]]);
        press(&mut app, 'b');
        press(&mut app, 'j');
        press(&mut app, 'j');
        for (state, column) in [
            (AssignmentState::Running, Column::Working),
            (AssignmentState::InReview, Column::NeedsYou),
            (AssignmentState::Done, Column::Done),
        ] {
            work(&mut app, 2, state);
            // A single column shows the one that the card is in now.
            let shown = sized(&app, 50, 24);
            assert!(
                shown.contains(&format!("\u{25b8}{}", column.name())),
                "{shown}"
            );
            let cards = Cards::of(app.known());
            assert_eq!(cards.find(app.selection), Some((column, 0)));
            assert_eq!(app.board.current(&cards, app.selection), column);
        }
        press(&mut app, 'h');
        assert_eq!(selected(&app), 1);
        // The task is removed from the plan.
        let mut plan = app.plan.clone();
        plan.graph.tasks.remove(0);
        plan.states.remove(0);
        event(&mut app, Event::PlanChanged { plan });
        assert_eq!(app.selection, None);
        press(&mut app, 'j');
        assert_eq!(selected(&app), 3);
    }

    #[test]
    fn the_width_decides_which_columns_are_open() {
        let shapes = |width, counts, kept| {
            let places = places(width, counts, kept);
            let used: u16 = places.iter().map(|place| place.width + GAP).sum();
            assert!(used <= width.max(10) + GAP, "{width}: {places:?}");
            let places = places.iter().map(|place| (place.column, place.shape));
            places.collect::<Vec<_>>()
        };
        let all = [3; 5];
        let count = |width, shape, counts| {
            let shapes = shapes(width, counts, Column::Working);
            shapes.iter().filter(|(_, found)| *found == shape).count()
        };
        assert_eq!(count(200, Shape::Cards, all), 5);
        assert_eq!(count(150, Shape::Cards, all), 5);
        assert_eq!(count(120, Shape::Cards, all), 3);
        assert_eq!(count(120, Shape::Closed, all), 2);
        // The tasks on hold are the first to go.
        let wide = shapes(130, all, Column::Working);
        assert_eq!(count(130, Shape::Closed, all), 1);
        assert_eq!(wide[0], (Column::OnHold, Shape::Closed));
        assert_eq!(count(120, Shape::Closed, [3, 0, 0, 3, 3]), 0);
        assert_eq!(count(80, Shape::Cards, all), 3);
        assert_eq!(count(80, Shape::Empty, [3, 0, 3, 3, 3]), 1);
        assert_eq!(count(50, Shape::Cards, all), 1);
        for width in 0..300 {
            for kept in Column::ALL {
                for counts in [all, [0; 5], [0, 1, 0, 0, 200], [9, 0, 1, 1, 9]] {
                    let shapes = shapes(width, counts, kept);
                    let found = shapes.iter().find(|(column, _)| *column == kept);
                    assert!(found.is_some_and(|(_, shape)| *shape != Shape::Closed));
                }
            }
        }
        let wide = places(200, all, Column::Next);
        assert!(wide[2].width > wide[1].width && wide[3].width > wide[4].width);
    }
}
