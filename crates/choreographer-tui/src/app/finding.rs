//! The search: what can be found, which result is chosen, and going there. Tasks are found here and
//! at once. The daemon finds all other texts, and they arrive below the tasks.

use super::help::Help;
use super::{Action, App, Pressed, PressedOn, Selection, View};
use crate::board::{Cards, Column};
use crate::editor::Editor;
use crate::find::{Entry, Found, Query};
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::view::find::heights;
use crate::view::state::{self, State};
use choreographer_core::protocol::Command;
use choreographer_core::queue::Queue;
use choreographer_core::search::{Hit, Kind};
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::cell::Cell;
use std::collections::BTreeMap;

/// How many tasks are remembered. The current one is not offered.
const RECENT: usize = 6;
/// How many results a page key moves.
const PAGE: isize = 5;

/// Whether a state is meant by a word.
type Means = fn(&State) -> bool;

/// The words that limit the results to a state: the titles of the board, and what the states say.
const STATES: [(&str, Means); 17] = [
    ("running", |state| {
        Column::of(state) == Some(Column::Working)
    }),
    ("working", |state| {
        Column::of(state) == Some(Column::Working)
    }),
    ("resolving", |state| *state == State::ResolvesConflicts),
    ("conflicts", |state| *state == State::ResolvesConflicts),
    ("fixing", |state| {
        matches!(state, State::FixesChecksAfterMerge | State::FixesCheck)
    }),
    ("fixing checks", |state| {
        *state == State::FixesChecksAfterMerge
    }),
    ("after merge", |state| {
        *state == State::FixesChecksAfterMerge
    }),
    ("failed check", |state| *state == State::FixesCheck),
    ("next", |state| Column::of(state) == Some(Column::Next)),
    ("on hold", |state| Column::of(state) == Some(Column::OnHold)),
    ("paused", |state| {
        matches!(state, State::WorkPaused(_) | State::WorkPausing)
    }),
    ("needs you", |state| {
        Column::of(state) == Some(Column::NeedsYou)
    }),
    ("review", |state| {
        matches!(
            state,
            State::NeedsReview | State::WaitsForReviewer | State::AgentReviews
        )
    }),
    ("failed", |state| *state == State::Failed),
    ("merged", |state| *state == State::Done),
    ("done", |state| *state == State::Done),
    ("cancelled", |state| *state == State::Cancelled),
];

/// A result as it is shown now.
#[derive(Debug)]
pub struct Row {
    pub selection: Selection,
    /// Work outside of the plan has none.
    pub number: Option<i64>,
    pub title: String,
    pub state: State,
    pub found: Found,
}

/// What the user can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Show(Selection),
    /// A text that the daemon found.
    Text(Kind, i64),
}

impl Goal {
    pub fn of(hit: &Hit) -> Self {
        Self::Text(hit.kind, hit.id)
    }
}

#[derive(Debug)]
pub struct Find {
    pub editor: Editor,
    /// The text that the rows belong to.
    text: Option<String>,
    pub rows: Vec<Row>,
    /// The other texts, grouped by kind. They stay visible until those for a new text arrive.
    pub hits: Vec<Hit>,
    /// The texts that the daemon was asked for last, and that it answered last.
    asked: Option<String>,
    answered: Option<String>,
    /// It stays the same when the plan changes.
    pub chosen: Option<Goal>,
    /// The word in the text that means a state.
    pub state: Option<&'static str>,
    /// The first visible row.
    pub top: Cell<usize>,
    /// How many lines were visible.
    pub visible: Cell<usize>,
}

impl Find {
    pub fn is_empty(&self) -> bool {
        self.editor.text().trim().is_empty()
    }

    fn move_by(&mut self, step: isize) {
        let mut goals: Vec<_> = self
            .rows
            .iter()
            .map(|row| Goal::Show(row.selection))
            .collect();
        // What belongs to an older text is about to disappear.
        if !self.is_waiting() {
            goals.extend(self.hits.iter().map(Goal::of));
        }
        let Some(last) = goals.len().checked_sub(1) else {
            return;
        };
        let current = goals.iter().position(|goal| Some(*goal) == self.chosen);
        let next = current.map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.chosen = Some(goals[next]);
    }

