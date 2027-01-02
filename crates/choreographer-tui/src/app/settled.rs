//! The list of what connected agents decided, in the window about them. Nothing waits for it.
//!
//! The daemon sends the list in portions, newest first. After a change, everything that is loaded
//! is read again. The list remembers its entries by their numbers, so that new ones do not move it.

use super::permissions::PermissionList;
use super::{Action, App, View, page, scroll};
use crate::app::Selection;
use crate::app::help::Help;
use crate::mouse::{Area, Target};
use choreographer_core::protocol::Command;
use choreographer_core::question;
use choreographer_core::search::{Hit, Kind};
use choreographer_core::settled::{Settled, SettledId, SettledPage, SettledRead, Subject, Work};
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;
use std::cell::Cell;

pub const MARK: KeyCode = KeyCode::Char('r');
pub const MARK_ALL: KeyCode = KeyCode::Char('a');
pub const NEWEST: KeyCode = KeyCode::Char('G');

/// Older ones are loaded when so few are left below.
const NEAR_END: usize = 10;
/// How many entries a page key moves where the list has the whole window.
const ENTRIES: isize = 5;

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Decisions,
    Permissions,
}

/// The request for a portion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Request {
    #[default]
    None,
    /// It is on its way, and has no number yet.
    Sent,
    Waits(u64),
}

/// The list while the window is open.
#[derive(Debug, Default)]
pub struct Decisions {
    /// Newest first.
    pub entries: Vec<Settled>,
    /// Something has arrived, even if there are no decisions.
    pub is_known: bool,
    /// The daemon has older ones.
    pub has_more: bool,
    /// Why nothing more arrived.
    pub problem: Option<String>,
    request: Request,
    /// The list has changed since it was read.
    is_old: bool,
    /// What has arrived while everything is read again.
    fresh: Option<Vec<Settled>>,
    chosen: Option<SettledId>,
    /// The first visible one, and how many are visible.
    pub top: Cell<Option<SettledId>>,
    pub visible: Cell<usize>,
    /// The newest one that was on the screen.
    pub seen: Cell<Option<SettledId>>,
    /// The first visible line of the chosen one.
    pub scroll: Cell<usize>,
    /// There is only room for the list or for one entry.
    pub is_narrow: Cell<bool>,
    shows_entry: bool,
}

impl Decisions {
    pub fn new() -> Self {
        Self {
            is_old: true,
            ..Self::default()
        }
    }

    fn position(&self, id: Option<SettledId>) -> Option<usize> {
        let id = id?;
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn row(&self) -> usize {
        self.position(self.chosen).unwrap_or(0)
    }

    pub fn chosen(&self) -> Option<&Settled> {
        self.entries.get(self.row())
    }

    /// How many have arrived above what the user has seen.
    pub fn newer(&self) -> usize {
        let Some(seen) = self.seen.get() else {
            return 0;
        };
        self.entries.iter().filter(|entry| entry.id > seen).count()
    }

    /// The first visible row if so many have room. The chosen one is always visible.
    pub fn first(&self, visible: usize) -> usize {
        let row = self.row();
        let first = self.position(self.top.get()).unwrap_or(0);
        // New ones stay above, also if everything had room before.
        let last = self.entries.len().saturating_sub(visible).max(self.newer());
        let first = first.min(last);
        first.clamp((row + 1).saturating_sub(visible.max(1)), row)
    }

    /// Whether the window has only the chosen entry.
    pub fn covers_list(&self) -> bool {
        self.is_narrow.get() && self.shows_entry
    }

    pub fn is_loading(&self) -> bool {
        self.request != Request::None && self.fresh.is_none()
    }

    /// The list has changed.
    pub(super) fn changed(&mut self) {
        self.is_old = true;
        self.problem = None;
    }

    /// Whether to ask for a portion now, and what it has to follow.
    fn asks(&mut self) -> Option<Option<SettledId>> {
        if self.request != Request::None || self.problem.is_some() {
            return None;
        }
        let before = if let Some(fresh) = &self.fresh {
            fresh.last().map(|entry| entry.id)
        } else if std::mem::take(&mut self.is_old) {
            self.fresh = Some(Vec::new());
            None
        } else {
            let first = self.position(self.top.get()).unwrap_or(0);
            let end = (first + self.visible.get()).max(self.row() + 1);
            let is_near = end + NEAR_END >= self.entries.len();
            let last = self.entries.last().filter(|_| self.has_more && is_near);
            Some(last?.id)
        };
        self.request = Request::Sent;
        Some(before)
    }

    pub(super) fn requested(&mut self, request: Option<u64>) {
        self.request = request.map_or(Request::None, Request::Waits);
    }

    /// Returns whether this was the answer to a request for a portion, which failed.
    pub(super) fn failed(&mut self, request: u64, problem: Option<&str>) -> bool {
        let problem = problem.filter(|_| self.request == Request::Waits(request));
        if let Some(problem) = problem {
            self.request = Request::None;
            self.fresh = None;
            self.problem = Some(problem.into());
        }
        problem.is_some()
    }

    pub(super) fn disconnected(&mut self) {
        self.request = Request::None;
        self.fresh = None;
        self.changed();
    }

    /// Returns whether the portion was asked for by this window.
    fn arrived(&mut self, request: u64, page: SettledPage) -> bool {
        if self.request != Request::Waits(request) {
            return false;
        }
        self.request = Request::None;
        self.is_known = true;
        let Some(mut fresh) = self.fresh.take() else {
            self.entries.extend(page.entries);
            self.has_more = page.has_more;
            return true;
        };
        fresh.extend(page.entries);
        let end = self.entries.last().map(|entry| entry.id);
        let has_all = end.is_none_or(|end| fresh.last().is_some_and(|last| last.id <= end));
        if has_all || !page.has_more {
            self.entries = fresh;
            self.has_more = page.has_more;
            self.chosen = self.chosen().map(|entry| entry.id);
        } else {
            self.fresh = Some(fresh);
        }
        true
    }

    fn choose(&mut self, row: usize) {
        let last = self.entries.len().saturating_sub(1);
        let chosen = self.entries.get(row.min(last)).map(|entry| entry.id);
        if self.chosen != chosen {
            self.chosen = chosen;
            self.scroll.set(0);
        }
    }
}

impl App {
    /// How many decisions of connected agents the user has not read.
    pub fn new_decisions(&self) -> usize {
        self.unread_settled
    }

