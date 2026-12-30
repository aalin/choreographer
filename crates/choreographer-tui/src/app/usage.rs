//! The view of the tokens and dollars that were used: how it reacts to keys and the mouse.

use super::{Action, App, PAGE, Selection, scroll};
use crate::usage::context::Context;
use crate::usage::{By, Of, Period, Row, Shape, Used, map, rows};
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::Command;
use choreographer_core::usage::{ContextOf, SessionContext};
use jiff::Timestamp;
use jiff::civil::Date;
use ratatui::crossterm::event::KeyCode;

/// What a click in the view does, if no key does the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Period(Period),
    By(By),
    Shape(Shape),
    /// Dollars or tokens.
    Dollars(bool),
    /// A column of the chart over time.
    Column(usize),
    /// A row of the list, or a rectangle of the map.
    Row(usize),
    Tile(usize),
}

impl App {
    /// Whether something covers all panes.
    pub fn covers_panes(&self) -> bool {
        self.board.is_open() || self.spent.is_open() || self.ideas.is_open()
    }

    /// Shows the panes again.
    pub(super) fn uncover_panes(&mut self) {
        self.board.close();
        self.spent.close();
        self.close_ideas();
    }

    pub(super) fn open_usage(&mut self) {
        self.board.close();
        self.close_ideas();
        self.spent.open();
    }

    /// What the view needs to know now.
    pub(super) fn ask_usage(&mut self) -> Vec<Command> {
        let mut commands = Vec::new();
        if self.spent.asks() {
            let path = self.path.clone();
            commands.push(Command::ReadUsage { path });
        }
        if let Some(of) = self.context_of()
            && let Some(context) = &mut self.spent.context
            && context.asks()
        {
            commands.push(Command::ReadContext {
                path: self.path.clone(),
                of,
                session: context.index(),
            });
        }
        commands
    }

    /// Whose context the details can show.
    pub fn context_of(&self) -> Option<ContextOf> {
        match self.spent.details.as_ref()? {
            Of::Planner => Some(ContextOf::Planner),
            Of::Tasks(tasks) => Some(ContextOf::Tasks(tasks.clone())),
            Of::Other | Of::Several | Of::Milestone(_) => None,
        }
    }

    /// Opens what fills the context, or goes back to the runs.
    fn toggle_context(&mut self) {
        let opens = self.spent.context.is_none() && self.context_of().is_some();
        self.spent.context = opens.then(Context::default);
        self.spent.grow();
    }

    /// Whether this answers the request for the context with a problem.
    pub(super) fn context_failed(&mut self, request: u64, problem: Option<&str>) -> bool {
        let context = self.spent.context.as_mut();
        problem
            .zip(context)
            .is_some_and(|(problem, context)| context.failed(request, problem))
    }

    pub(super) fn context_arrived(&mut self, request: u64, session: Option<Box<SessionContext>>) {
        if let Some(context) = &mut self.spent.context {
            let was_empty = context.session.is_none();
            if context.arrived(request, session.map(|session| *session)) && was_empty {
                self.spent.grow();
            }
        }
    }

    pub fn today(&self) -> Date {
        let now = Timestamp::from_millisecond((self.clock)()).unwrap_or_default();
        now.to_zoned(self.zone.clone()).date()
    }

    /// The runs of the chosen period.
    pub fn used(&self) -> Vec<&Used> {
        let numbers = self.spent.numbers.as_ref();
        numbers.map_or(Vec::new(), |numbers| {
            numbers.within(self.spent.period, self.today())
        })
    }

    /// The rows of the list now.
    pub fn used_rows(&self, used: &[&Used]) -> Vec<Row> {
        let (graph, measure) = (&self.plan.graph, self.spent.measure());
        if let Some(within) = &self.spent.within {
            return self.used_tasks(used, within);
        }
        rows(used, measure, |of| match self.spent.by {
            By::Tasks => of.clone(),
            By::Milestones => of.milestone(graph),
        })
    }

    /// The rows of the tasks in a milestone.
    pub fn used_tasks(&self, used: &[&Used], within: &Of) -> Vec<Row> {
        let used = used.iter().copied();
        let used = used.filter(|one| one.of.milestone(&self.plan.graph) == *within);
        rows(&used.collect::<Vec<_>>(), self.spent.measure(), Of::clone)
    }

    /// The task that the details of the view are about, if it can be opened.
    pub fn used_task(&self) -> Option<TaskId> {
        let Some(Of::Tasks(tasks)) = &self.spent.details else {
            return None;
        };
        let mut tasks = tasks.iter().copied();
        tasks.find(|task| self.plan.graph.task(*task).is_some())
    }

    /// Whether the arrows move through the map.
    fn moves_in_map(&self) -> bool {
        self.spent.shape == Shape::Map && !self.spent.tiles.borrow().is_empty()
    }

