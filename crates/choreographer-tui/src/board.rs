//! The board: which card belongs into which column, in which order, how much space each column
//! gets, and how the user moves around. Nothing here draws.

use crate::app::{App, Selection};
use crate::view::state::{self, State};
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::graph::{Graph, Progress};
use choreographer_core::protocol::TaskState;
use choreographer_core::queue::Queue;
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
pub enum Column {
    OnHold,
    Next,
    Working,
    NeedsYou,
    Done,
}

impl Column {
    /// From left to right, in the order in which a task goes through them.
    pub const ALL: [Self; 5] = [
        Self::OnHold,
        Self::Next,
        Self::Working,
        Self::NeedsYou,
        Self::Done,
    ];
    /// What matters most to the user comes first.
    pub const BY_URGENCY: [Self; 5] = [
        Self::NeedsYou,
        Self::Working,
        Self::Next,
        Self::OnHold,
        Self::Done,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::OnHold => "On hold",
            Self::Next => "Next",
            Self::Working => "Working",
            Self::NeedsYou => "Needs you",
            Self::Done => "Done",
        }
    }

    /// Whether the user can change the order of its tasks. In the others, work goes on or is over.
    pub fn has_order(self) -> bool {
        matches!(self, Self::OnHold | Self::Next)
    }

    /// Nothing for cancelled work, which is not shown.
    pub fn of(state: &State) -> Option<Self> {
        Some(match state {
            State::OnHold(_) | State::WorkPaused(_) | State::WorkPausing | State::BehindHold(_) => {
                Self::OnHold
            }
            State::Blocked(_)
            | State::HeldBack(_)
            | State::NeedsInstructions
            | State::PlannerPrepares
            | State::WaitsForWorker
            | State::Paused
            | State::CannotStart => Self::Next,
            State::Working
            | State::PreparesApproach
            | State::ResolvesConflicts
            | State::FixesChecksAfterMerge
            | State::FixesCheck
            | State::AgentReviews
            | State::WaitsForReviewer
            | State::AsksPlanner
            | State::WaitsForMerge
            | State::Merging => Self::Working,
            State::NeedsAnswer | State::NeedsApproval | State::NeedsReview | State::Failed => {
                Self::NeedsYou
            }
            State::Done => Self::Done,
            State::Cancelled => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub selection: Selection,
    pub state: State,
    /// Its place among the coming tasks. 1 starts next.
    pub place: Option<usize>,
}

/// The cards of all columns, in the order in which they are shown.
#[derive(Debug, Default)]
pub struct Cards([Vec<Card>; 5]);

/// The place of a card in its column. The smallest comes first.
type Rank = (usize, i64);

impl Cards {
    pub fn of(app: &App) -> Self {
        let queue = Queue::new(app.known());
        let mut columns: [Vec<(Rank, Card)>; 5] = Default::default();
        let tasks = app.plan.graph.tasks.iter().zip(&app.plan.states);
        for (index, (task, now)) in tasks.enumerate() {
            let card = Card {
                selection: Selection::Task(task.id),
                state: state::of_task(app.known(), &queue, task, now),
                place: queue.place(task.id),
            };
            if let Some(column) = Column::of(&card.state) {
                let rank = of_task(app, &card.state, card.place, column, index, now);
                columns[column as usize].push((rank, card));
            }
        }
        for work in app.other_work() {
            let card = Card {
                selection: Selection::Work(work.id),
                state: state::of_work(app.known(), work),
                place: None,
            };
            if let Some(column) = Column::of(&card.state) {
                columns[column as usize].push((of_work(column, work), card));
            }
        }
        Self(columns.map(|mut cards| {
            cards.sort_by_key(|(rank, _)| *rank);
            cards.into_iter().map(|(_, card)| card).collect()
        }))
    }

    /// The order of a column if the tasks of the plan had the order of this graph. Each card stays
    /// in its column, because that follows from the state of its work.
    pub fn order(&self, app: &App, queue: &Queue, column: Column, graph: &Graph) -> Vec<Selection> {
        let order = queue.order_in(graph);
        let rank = |card: &Card| {
            let id = match card.selection {
                Selection::Task(id) => id,
                Selection::Work(id) => {
                    let mut work = app.assignments.iter();
                    return of_work(column, work.find(|work| work.id == id)?).into();
                }
            };
            let index = graph.tasks.iter().position(|task| task.id == id)?;
            let place = order.iter().position(|one| *one == id);
            let now = app.plan.states.iter().find(|now| now.task == id)?;
            Some(of_task(app, &card.state, place, column, index, now))
        };
        let cards = self.column(column).iter();
        let mut cards: Vec<_> = cards.map(|card| (rank(card), card.selection)).collect();
        cards.sort_by_key(|(rank, _)| *rank);
        cards.into_iter().map(|(_, selection)| selection).collect()
    }

    pub fn column(&self, column: Column) -> &[Card] {
        &self.0[column as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }

    pub fn counts(&self) -> [usize; 5] {
        self.0.each_ref().map(Vec::len)
    }

    /// The column of a card, and its place in it.
    pub fn find(&self, selection: Option<Selection>) -> Option<(Column, usize)> {
        let selection = selection?;
        Column::ALL.into_iter().find_map(|column| {
            let mut cards = self.column(column).iter();
            let index = cards.position(|card| card.selection == selection)?;
            Some((column, index))
        })
    }

    fn most_urgent(&self) -> Column {
        let mut columns = Column::BY_URGENCY.into_iter();
        let found = columns.find(|column| !self.column(*column).is_empty());
        found.unwrap_or(Column::Next)
    }
}

/// The rank of a task. `index` is its position in the plan.
fn of_task(
    app: &App,
    state: &State,
    place: Option<usize>,
    column: Column,
    index: usize,
    now: &TaskState,
) -> Rank {
    let index = index as i64;
    match (column, app.work_on(now.task)) {
        // Paused work has begun, so nothing can be moved in front of it.
        (Column::OnHold, Some(work)) if now.progress != Progress::Open => of_work(column, work),
        (Column::OnHold, _) => {
            let is_behind = matches!(state, State::BehindHold(_));
            (1 + usize::from(is_behind), index)
        }
        // The daemon continues work that exists before it starts a new task.
        (Column::Next, Some(work)) if now.progress != Progress::Open => of_work(column, work),
        (Column::Next, _) => match place {
            Some(place) => (1, place as i64),
            None => (2, index),
        },
        // Nobody records when work was finished.
        (Column::Done, _) => (0, -now.task.0),
        (Column::Working | Column::NeedsYou, Some(work)) => of_work(column, work),
        // Such work is always known. If it were not, it would be the newest.
        (Column::Working | Column::NeedsYou, None) => (usize::MAX, index),
    }
}

/// The rank of work that exists already. The daemon takes the oldest first.
fn of_work(column: Column, work: &Assignment) -> Rank {
    match column {
        Column::NeedsYou => {
            // The same order as in the row NEEDS YOU.
            let urgency = match work.state {
                AssignmentState::NeedsInput => 0,
                AssignmentState::InReview => 1,
                _ => 2,
            };
            (urgency, work.id.0)
        }
        // It has no number that could be compared with those of the tasks.
        Column::Done => (1, -work.id.0),
        Column::OnHold | Column::Next | Column::Working => (0, work.id.0),
    }
}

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
    use crate::app::Message;
    use crate::app::tests::{assignment, event, opened, planned_work, press, proposing};
    use crate::view::tests::sized;
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::graph::{Group, Readiness, TaskId};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Event;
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

    fn shown(app: &App, column: Column) -> Vec<i64> {
        let cards = Cards::of(app);
        let cards = cards.column(column).iter();
        let id = |card: &Card| match card.selection {
            Selection::Task(task) => task.0,
            // Other work is told apart by the sign.
            Selection::Work(id) => -id.0,
        };
        cards.map(id).collect()
    }

    fn selected(app: &App) -> i64 {
        app.selected_id().map_or(0, |task| task.0)
    }

    fn key(app: &mut App, code: KeyCode) {
        app.update(Message::Key(code.into()));
    }

    #[test]
    fn every_state_has_a_column() {
        use Column::{Done, NeedsYou, Next, OnHold, Working};
        for (state, column) in [
            (State::OnHold("later".into()), Some(OnHold)),
            (State::WorkPausing, Some(OnHold)),
            (State::BehindHold(vec![TaskId(1)]), Some(OnHold)),
            (State::Blocked(vec![TaskId(1)]), Some(Next)),
            (State::HeldBack(TaskId(1)), Some(Next)),
            (State::PlannerPrepares, Some(Next)),
            (State::NeedsInstructions, Some(Next)),
            (State::WaitsForWorker, Some(Next)),
            (State::Paused, Some(Next)),
            (State::CannotStart, Some(Next)),
            (State::Working, Some(Working)),
            (State::ResolvesConflicts, Some(Working)),
            (State::FixesChecksAfterMerge, Some(Working)),
            (State::FixesCheck, Some(Working)),
            (State::AgentReviews, Some(Working)),
            (State::WaitsForReviewer, Some(Working)),
            (State::AsksPlanner, Some(Working)),
            (State::WaitsForMerge, Some(Working)),
            (State::Merging, Some(Working)),
            (State::NeedsAnswer, Some(NeedsYou)),
            (State::NeedsReview, Some(NeedsYou)),
            (State::Failed, Some(NeedsYou)),
            (State::Done, Some(Done)),
            (State::Cancelled, None),
        ] {
            assert_eq!(Column::of(&state), column, "{state:?}");
        }
    }

    #[test]
    fn next_has_the_order_in_which_the_daemon_starts_work() {
        let mut app = planned(&[&[], &[], &[], &[], &[], &[], &[]]);
        // 1 and 5 have no instructions yet, and 3 changes the same code as 2.
        for task in [1, 5] {
            app.plan.graph.tasks[task - 1].specification = None;
            app.plan.states[task - 1].readiness = Readiness::NeedsSpecification;
        }
        for task in [2, 3] {
            app.plan.graph.tasks[task - 1].paths = ["src/".to_owned()].into();
        }
        assert_eq!(shown(&app, Column::Next), [2, 4, 6, 7, 1, 3, 5]);
        // Work that was interrupted, the oldest first.
        work(&mut app, 7, AssignmentState::Queued);
        work(&mut app, 6, AssignmentState::Queued);
        assert_eq!(shown(&app, Column::Next), [6, 7, 2, 4, 1, 3, 5]);
        // A cancelled task is open again.
        work(&mut app, 6, AssignmentState::Cancelled);
        assert_eq!(shown(&app, Column::Next), [7, 2, 4, 6, 1, 3, 5]);
        app.project.as_mut().unwrap().state = ProjectState::Paused;
        assert_eq!(shown(&app, Column::Next), [7, 2, 4, 6, 1, 3, 5]);
    }

    fn coming(app: &App) -> Vec<(i64, Option<usize>)> {
        let cards = Cards::of(app);
        let cards = cards.column(Column::Next).iter().map(|card| card.place);
        shown(app, Column::Next).into_iter().zip(cards).collect()
    }

    #[test]
    fn next_has_all_coming_tasks_with_their_place() {
        // 5 needs 2 and 4, 2 needs 1 and 3, 3 needs 1, 6 needs 4, and 7 needs nothing.
        let mut app = planned(&[&[], &[1, 3], &[1], &[], &[2, 4], &[4], &[]]);
        assert_eq!(shown(&app, Column::Next), [1, 4, 7, 3, 2, 5, 6]);
        work(&mut app, 1, AssignmentState::Running);
        work(&mut app, 4, AssignmentState::Queued);
        // What exists already comes first, and has no place.
        let first = |task, place| (task, Some(place));
        let expected = [
            (4, None),
            first(7, 1),
            first(3, 2),
            first(2, 3),
            first(5, 4),
            first(6, 5),
        ];
        assert_eq!(coming(&app), expected);
        assert!(shown(&app, Column::OnHold).is_empty());
    }

    #[test]
    fn what_waits_for_a_task_on_hold_is_on_hold_too() {
        // 1 needs 3, 2 needs 1, and 5 needs 4.
        let mut app = planned(&[&[3], &[1], &[], &[], &[4], &[]]);
        for task in [6, 3] {
            hold(&mut app, task, "later");
        }
        assert_eq!(shown(&app, Column::OnHold), [3, 6, 1, 2]);
        assert_eq!(coming(&app), [(4, Some(1)), (5, Some(2))]);
    }

    #[test]
    fn the_other_columns_are_sorted_too() {
        use AssignmentState::{Cancelled, Done, Failed, InReview, NeedsInput, Running};
        let states = [
            Failed, InReview, Running, NeedsInput, Done, InReview, Running, Done,
        ];
        let mut app = planned_work(&states);
        for state in &mut app.plan.states {
            let work = app.assignments.iter();
            let work = work.clone().find(|work| Some(work.id) == state.assignment);
            state.progress = Progress::of(work.map(|work| work.state));
        }
        for (id, state) in [(30, Done), (31, Done), (32, Cancelled), (33, Running)] {
            app.assignments.push(assignment(id, state));
        }
        assert_eq!(shown(&app, Column::NeedsYou), [4, 2, 6, 1]);
        assert_eq!(shown(&app, Column::Working), [3, 7, -33]);
        assert_eq!(shown(&app, Column::Done), [8, 5, -31, -30]);
        // The items at the top have the same order.
        let decisions = app.decisions().into_iter().map(|decision| decision.target);
        let expected = [14, 12, 16, 11].map(|id| crate::mouse::Target::Decide(AssignmentId(id)));
        assert!(decisions.eq(expected));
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
            let cards = Cards::of(&app);
            assert_eq!(app.board.current(&cards, None), Column::Working);
            assert_eq!(app.board.step(&cards, None, Step::Down(1)), None);
            let card = app.board.step(&cards, None, step).unwrap();
            assert_eq!(card.selection, Selection::Task(TaskId(expected)));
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
            let cards = Cards::of(&app);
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
