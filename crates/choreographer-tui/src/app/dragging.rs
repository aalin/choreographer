//! Cards of the board that the user moves, with the mouse or with the keys, to change when a task
//! starts. A moved card is at its new place at once, until the daemon confirms or refuses it.

use super::{Action, App, Selection};
use crate::board::{Card, Cards, Column};
use crate::mouse::{Area, Target};
use crate::selection::STEP;
use crate::view::state::State;
use choreographer_core::graph::{Progress, TaskId};
use choreographer_core::protocol::{Command, Plan};
use choreographer_core::queue::Queue;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect, Size};
use std::cell::{Ref, RefCell};
use std::ops::Range;
use std::time::{Duration, Instant};

/// The column scrolls while the pointer is so many lines away from its upper or lower edge.
const EDGE: u16 = 3;

/// The cards of a column as they were drawn.
#[derive(Debug)]
pub struct Shown {
    pub column: Column,
    /// The whole column, and the part with the cards.
    pub outer: Rect,
    pub inner: Rect,
    /// The lines of each card, counted from the first line of the first card.
    pub cards: Vec<(Selection, Range<usize>)>,
    pub first: usize,
}

impl Shown {
    fn line(&self, position: Position) -> usize {
        self.first + usize::from(position.y.saturating_sub(self.inner.y))
    }

    fn count(&self) -> usize {
        self.cards.last().map_or(0, |(_, lines)| lines.end)
    }

    /// How many cards are above the pointer. The middle of a card decides.
    fn slot(&self, position: Position) -> usize {
        let middle = 2 * self.line(position) + 1;
        let cards = self.cards.iter();
        cards
            .take_while(|(_, lines)| lines.start + lines.end < middle)
            .count()
    }

    /// The step by which the column scrolls next, and how long that takes.
    fn scrolling(&self, position: Position) -> Option<(isize, Duration)> {
        if !self.outer.contains(position) {
            return None;
        }
        let edge = EDGE.min(self.inner.height / 4);
        let above = position.y.saturating_sub(self.inner.y);
        let below = (self.inner.bottom().saturating_sub(1)).saturating_sub(position.y);
        let is_at_end = self.first + usize::from(self.inner.height) >= self.count();
        let (step, distance) = if above < edge && self.first > 0 {
            (-1, above)
        } else if below < edge && !is_at_end {
            (1, below)
        } else {
            return None;
        };
        Some((step, STEP * (1 << distance)))
    }
}

/// Where a card will be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    /// The number of cards above it, without itself and the others of its group, which move with it.
    pub index: usize,
    /// What the daemon is told. Nothing if the card stays where it is.
    pub change: Option<Option<TaskId>>,
    /// Why this is not the place that the user points at.
    pub reason: Option<String>,
}

/// The mouse is pressed on a card.
#[derive(Debug, Clone)]
struct Grip {
    task: TaskId,
    column: Column,
    at: Position,
    /// The line of the card below the pointer.
    line: usize,
}

/// The card that the mouse has lifted.
#[derive(Debug, Clone)]
pub struct Held {
    pub task: TaskId,
    pub column: Column,
    pub pointer: Position,
    /// Where the pointer was when it took the card, and on which line of it.
    pub from: Position,
    pub line: usize,
    /// Nothing outside of the column.
    pub landing: Option<Landing>,
    /// Nothing before the first drawing.
    screen: Option<Size>,
    /// It was cancelled, but the button is still pressed.
    is_over: bool,
}

/// A move that the daemon has not answered.
#[derive(Debug)]
struct Move {
    task: TaskId,
    before: Option<TaskId>,
    request: Option<u64>,
}

/// What each possible move of a task makes of its column.
#[derive(Debug)]
struct Reach {
    task: TaskId,
    /// The column as it is now.
    now: Vec<Selection>,
    /// What is sent, and the order after it.
    moves: Vec<(Option<TaskId>, Vec<Selection>)>,
}

#[derive(Debug, Default)]
pub struct Dragging {
    grip: Option<Grip>,
    held: RefCell<Option<Held>>,
    shown: RefCell<Vec<Shown>>,
    /// When the column scrolled last.
    scrolled: Option<Instant>,
    moves: Vec<Move>,
    /// The order of the plan without these moves.
    order: Vec<TaskId>,
    reach: RefCell<Option<Reach>>,
}

impl Dragging {
    /// Call this before the board is drawn. Another size ends the drag.
    pub fn start_frame(&self, screen: Size) {
        self.shown.borrow_mut().clear();
        if let Some(held) = &mut *self.held.borrow_mut() {
            held.landing = None;
            held.is_over |= *held.screen.get_or_insert(screen) != screen;
        }
    }