    /// Shows a line at the top, or the next one with which a result starts. The chosen result
    /// stays visible, so another one is chosen if that has to be.
    pub(super) fn show_line(&mut self, line: usize) {
        let items = heights(self);
        let mut count = 0;
        let mut starts = Vec::with_capacity(items.len());
        for (_, height) in &items {
            starts.push(count);
            count += height;
        }
        let line = line.min(count.saturating_sub(self.visible.get()));
        let Some(top) = starts.iter().position(|start| *start >= line) else {
            return;
        };
        self.top.set(top);
        let bottom = starts[top] + self.visible.get();
        let is_visible = |index: &usize| {
            // The heading above a result is shown with it.
            let has_heading = *index > 0 && items[index - 1].0.is_none();
            let (goal, height) = items[*index];
            goal.is_some()
                && index - usize::from(has_heading) >= top
                && starts[*index] + height <= bottom
        };
        let chosen = items
            .iter()
            .position(|(goal, _)| goal.is_some() && *goal == self.chosen);
        let chosen = chosen.unwrap_or(0);
        let visible = (0..items.len()).filter(is_visible);
        if let Some(next) = visible.min_by_key(|index| index.abs_diff(chosen)) {
            self.chosen = items[next].0;
        }
    }

    /// Whether the daemon has not answered for the current text.
    pub fn is_waiting(&self) -> bool {
        !self.is_empty() && self.answered != self.text
    }

    /// Asks again for what was not answered, because the connection was lost.
    pub(super) fn ask_again(&mut self) {
        self.asked.clone_from(&self.answered);
    }
}

/// Some keyboards need shift for this key.
pub(super) fn opens_find(key: KeyEvent) -> bool {
    let others = KeyModifiers::CONTROL | KeyModifiers::ALT;
    key.code == KeyCode::Char('/') && !key.modifiers.intersects(others)
}

impl App {
    /// Opens the search above everything else, which stays as it is.
    pub(super) fn open_find(&mut self) {
        self.find = Some(Find {
            editor: Editor::new(""),
            text: None,
            rows: Vec::new(),
            hits: Vec::new(),
            asked: None,
            answered: None,
            chosen: None,
            state: None,
            top: Cell::new(0),
            visible: Cell::new(0),
        });
    }

    fn close_find(&mut self) {
        self.find = None;
        self.choices.appear();
    }

    pub(super) fn remember_selection(&mut self) {
        if let Some(now) = self.selection
            && self.recent.first() != Some(&now)
        {
            self.recent.retain(|one| *one != now);
            self.recent.insert(0, now);
            self.recent.truncate(RECENT);
        }
    }

    /// Everything that can be found. What matters most comes first, and what is over last.
    fn findable(&self) -> Vec<Row> {
        let row = |selection, state| {
            let (number, title) = match selection {
                Selection::Task(id) => (Some(id.0), &self.plan.graph.task(id)?.title),
                Selection::Work(id) => {
                    let mut works = self.assignments.iter();
                    (None, &works.find(|work| work.id == id)?.title)
                }
            };
            Some(Row {
                selection,
                number,
                title: title.clone(),
                state,
                found: Found::default(),
            })
        };
        let cards = Cards::of(self.known());
        let cards = Column::BY_URGENCY.map(|column| cards.column(column).to_vec());
        let cards = cards.into_iter().flatten();
        let mut rows: Vec<_> = cards
            .filter_map(|card| row(card.subject, card.state))
            .collect();
        // The board does not show what was cancelled.
        let queue = Queue::new(self.known());
        let tasks = self.plan.graph.tasks.iter().filter_map(|task| {
            let state = self.state_of(&queue, task.id)?;
            Some((Selection::Task(task.id), state))
        });
        let works = self.other_work();
        let works =
            works.map(|work| (Selection::Work(work.id), state::of_work(self.known(), work)));
        let cancelled = tasks
            .chain(works)
            .filter(|(_, state)| Column::of(state).is_none());
        rows.extend(cancelled.filter_map(|(selection, state)| row(selection, state)));
        rows
    }