    fn decided_list(&mut self) -> Option<&mut Decisions> {
        self.permission_list
            .as_mut()
            .map(|list| &mut list.decisions)
    }

    /// Opens the window at the decisions, also if a permission is requested.
    pub(super) fn open_decisions(&mut self) {
        self.open_permissions();
        if let Some(list) = &mut self.permission_list {
            list.show(Tab::Decisions);
        }
    }

    pub(super) fn settled_changed(&mut self, unread: usize) {
        self.unread_settled = unread;
        if let Some(decisions) = self.decided_list() {
            decisions.changed();
        }
    }

    /// What the open list needs to know now.
    pub(super) fn ask_decisions(&mut self) -> Option<Command> {
        let list = self.permission_list.as_mut();
        let list = list.filter(|list| list.tab == Tab::Decisions)?;
        let before = list.decisions.asks()?;
        Some(Command::ListSettled {
            path: self.path.clone(),
            before,
        })
    }

    pub fn decisions_requested(&mut self, request: Option<u64>) {
        if let Some(decisions) = self.decided_list() {
            decisions.requested(request);
        }
    }

    pub(super) fn decisions_arrived(&mut self, request: u64, page: SettledPage) {
        let unread = page.unread;
        if self
            .decided_list()
            .is_some_and(|decisions| decisions.arrived(request, page))
        {
            self.unread_settled = unread;
        }
    }