    /// Where the cards of a column are.
    pub fn inner(&self, column: Column) -> Option<Rect> {
        let shown = self.shown.borrow();
        let mut shown = shown.iter().filter(|one| one.column == column);
        shown.next().map(|one| one.inner)
    }

    /// All columns that show cards, as they were drawn.
    pub fn shown(&self) -> Ref<'_, Vec<Shown>> {
        self.shown.borrow()
    }

    /// The card that the mouse has lifted.
    pub fn held(&self) -> Option<Held> {
        let held = self.held.borrow();
        held.as_ref().filter(|held| !held.is_over).cloned()
    }

    /// Ends the drag. Returns whether there was one.
    fn cancel(&mut self) -> bool {
        self.grip = None;
        let mut held = self.held.get_mut().iter_mut();
        held.any(|held| !std::mem::replace(&mut held.is_over, true))
    }

    pub(super) fn forget_reach(&mut self) {
        *self.reach.get_mut() = None;
    }

    /// The plan of the daemon with the moves that it has not answered.
    pub(super) fn with_moves(&mut self, mut plan: Plan) -> Plan {
        self.order = plan.graph.tasks.iter().map(|task| task.id).collect();
        self.arrange(&mut plan);
        plan
    }

    fn arrange(&mut self, plan: &mut Plan) {
        let graph = &mut plan.graph;
        let place = |task: TaskId| self.order.iter().position(|id| *id == task);
        graph.tasks.sort_by_key(|task| place(task.id));
        for one in &self.moves {
            // The daemon refuses it, too, if the task is gone.
            if graph.task(one.task).is_some() {
                graph.place(one.task, one.before);
            }
        }
        let place = |id: TaskId| graph.tasks.iter().position(|task| task.id == id);
        plan.states.sort_by_key(|state| place(state.task));
        self.forget_reach();
    }
}

fn is_open(app: &App, selection: Selection) -> Option<TaskId> {
    let Selection::Task(task) = selection else {
        return None;
    };
    let mut states = app.plan.states.iter();
    let is_open = states.any(|now| now.task == task && now.progress == Progress::Open);
    is_open.then_some(task)
}

/// Whether something is another task of the same group. It moves together with the task.
fn follows(app: &App, task: TaskId, selection: Selection) -> bool {
    let Selection::Task(other) = selection else {
        return false;
    };
    let group = app.plan.graph.group_of(task);
    other != task && group.is_some_and(|group| group.tasks.contains(&other))
}

/// Moves a task in front of another one, or to the end. The task stands for its whole group, whose
/// other tasks are left out everywhere.
fn reach(app: &App, cards: &Cards, column: Column, task: TaskId) -> Reach {
    let alone = |mut order: Vec<Selection>| {
        order.retain(|one| !follows(app, task, *one));
        order
    };
    let now = cards.column(column).iter().map(|c| c.subject).collect();
    let mut graph = app.plan.graph.clone();
    let mut moves = Vec::new();
    if graph.task(task).is_some() {
        let queue = Queue::new(app.known());
        let is_open = |id| is_open(app, Selection::Task(id)).is_some();
        let others = app.plan.graph.tasks.iter().map(|one| one.id);
        let others = others.filter(|id| *id != task && !follows(app, task, Selection::Task(*id)));
        for before in others.map(Some).chain([None]) {
            // What a worker has already plays no role in the order of the others.
            if before.is_none_or(is_open) {
                graph.place(task, before);
                let order = cards.order(app.known(), &queue, column, &graph);
                moves.push((before, alone(order)));
            }
        }
    }
    Reach {
        task,
        now: alone(now),
        moves,
    }
}