    /// What is offered without a text: what the user looked at, what runs, and what comes next.
    fn offered(&self, rows: &[Row]) -> Vec<Selection> {
        let recent = self.recent.iter().map(|one| self.current(*one));
        let recent = recent.filter(|one| Some(*one) != self.selection);
        let going = rows.iter().filter(|row| {
            let column = Column::of(&row.state);
            !matches!(column, None | Some(Column::OnHold | Column::Done))
        });
        let going = going.map(|row| row.selection);
        let going = going.filter(|one| Some(*one) != self.selection);
        recent.chain(going).collect()
    }

    /// Work can become part of the plan.
    fn current(&self, selection: Selection) -> Selection {
        match selection {
            Selection::Work(id) => self.selection_of(id),
            task @ Selection::Task(_) => task,
        }
    }

    /// Finds again what the text means. As long as the text is the same, all results keep their
    /// order, and new ones come at the end. So nothing moves away just before the user chooses it.
    pub(super) fn refresh_find(&mut self) {
        let Some(mut find) = self.find.take() else {
            return;
        };
        let text = find.editor.text();
        let is_new = find.text.as_ref() != Some(&text);
        let query = Query::new(&text, &STATES.map(|(name, _)| name));
        let mut rows = self.findable();
        let mut order = Vec::new();
        if !is_new {
            order.extend(find.rows.iter().map(|row| self.current(row.selection)));
        }
        if query.is_empty() {
            order.extend(self.offered(&rows));
        } else {
            let mut ranked = Vec::new();
            for row in &mut rows {
                let states = STATES.iter().filter(|(_, means)| means(&row.state));
                let states: Vec<_> = states.map(|(name, _)| *name).collect();
                let description = match row.selection {
                    Selection::Task(id) => self.plan.graph.task(id).map(|task| &task.description),
                    Selection::Work(_) => None,
                };
                let entry = Entry {
                    number: row.number,
                    title: &row.title,
                    text: description.map_or("", |text| text),
                    states: &states,
                };
                if let Some(found) = query.find(&entry) {
                    ranked.push((found.rank, row.selection));
                    row.found = found;
                }
            }
            ranked.sort_by_key(|(rank, _)| *rank);
            order.extend(ranked.into_iter().map(|(_, selection)| selection));
        }
        let mut places = BTreeMap::new();
        for (place, selection) in order.into_iter().enumerate() {
            places.entry(key_of(selection)).or_insert(place);
        }
        rows.retain(|row| places.contains_key(&key_of(row.selection)));
        rows.sort_by_key(|row| places[&key_of(row.selection)]);

        if is_new {
            find.chosen = rows.first().map(|row| Goal::Show(row.selection));
            find.top.set(0);
            if query.is_empty() {
                find.hits.clear();
            }
        } else if let Some(Goal::Show(chosen)) = find.chosen {
            let chosen = self.current(chosen);
            let is_there = rows.iter().any(|row| row.selection == chosen);
            find.chosen = is_there.then_some(Goal::Show(chosen));
            if !is_there {
                self.notice = Some(texts::notices::CHOSEN_TASK_GONE.into());
            }
        }
        find.rows = rows;
        find.state = query.state();
        find.text = Some(text);
        self.find = Some(find);
    }

    /// Asks the daemon for the other texts, once for each text that the user types.
    pub(super) fn search_texts(&mut self) -> Option<Command> {
        let path = self.path.clone();
        let find = self.find.as_mut().filter(|find| !find.is_empty())?;
        if find.asked == find.text {
            return None;
        }
        find.asked.clone_from(&find.text);
        let text = find.text.clone()?;
        Some(Command::Search { path, text })
    }

    /// Shows what the daemon found, unless the user has typed something else since. The tasks above
    /// stay where they are.
    pub(super) fn texts_found(&mut self, text: String, hits: Vec<Hit>) {
        let Some(find) = &mut self.find else {
            return;
        };
        if find.editor.text() != text || find.answered.as_ref() == Some(&text) {
            return;
        }
        find.answered = Some(text);
        find.hits = hits;
        // The scrollbar can have led to a text that was found for the text before.
        let is_gone = matches!(find.chosen, Some(Goal::Text(..)))
            && !find
                .hits
                .iter()
                .any(|hit| Some(Goal::of(hit)) == find.chosen);
        if find.rows.is_empty() || is_gone {
            let first = find.rows.first().map(|row| Goal::Show(row.selection));
            find.chosen = first.or_else(|| find.hits.first().map(Goal::of));
        }
    }