    /// Handles the keys that mean something else in the view, or nothing. Returns whether the key
    /// is done.
    pub(super) fn usage_key(&mut self, key: KeyCode) -> bool {
        let is_details = self.spent.details.is_some();
        let is_context = self.spent.context.is_some();
        match key {
            KeyCode::Char('u') => self.spent.close(),
            KeyCode::Esc => self.leave_used(),
            KeyCode::Enter if is_details => {
                if let Some(task) = self.used_task() {
                    self.show_used_task(task);
                }
            }
            KeyCode::Enter => self.open_selected(),
            KeyCode::Char('f') if is_details => self.toggle_context(),
            KeyCode::Char('[' | ']') if is_context => {
                if let Some(context) = &mut self.spent.context {
                    context.switch(key == KeyCode::Char(']'));
                }
            }
            // They are about the runs, which are hidden.
            KeyCode::Char('d' | 'w' | 'a' | 'c' | '$') if is_context => {}
            KeyCode::Char('d') => self.choose_period(Period::Today),
            KeyCode::Char('w') => self.choose_period(Period::Week),
            KeyCode::Char('a') => self.choose_period(Period::All),
            // Costs are not divided into kinds of tokens.
            KeyCode::Char('c') if self.spent.in_dollars => {}
            KeyCode::Char('c') => {
                self.spent.with_cached = !self.spent.with_cached;
                self.spent.reveal.set(true);
                self.spent.grow();
            }
            KeyCode::Char('$') => self.show_dollars(!self.spent.in_dollars),
            KeyCode::Char('s') if !is_details => self.show_by(match self.spent.by {
                By::Tasks => By::Milestones,
                By::Milestones => By::Tasks,
            }),
            KeyCode::Char('g') if !is_details => self.show_shape(match self.spent.shape {
                Shape::List => Shape::Map,
                Shape::Map => Shape::List,
            }),
            KeyCode::Char('[') if !is_details => self.move_column(-1),
            KeyCode::Char(']') if !is_details => self.move_column(1),
            KeyCode::Down | KeyCode::Char('j') => self.move_used(0, 1),
            KeyCode::Up | KeyCode::Char('k') => self.move_used(0, -1),
            KeyCode::Right | KeyCode::Char('l') => self.move_used(1, 0),
            KeyCode::Left | KeyCode::Char('h') => self.move_used(-1, 0),
            KeyCode::PageDown => self.page_used(PAGE),
            KeyCode::PageUp => self.page_used(-PAGE),
            KeyCode::Char('1' | '2' | '3') => {
                self.spent.close();
                return false;
            }
            // The commands of the project can be allowed as soon as the panes are back.
            KeyCode::Char('t') if !self.notice_text().is_empty() => self.spent.close(),
            KeyCode::Char('?' | 'q' | 'S' | 'P' | 'o' | 'm' | 'n' | 'p' | 'b' | 'i') => {
                return false;
            }
            _ => {}
        }
        true
    }

    /// Goes back by one step, and closes the view at last.
    fn leave_used(&mut self) {
        self.spent.reveal.set(true);
        if self.spent.context.take().is_some() {
            return self.spent.grow();
        }
        if self.spent.details.take().is_some() {
            return;
        }
        match self.spent.within.take() {
            Some(within) => self.spent.selected = Some(within),
            None => self.spent.close(),
        }
    }

    fn choose_period(&mut self, period: Period) {
        if self.spent.period != period {
            self.spent.period = period;
            self.spent.column = None;
            self.spent.details_top.set(0);
            self.spent.reveal.set(true);
            self.spent.grow();
        }
    }

    fn show_by(&mut self, by: By) {
        if self.spent.by != by || self.spent.within.is_some() {
            self.spent.by = by;
            self.spent.within = None;
            self.spent.selected = None;
            self.spent.top.set(0);
        }
    }

    fn show_dollars(&mut self, in_dollars: bool) {
        if self.spent.in_dollars != in_dollars {
            self.spent.in_dollars = in_dollars;
            self.spent.reveal.set(true);
            self.spent.grow();
        }
    }

    fn show_shape(&mut self, shape: Shape) {
        self.spent.shape = shape;
        self.spent.reveal.set(true);
    }

    /// Chooses the next column of the chart. Beyond both ends, none is chosen.
    fn move_column(&mut self, step: isize) {
        let count = self.spent.columns.get();
        let last = count.checked_sub(1);
        self.spent.column = match self.spent.column {
            None if step > 0 => last.map(|_| 0),
            None => last,
            Some(column) => {
                let next = column.min(count).checked_add_signed(step);
                next.filter(|next| *next < count)
            }
        };
    }

    fn move_used(&mut self, x: isize, y: isize) {
        if self.spent.details.is_some() {
            scroll(self.spent.details_line(), y);
        } else if self.moves_in_map() {
            self.move_in_map(x, y);
        } else if x != 0 {
            self.move_column(x);
        } else {
            self.select_used(y);
        }
    }