impl App {
    /// Where a task of a column gets if the user wants so many other cards above it.
    fn landing(&self, cards: &Cards, column: Column, task: TaskId, wanted: usize) -> Landing {
        let selection = Selection::Task(task);
        let index = |order: &[Selection]| order.iter().position(|one| *one == selection);
        let column_cards = cards.column(column);
        let now = column_cards.iter().map(|card| card.subject);
        let now = now.filter(|one| !follows(self, task, *one));
        let mut known = self.dragging.reach.borrow_mut();
        let known = match &mut *known {
            Some(known) if known.task == task && now.eq(known.now.iter().copied()) => known,
            old => old.insert(reach(self, cards, column, task)),
        };
        let here = index(&known.now).unwrap_or(0);
        let stay = |reason| Landing {
            index: here,
            change: None,
            reason,
        };
        if wanted == here {
            return stay(None);
        }
        let others = |order: &[Selection]| -> Vec<Selection> {
            let others = order.iter().filter(|one| **one != selection);
            others.copied().collect()
        };
        let others_now = others(&known.now);
        let found = known.moves.iter().filter_map(|(before, order)| {
            let index = index(order)?;
            // Of several moves, the one that changes the least and is easy to understand.
            let next = order.get(index + 1);
            let is_plain = next.copied() == before.map(Selection::Task);
            let changes = others(order) != others_now;
            let quality = (index.abs_diff(wanted), changes, !is_plain);
            Some((quality, index, *before, order))
        });
        let best = found.min_by_key(|(quality, ..)| *quality);
        let best = best.filter(|((distance, ..), ..)| *distance < here.abs_diff(wanted));
        let (index, order) = best.map_or((here, &known.now), |(_, index, _, order)| (index, order));
        let reason = (index != wanted).then(|| why(self, column_cards, order, index, wanted));
        match best {
            Some((_, index, before, _)) => Landing {
                index,
                change: Some(before),
                reason,
            },
            None => stay(reason),
        }
    }

    /// Finds out where the lifted card would land now. Drawing does it, so that what is sent is
    /// what the user has seen.
    fn aim(&self) {
        let Some(held) = self.dragging.held() else {
            return;
        };
        let shown = self.dragging.shown.borrow();
        let mut shown = shown.iter();
        let shown = shown
            .find(|one| one.column == held.column)
            .filter(|one| one.outer.contains(held.pointer));
        let landing = shown.and_then(|shown| {
            let selection = Selection::Task(held.task);
            shown.cards.iter().find(|(one, _)| *one == selection)?;
            let above = &shown.cards[..shown.slot(held.pointer)];
            let above = above.iter().map(|(one, _)| *one);
            let is_other = |one: &Selection| *one != selection && !follows(self, held.task, *one);
            let wanted = above.filter(is_other).count();
            Some(self.landing(&Cards::of(self.known()), held.column, held.task, wanted))
        });
        if let Some(held) = &mut *self.dragging.held.borrow_mut() {
            held.landing = landing;
        }
    }

    /// Records a column that is drawn now. If a card of it is lifted, returns where it lands.
    pub fn show_column(&self, shown: Shown) -> Option<Landing> {
        let column = shown.column;
        self.dragging.shown.borrow_mut().push(shown);
        self.dragging.held().filter(|held| held.column == column)?;
        self.aim();
        self.dragging.held()?.landing
    }