    /// The keys while the window shows the decisions. The others are those of the whole window.
    pub(super) fn decision_key(&mut self, key: KeyCode) -> Vec<Action> {
        let Some(decisions) = self.decided_list() else {
            return Vec::new();
        };
        let covers = decisions.covers_list();
        let is_list = decisions.is_narrow.get() && !covers;
        match key {
            KeyCode::Down | KeyCode::Char('j') => self.move_decision(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_decision(-1),
            KeyCode::PageDown if is_list => self.move_decision(ENTRIES),
            KeyCode::PageUp if is_list => self.move_decision(-ENTRIES),
            KeyCode::PageDown | KeyCode::PageUp => scroll(&decisions.scroll, page(key)),
            KeyCode::Enter if is_list => self.show_entry(true),
            KeyCode::Enter => return self.go_to_decision(),
            KeyCode::Esc if covers => self.show_entry(false),
            KeyCode::Esc => self.permission_list = None,
            NEWEST => {
                decisions.choose(0);
                decisions.top.set(None);
            }
            MARK => {
                let unread = decisions.chosen().filter(|entry| !entry.is_read);
                if let Some(id) = unread.map(|entry| entry.id) {
                    return self.mark_read(SettledRead::One(id));
                }
            }
            MARK_ALL => {
                let seen = decisions.seen.get();
                if let Some(seen) = seen.filter(|_| self.unread_settled > 0) {
                    return self.mark_read(SettledRead::UpTo(seen));
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// The daemon tells all clients, and the list is read again then.
    fn mark_read(&mut self, read: SettledRead) -> Vec<Action> {
        self.send(|path| Command::MarkSettledRead { path, read })
    }

    fn move_decision(&mut self, step: isize) {
        if let Some(decisions) = self.decided_list() {
            decisions.choose(decisions.row().saturating_add_signed(step));
        }
    }

    /// Switches between the list and an entry, if only one of them has room.
    fn show_entry(&mut self, shows: bool) {
        if let Some(list) = &mut self.permission_list {
            list.decisions.shows_entry = shows && !list.decisions.entries.is_empty();
            list.has_new_place();
        }
    }

    /// The wheel scrolls what is below the pointer.
    pub(super) fn wheel_decisions(&mut self, area: Option<Area>, step: isize) {
        match area {
            Some(Area::Decision) => {
                if let Some(decisions) = self.decided_list() {
                    scroll(&decisions.scroll, step * super::WHEEL);
                }
            }
            _ => self.move_decision(step),
        }
    }

    pub(super) fn click_decision(&mut self, target: Option<Target>) {
        let Some(Target::Decision(id)) = target else {
            return;
        };
        if let Some(decisions) = self.decided_list()
            && let Some(row) = decisions.position(Some(id))
        {
            decisions.choose(row);
            self.show_entry(true);
        }
    }

    /// Shows a row at the top. The chosen one stays visible.
    pub(super) fn show_decision_row(&mut self, row: usize) {
        let Some(decisions) = self.decided_list() else {
            return;
        };
        let visible = decisions.visible.get().max(1);
        let first = row.min(decisions.entries.len().saturating_sub(visible));
        let top = decisions.entries.get(first).map(|entry| entry.id);
        decisions.choose(decisions.row().clamp(first, first + visible - 1));
        decisions.top.set(top);
    }

    /// Closes the window and shows what the chosen decision was about.
    fn go_to_decision(&mut self) -> Vec<Action> {
        let Some(entry) = self.decided_list().and_then(|list| list.chosen()).cloned() else {
            return Vec::new();
        };
        match &entry.subject {
            Subject::WorkerQuestion { work, .. } | Subject::FinishedWork { work, .. } => {
                self.go_to_work(work, false);
            }
            Subject::Approach { work, .. } => self.go_to_work(work, true),
            Subject::IdeaQuestion { idea, .. } => {
                if self.ideas.find(*idea).is_none() {
                    self.notice = Some(texts::notices::IDEA_GONE.into());
                    return Vec::new();
                }
                self.permission_list = None;
                self.help = Help::Closed;
                if !self.ideas.is_open() {
                    self.open_ideas();
                }
                self.open_idea(Some(*idea));
            }
            Subject::PlannerQuestion { question } => {
                self.permission_list = None;
                return self.open_text(&Hit {
                    kind: Kind::Conversation,
                    id: question.0,
                    task: None,
                    assignment: None,
                    at: entry.at,
                    passage: question::title(&entry.parts),
                    marks: Vec::new(),
                });
            }
        }
        Vec::new()
    }

    fn go_to_work(&mut self, work: &Work, is_approach: bool) {
        // The work itself, or else what another attempt has made of its task.
        let tasks = work.tasks.iter().copied();
        let mut tasks = tasks.filter(|task| self.plan.graph.task(*task).is_some());
        let is_known = |id| self.assignments.iter().any(|work| work.id == id);
        let selection = match self.selection_of(work.assignment) {
            Selection::Work(id) => {
                let task = tasks.next().map(Selection::Task);
                task.or(is_known(id).then_some(Selection::Work(id)))
            }
            task => Some(task),
        };
        let Some(selection) = selection else {
            self.notice = Some(texts::notices::TASK_GONE.into());
            return;
        };
        self.permission_list = None;
        self.go_to_found(selection);
        if is_approach && self.shows_details() && self.views().contains(&View::Approach) {
            self.show_view(View::Approach);
        }
    }
}

impl PermissionList {
    pub(super) fn show(&mut self, tab: Tab) {
        self.tab = tab;
        self.asks = None;
        self.has_new_place();
    }
}

#[cfg(test)]
mod tests;