    fn page_used(&mut self, step: isize) {
        if self.spent.details.is_some() {
            scroll(self.spent.details_line(), step);
        } else if !self.moves_in_map() {
            self.select_used(step);
        }
    }

    /// Without a selection, the arrows begin at the largest one.
    fn select_used(&mut self, step: isize) {
        let rows = self.used_rows(&self.used());
        let Some(last) = rows.len().checked_sub(1) else {
            return;
        };
        let selected = self.spent.selected.as_ref();
        let current = rows.iter().position(|row| Some(&row.of) == selected);
        let next = current.map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.spent.selected = Some(rows[next].of.clone());
        self.spent.reveal.set(true);
    }

    fn move_in_map(&mut self, x: isize, y: isize) {
        let tiles = self.spent.tiles.borrow();
        let selected = self.spent.selected.as_ref();
        let current = selected.and_then(|of| tiles.iter().position(|tile| tile.of.contains(of)));
        let next = match current {
            None => Some(0),
            Some(current) => {
                let areas: Vec<_> = tiles.iter().map(|tile| tile.area).collect();
                map::neighbor(&areas, current, (x as i32, y as i32))
            }
        };
        let next = next.and_then(|next| tiles.get(next)?.of.first().cloned());
        drop(tiles);
        self.spent.selected = next.or(self.spent.selected.take());
    }

    fn open_selected(&mut self) {
        let selected = self.spent.selected.clone();
        if self.moves_in_map() {
            let tiles = self.spent.tiles.borrow();
            let is_selected = |of: &Of| Some(of) == selected.as_ref();
            let tile = tiles
                .iter()
                .position(|tile| tile.of.iter().any(is_selected));
            drop(tiles);
            match tile {
                Some(tile) => self.open_tile(tile),
                None => self.move_in_map(1, 0),
            }
            return;
        }
        let rows = self.used_rows(&self.used());
        match rows
            .into_iter()
            .find(|row| Some(&row.of) == selected.as_ref())
        {
            Some(row) => self.open_used(row.of),
            None => self.select_used(0),
        }
    }

    fn open_tile(&mut self, index: usize) {
        let tile = self.spent.tiles.borrow().get(index).cloned();
        let Some(tile) = tile else {
            return;
        };
        if let [of] = tile.of.as_slice() {
            return self.open_used(of.clone());
        }
        // The list shows each of the small ones.
        self.spent.within = tile.within.or(self.spent.within.take());
        self.spent.selected = tile.of.first().cloned();
        self.show_shape(Shape::List);
    }

    /// Shows the tasks of a milestone, or the runs of anything else.
    fn open_used(&mut self, of: Of) {
        if of.has_tasks() {
            self.spent.within = Some(of);
            self.spent.selected = None;
            self.spent.top.set(0);
        } else {
            self.spent.selected = Some(of.clone());
            self.spent.details = Some(of);
            self.spent.details_top.set(0);
        }
        self.spent.grow();
    }

    fn show_used_task(&mut self, task: TaskId) {
        self.uncover_panes();
        self.uncover();
        self.as_graph = false;
        self.select_in_list(Selection::Task(task));
        self.panes.focus(crate::panes::Pane::Details);
    }

    pub(super) fn click_used(&mut self, spot: Spot) -> Vec<Action> {
        match spot {
            Spot::Period(period) => self.choose_period(period),
            Spot::By(by) => self.show_by(by),
            Spot::Shape(shape) => self.show_shape(shape),
            Spot::Dollars(in_dollars) => self.show_dollars(in_dollars),
            Spot::Column(column) => {
                let was_chosen = self.spent.column == Some(column);
                self.spent.column = (!was_chosen).then_some(column);
            }
            Spot::Row(index) => {
                let row = self.used_rows(&self.used()).into_iter().nth(index);
                if let Some(row) = row {
                    self.open_used(row.of);
                }
            }
            Spot::Tile(index) => self.open_tile(index),
        }
        Vec::new()
    }

    /// Whether a click on this changes something.
    pub(super) fn spot_reacts(&self, spot: Spot) -> bool {
        match spot {
            Spot::Period(period) => self.spent.period != period,
            Spot::By(by) => self.spent.by != by || self.spent.within.is_some(),
            Spot::Shape(shape) => self.spent.shape != shape,
            Spot::Dollars(in_dollars) => self.spent.in_dollars != in_dollars,
            Spot::Column(_) | Spot::Row(_) | Spot::Tile(_) => true,
        }
    }

    pub(super) fn wheel_used(&mut self, y: isize) {
        match self.spent.details {
            Some(_) => scroll(self.spent.details_line(), y),
            None => scroll(&self.spent.top, y),
        }
    }
}

#[cfg(test)]
pub mod tests;