    /// Handles the mouse if it moves a card. Nothing else reacts then.
    pub(super) fn drags_card(&mut self, mouse: MouseEvent) -> Option<Vec<Action>> {
        let position = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                // The terminal may not have told us about the release.
                *self.dragging.held.get_mut() = None;
                self.dragging.grip = self.grip(position).filter(|_| mouse.modifiers.is_empty());
                None
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(held) = self.dragging.held.get_mut() {
                    held.pointer = position;
                    return Some(Vec::new());
                }
                let grip = self.dragging.grip.take_if(|grip| grip.at.y != position.y)?;
                // It can have changed since the button was pressed.
                is_open(self, Selection::Task(grip.task))?;
                self.pressed = None;
                self.notice = None;
                self.selecting.get_mut().cancel_press();
                self.dragging.scrolled = None;
                *self.dragging.held.get_mut() = Some(Held {
                    task: grip.task,
                    column: grip.column,
                    pointer: position,
                    from: grip.at,
                    line: grip.line,
                    landing: None,
                    screen: None,
                    is_over: false,
                });
                Some(Vec::new())
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.dragging.grip = None;
                if let Some(held) = self.dragging.held.get_mut() {
                    held.pointer = position;
                }
                self.aim();
                let held = self.dragging.held.get_mut().take()?;
                let landing = held.landing.filter(|_| !held.is_over);
                let change = landing.and_then(|landing| landing.change);
                let moved = change.map(|before| self.move_card(held.task, before));
                self.glides.moved(Selection::Task(held.task), true);
                Some(moved.unwrap_or_default())
            }
            _ => None,
        }
    }

    /// The card at a position, if it can be moved.
    fn grip(&self, position: Position) -> Option<Grip> {
        let hits = self.hits.borrow();
        let (Some(Target::Select(selection)), Some(Area::Column(column))) =
            (hits.target(position), hits.area(position))
        else {
            return None;
        };
        if !column.has_order() || self.confirming.is_some() {
            return None;
        }
        if hits.has_slid(position, self.animations.now()) {
            return None;
        }
        let shown = self.dragging.shown.borrow();
        let shown = shown.iter().find(|one| one.column == column)?;
        let mut cards = shown.cards.iter();
        let (_, lines) = cards.find(|(one, _)| *one == selection)?;
        Some(Grip {
            task: is_open(self, selection)?,
            column,
            at: position,
            line: shown.line(position).saturating_sub(lines.start),
        })
    }

    /// A key ends the drag and does nothing else.
    pub(super) fn key_ends_drag(&mut self, key: KeyEvent) -> bool {
        let quits = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
        self.dragging.cancel() && !quits
    }

    /// Ends the drag if its card is not in its column any more.
    pub(super) fn check_drag(&mut self) {
        let Some(held) = self.dragging.held() else {
            return;
        };
        if !self.board.is_open() {
            self.dragging.cancel();
            return;
        }
        let selection = Selection::Task(held.task);
        let column = Cards::of(self.known())
            .find(Some(selection))
            .map(|found| found.0);
        if column == Some(held.column) && is_open(self, selection).is_some() {
            return;
        }
        self.dragging.cancel();
        let task = held.task.0;
        self.notice = Some(match column {
            Some(Column::Working) => format!("#{task} was not moved: a worker has started it"),
            Some(column) if column != held.column => {
                format!("#{task} was not moved: it is in {} now", column.name())
            }
            Some(_) => format!("#{task} was not moved: its work has begun"),
            None => format!("#{task} was not moved: it is not on the board any more"),
        });
    }

    /// Scrolls the column while a card is held at its edge. Call it again and again, see
    /// [`Self::drag_idle`].
    pub(super) fn scroll_dragged(&mut self, now: Instant) {
        let Some((column, step, pause)) = self.drag_scrolling() else {
            self.dragging.scrolled = None;
            return;
        };
        let last = self.dragging.scrolled.get_or_insert(now);
        if now.duration_since(*last) >= pause {
            *last = now;
            self.board.scroll(column, step);
        }
    }

    pub(super) fn drag_idle(&self, now: Instant) -> Option<Duration> {
        let (_, _, pause) = self.drag_scrolling()?;
        let since = self.dragging.scrolled.map(|at| now.duration_since(at));
        Some(pause.saturating_sub(since.unwrap_or_default()))
    }

    fn drag_scrolling(&self) -> Option<(Column, isize, Duration)> {
        let held = self.dragging.held()?;
        let shown = self.dragging.shown.borrow();
        let shown = shown.iter().find(|one| one.column == held.column)?;
        let (step, pause) = shown.scrolling(held.pointer)?;
        Some((held.column, step, pause))
    }

    /// The selected card if the keys can move it, with its column, how many other cards are above
    /// it, and how many there are. Those of its group are not counted.
    fn movable(&self, cards: &Cards) -> Option<(TaskId, Column, usize, usize)> {
        let (column, index) = cards.find(self.selection)?;
        let is_current = self.board.current(cards, self.selection) == column;
        let task = is_open(self, self.selection?)?;
        let count = |cards: &[Card]| {
            let cards = cards.iter().map(|card| card.subject);
            let is_other =
                |one: &Selection| Some(*one) != self.selection && !follows(self, task, *one);
            cards.filter(is_other).count()
        };
        let cards = cards.column(column);
        let (above, others) = (count(&cards[..index]), count(cards));
        (is_current && column.has_order()).then_some((task, column, above, others))
    }

    /// Whether the mouse holds this card, or another one of its group.
    pub fn moves_together(&self, selection: Selection) -> bool {
        self.dragging.held().is_some_and(|held| {
            selection == Selection::Task(held.task) || follows(self, held.task, selection)
        })
    }

    /// Whether shift and an arrow would move the selected card now.
    pub fn can_move_card(&self, cards: &Cards) -> bool {
        let Some((task, column, index, others)) = self.movable(cards) else {
            return false;
        };
        let places = [index.checked_sub(1), Some(index + 1)].into_iter();
        let mut places = places.flatten().filter(|place| *place <= others);
        places.any(|place| self.landing(cards, column, task, place).change.is_some())
    }

    /// Moves the selected card by one place with shift and an arrow.
    pub(super) fn move_card_key(&mut self, key: KeyEvent) -> Option<Vec<Action>> {
        let is_up = match key.code {
            KeyCode::Up => true,
            KeyCode::Down => false,
            _ => return None,
        };
        if key.modifiers != KeyModifiers::SHIFT {
            return None;
        }
        let cards = Cards::of(self.known());
        let Some((task, column, index, others)) = self.movable(&cards) else {
            self.notice = Some(texts::notices::NO_TASK_TO_MOVE.into());
            return Some(Vec::new());
        };
        let wanted = if is_up {
            index.checked_sub(1)
        } else {
            Some(index + 1).filter(|place| *place <= others)
        };
        let Some(wanted) = wanted else {
            return Some(Vec::new());
        };
        let landing = self.landing(&cards, column, task, wanted);
        self.board.reveal();
        self.notice = landing.reason;
        self.glides.moved(Selection::Task(task), false);
        let actions = landing.change.map(|before| self.move_card(task, before));
        Some(actions.unwrap_or_default())
    }

    /// Tells the daemon about the new place, and shows the card there at once.
    fn move_card(&mut self, task: TaskId, before: Option<TaskId>) -> Vec<Action> {
        let actions = self.send(|path| Command::MoveTask { path, task, before });
        if !actions.is_empty() {
            if self.dragging.moves.is_empty() {
                let tasks = self.plan.graph.tasks.iter();
                self.dragging.order = tasks.map(|task| task.id).collect();
            }
            self.dragging.moves.push(Move {
                task,
                before,
                request: None,
            });
            self.dragging.arrange(&mut self.plan);
        }
        actions
    }

    /// The oldest move without a request got this one, or could not be written to the daemon.
    pub fn move_requested(&mut self, request: Option<u64>) {
        let mut moves = self.dragging.moves.iter_mut();
        let Some(index) = moves.position(|one| one.request.is_none()) else {
            return;
        };
        self.dragging.moves[index].request = request;
        if request.is_none() {
            self.end_move(index, Some("the daemon cannot be reached"));
        }
    }

    /// The daemon has answered a request. Returns whether it was a move.
    pub(super) fn move_answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        let mut moves = self.dragging.moves.iter();
        let index = moves.position(|one| one.request == Some(request));
        if let Some(index) = index {
            self.end_move(index, problem);
        }
        index.is_some()
    }

    /// The new plan always arrives before the answer, so without the move, the order is right. If
    /// it was refused, the card goes back.
    fn end_move(&mut self, index: usize, problem: Option<&str>) {
        let task = self.dragging.moves.remove(index).task;
        if problem.is_some() {
            self.glides.moved(Selection::Task(task), false);
        }
        let task = task.0;
        self.dragging.arrange(&mut self.plan);
        if let Some(problem) = problem {
            self.notice = Some(format!("#{task} was not moved: {problem}"));
        }
    }

    /// Nobody knows whether these moves have arrived. The next plan says it.
    pub(super) fn lose_moves(&mut self) {
        if !self.dragging.moves.is_empty() {
            self.dragging.moves.clear();
            self.dragging.arrange(&mut self.plan);
        }
    }
}