    pub(super) fn find_paste(&mut self, text: &str) {
        if let Some(find) = &mut self.find {
            find.editor.insert(&text.replace(char::is_control, " "));
        }
    }

    pub(super) fn find_key(&mut self, key: KeyEvent) -> Vec<Action> {
        let Some(find) = &mut self.find else {
            return Vec::new();
        };
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return match find.editor.selected_text() {
                Some(text) => self.copy(&text),
                None => vec![Action::Quit],
            };
        }
        self.notice = None;
        match key.code {
            KeyCode::Esc => self.close_find(),
            KeyCode::Enter => {
                if let Some(chosen) = find.chosen {
                    return self.go_to(chosen);
                }
            }
            KeyCode::Down => find.move_by(1),
            KeyCode::Up => find.move_by(-1),
            KeyCode::PageDown => find.move_by(PAGE),
            KeyCode::PageUp => find.move_by(-PAGE),
            _ => find.editor.key(key),
        }
        Vec::new()
    }

    pub(super) fn find_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        let Some(find) = &mut self.find else {
            return Vec::new();
        };
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                self.selects_text = area == Some(Area::FindText);
                if self.selects_text {
                    find.editor.click(position, false);
                    return Vec::new();
                }
                self.pressed = Some(Pressed {
                    position,
                    area,
                    on: PressedOn::Target(target),
                });
            }
            MouseEventKind::Drag(MouseButton::Left) if self.selects_text => {
                find.editor.click(position, true);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                // The key can have come while the mouse held something else.
                self.panes.release();
                self.selects_text = false;
                let pressed = self.pressed.take();
                let Some(pressed) = pressed.filter(|pressed| pressed.position == position) else {
                    return Vec::new();
                };
                match (pressed.on, target) {
                    (PressedOn::Target(before), now) if before != now => {}
                    (_, Some(Target::Found(goal))) => return self.go_to(goal),
                    (_, Some(Target::Key(key))) => return self.find_key(key),
                    _ if pressed.area.is_none() => self.close_find(),
                    _ => {}
                }
            }
            MouseEventKind::ScrollDown => find.move_by(1),
            MouseEventKind::ScrollUp => find.move_by(-1),
            _ => {}
        }
        Vec::new()
    }

    fn go_to(&mut self, goal: Goal) -> Vec<Action> {
        let Goal::Text(kind, id) = goal else {
            if let Goal::Show(selection) = goal {
                self.go_to_found(selection);
            }
            return Vec::new();
        };
        let hits = self.find.as_ref().map_or(&[][..], |find| &find.hits);
        let hit = hits.iter().find(|hit| (hit.kind, hit.id) == (kind, id));
        match hit.cloned() {
            Some(hit) => self.open_text(&hit),
            None => Vec::new(),
        }
    }

    /// Selects a result where the user is, if it is visible there, or else in the list.
    pub(super) fn go_to_found(&mut self, selection: Selection) {
        self.find = None;
        self.help = Help::Closed;
        self.after = None;
        self.leave();
        self.leave_choice();
        self.spent.close();
        self.close_ideas();
        if self.board.is_open() {
            let cards = Cards::of(self.known());
            if cards.find(Some(selection)).is_some() {
                self.uncover();
                self.select(selection);
                self.board.open(&cards, Some(selection));
                return;
            }
            self.board.close();
        } else if self.shows_details()
            && self.view() == View::Graph
            && let Selection::Task(task) = selection
            && self.graph_layout().node(task).is_some()
        {
            self.select(selection);
            return;
        }
        self.as_graph = false;
        self.select_in_list(selection);
        self.panes.show(Pane::Details);
    }
}

/// Something with an order, to look it up.
fn key_of(selection: Selection) -> (bool, i64) {
    match selection {
        Selection::Task(id) => (false, id.0),
        Selection::Work(id) => (true, id.0),
    }
}

#[cfg(test)]
mod tests;