/// Why the card at `index` of the new order cannot be at the place that the user wanted.
fn why(app: &App, cards: &[Card], order: &[Selection], index: usize, wanted: usize) -> String {
    let name = |selection: Selection| match selection {
        Selection::Task(task) => format!("#{}", task.0),
        Selection::Work(_) => "Other work".into(),
    };
    let moved = order[index];
    // Either it cannot come earlier, or the one behind it cannot.
    let late = if index > wanted {
        let above = order[..index].last().copied();
        if let Some(above) = above.filter(|above| is_open(app, *above).is_none()) {
            return format!("{} goes first, because its work has begun", name(above));
        }
        moved
    } else {
        order.get(index + 1).copied().unwrap_or(moved)
    };
    let card = cards.iter().find(|card| card.subject == late);
    let late = name(late);
    match card.map(|card| &card.state) {
        Some(State::Blocked(needs) | State::BehindHold(needs)) => {
            // The last one of them decides. What is not in this column is being worked on.
            let place = |task: &&TaskId| {
                let task = Selection::Task(**task);
                (task == moved, order.iter().position(|one| *one == task))
            };
            let need = needs.iter().max_by_key(place);
            let need = need.map_or_else(|| "others".into(), |need| format!("#{}", need.0));
            format!("{late} still waits for {need}")
        }
        Some(State::HeldBack(other)) => {
            format!("{late} waits for #{}, which changes the same code", other.0)
        }
        Some(State::NeedsInstructions | State::PlannerPrepares) => {
            format!("{late} has no instructions yet")
        }
        _ => format!("{} cannot be placed there", name(moved)),
    }
}

#[cfg(test)]
mod tests;
