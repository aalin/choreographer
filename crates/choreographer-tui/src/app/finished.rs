//! The list of tasks: what it shows, in which order, and the lines that hide finished tasks.

use super::{App, Selection};
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::graph::{MilestoneId, Progress, Task};
use choreographer_core::protocol::TaskState;
use std::collections::BTreeSet;

/// A part of the list with a heading. In the order in which they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Milestone(MilestoneId),
    /// Tasks without a milestone.
    Rest,
    /// Work that belongs to no task.
    Other,
}

#[derive(Debug, Clone, Copy)]
pub enum Item<'a> {
    Task(&'a Task, &'a TaskState),
    Work(&'a Assignment),
}

impl Item<'_> {
    pub fn selection(&self) -> Selection {
        match self {
            Self::Task(task, _) => Selection::Task(task.id),
            Self::Work(work) => Selection::Work(work.id),
        }
    }

    fn is_finished(&self) -> bool {
        match self {
            Self::Task(_, state) => state.progress == Progress::Satisfied,
            Self::Work(work) => work.state == AssignmentState::Done,
        }
    }
}

/// What the arrows stop at.
#[derive(Debug, Clone, Copy)]
pub enum Row<'a> {
    Item(Item<'a>),
    /// Opens and closes the finished tasks of a section.
    Finished {
        section: Section,
        count: usize,
        is_open: bool,
    },
}

/// A section with everything that is visible below its heading.
pub struct Listed<'a> {
    pub section: Section,
    pub rows: Vec<Row<'a>>,
    pub finished: usize,
    /// How many tasks it has, also those that are not visible.
    pub count: usize,
}

/// Which lines are open, and which one is current.
#[derive(Debug, Default)]
pub struct Finished {
    open: BTreeSet<Section>,
    /// The line at which the user is. The selection stays what the middle pane shows.
    current: Option<Section>,
}

impl Finished {
    /// The user is at a task again.
    pub(super) fn leave(&mut self) {
        self.current = None;
    }
}

impl App {
    /// The list of tasks as it is shown now. The keys and the drawing follow the same order.
    pub fn listed(&self) -> Vec<Listed<'_>> {
        let listed = self.sections().map(|section| self.list(section));
        let listed = listed
            .filter(|listed| listed.count > 0 || matches!(listed.section, Section::Milestone(_)));
        listed.collect()
    }

    fn sections(&self) -> impl Iterator<Item = Section> {
        let milestones = self.plan.graph.milestones.iter();
        let sections = milestones.map(|milestone| Section::Milestone(milestone.id));
        sections.chain([Section::Rest, Section::Other])
    }

    fn items(&self, section: Section) -> Vec<Item<'_>> {
        let milestone = match section {
            Section::Milestone(id) => Some(id),
            Section::Rest => None,
            Section::Other => return self.other_work().map(Item::Work).collect(),
        };
        let tasks = self.plan.graph.tasks.iter().zip(&self.plan.states);
        let tasks = tasks.filter(|(task, _)| task.milestone == milestone);
        tasks.map(|(task, state)| Item::Task(task, state)).collect()
    }

    fn list(&self, section: Section) -> Listed<'_> {
        let items = self.items(section);
        let count = items.len();
        let (finished, open): (Vec<_>, Vec<_>) = items.into_iter().partition(Item::is_finished);
        let is_open = self.finished.open.contains(&section);
        let mut rows: Vec<_> = open.into_iter().map(Row::Item).collect();
        if !finished.is_empty() {
            rows.push(Row::Finished {
                section,
                count: finished.len(),
                is_open,
            });
        }
        // The list never hides what the middle pane shows.
        let shown = finished.iter().filter(|item| {
            let is_selected = self.selection == Some(item.selection());
            is_open || is_selected
        });
        rows.extend(shown.map(|item| Row::Item(*item)));
        Listed {
            section,
            rows,
            finished: finished.len(),
            count,
        }
    }

    /// The line at which the user is, and whether it is open.
    pub fn finished_line(&self) -> Option<(Section, bool)> {
        let current = self.finished.current?;
        let has_finished = self.items(current).iter().any(Item::is_finished);
        has_finished.then(|| (current, self.finished.open.contains(&current)))
    }

    /// The same if the keys act on it, because the list has the focus.
    pub fn focused_line(&self) -> Option<(Section, bool)> {
        let has_focus = self.panes.focused() == crate::panes::Pane::Tasks;
        self.finished_line().filter(|_| has_focus)
    }

    /// Opens or closes the line at which the user is.
    pub(super) fn toggle_line(&mut self) {
        if let Some((section, _)) = self.focused_line() {
            self.tasks_stay.set(None);
            self.toggle_finished(section);
        }
    }

    /// The same with the mouse. The line stays where it is.
    pub(super) fn click_finished(&mut self, section: Section) {
        // Otherwise the list of models would get the next key.
        self.model_list = None;
        self.toggle_finished(section);
        self.finished.current = Some(section);
        self.tasks_stay.set(Some(self.selection));
    }

    fn toggle_finished(&mut self, section: Section) {
        if !self.finished.open.remove(&section) {
            self.finished.open.insert(section);
        }
    }

    /// Opens the line in which this is, because the user came to it from elsewhere.
    pub(super) fn open_finished(&mut self, selection: Selection) {
        let section = self.sections().find(|section| {
            let items = self.items(*section);
            let mut finished = items.iter().filter(|item| item.is_finished());
            finished.any(|item| item.selection() == selection)
        });
        self.finished.open.extend(section);
    }

    /// Moves through the visible rows of the list.
    pub(super) fn select_next(&mut self, step: isize) {
        let line = self.finished_line().map(|(section, _)| section);
        let is_current = |row: &Row<'_>| match row {
            Row::Item(item) => line.is_none() && self.selection == Some(item.selection()),
            Row::Finished { section, .. } => line == Some(*section),
        };
        let listed = self.listed();
        let rows: Vec<_> = listed.iter().flat_map(|listed| &listed.rows).collect();
        let Some(last) = rows.len().checked_sub(1) else {
            return;
        };
        let current = rows.iter().position(|row| is_current(row));
        let next = current.map_or(0, |index| index.saturating_add_signed(step).min(last));
        match *rows[next] {
            Row::Finished { section, .. } => {
                self.finished.current = Some(section);
                self.tasks_stay.set(None);
            }
            Row::Item(item) => {
                let selection = item.selection();
                // It is visible already, so its line stays as it is.
                let open = self.finished.open.clone();
                self.select_in_list(selection);
                self.finished.open = open;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{planned_work, press};
    use crate::app::{Message, View};
    use crate::mouse::Target;
    use crate::panes::Pane;
    use crate::view::tests::{click_at, sized};
    use choreographer_core::graph::TaskId;
    use ratatui::crossterm::event::KeyCode;

    const SIZE: (u16, u16) = (120, 40);
    const LINE: Target = Target::Finished(Section::Rest);

    /// The tasks 1 and 3 are finished, 2 waits for a review and 4 runs.
    fn some_finished() -> App {
        use AssignmentState::{Done, InReview, Running};
        let mut app = planned_work(&[Done, InReview, Done, Running]);
        for index in [0, 2] {
            app.plan.states[index].progress = Progress::Satisfied;
        }
        app
    }

    fn task(id: i64) -> Target {
        Target::Select(Selection::Task(TaskId(id)))
    }

    /// The rows of the list that react to a click, from the top, and where they are.
    fn visible(app: &App) -> Vec<(Target, u16)> {
        sized(app, SIZE.0, SIZE.1);
        let hits = app.hits.borrow();
        let rows = (0..SIZE.1).filter_map(|y| Some((hits.target((5, y).into())?, y)));
        let is_row = |target: &Target| matches!(target, Target::Select(_) | Target::Finished(_));
        let mut rows: Vec<_> = rows.filter(|(target, _)| is_row(target)).collect();
        rows.dedup_by_key(|(target, _)| *target);
        rows
    }

    fn targets(app: &App) -> Vec<Target> {
        visible(app).into_iter().map(|(target, _)| target).collect()
    }

    fn click_row(app: &mut App, target: Target) {
        let rows = visible(app);
        let (_, y) = rows.iter().find(|(one, _)| *one == target).unwrap();
        click_at(app, 5, *y);
    }

    fn enter(app: &mut App) {
        app.update(Message::Key(KeyCode::Enter.into()));
    }

    /// What the user is at in the list.
    fn current(app: &App) -> Target {
        match app.finished_line() {
            Some((section, _)) => Target::Finished(section),
            None => Target::Select(app.selection.unwrap()),
        }
    }

    #[test]
    fn a_line_opens_and_closes_with_the_mouse_and_the_keys() {
        let closed = [task(2), task(4), LINE];
        let open = [task(2), task(4), LINE, task(1), task(3)];
        let mut app = some_finished();
        assert_eq!(targets(&app), closed);
        assert!(sized(&app, SIZE.0, SIZE.1).contains("\u{25b8} 2 finished"));

        let (_, before) = visible(&app)[2];
        click_row(&mut app, LINE);
        assert_eq!(targets(&app), open);
        assert_eq!(visible(&app)[2].1, before, "the line stays there");
        assert_eq!(app.selection, None);
        click_row(&mut app, LINE);
        assert_eq!(targets(&app), closed);

        // The middle pane goes on showing the review, and enter does not open its changes.
        click_row(&mut app, task(2));
        let view = app.view();
        press(&mut app, 'j');
        press(&mut app, 'j');
        press(&mut app, 'k');
        press(&mut app, 'k');
        assert_eq!(current(&app), task(2));
        click_row(&mut app, LINE);
        assert_eq!(targets(&app), open);
        assert!(sized(&app, SIZE.0, SIZE.1).contains(" enter hide finished "));
        enter(&mut app);
        assert_eq!(targets(&app), closed);
        press(&mut app, ' ');
        assert_eq!(targets(&app), open);
        assert_eq!(app.selection, Some(Selection::Task(TaskId(2))));
        assert_eq!((app.view(), app.panes.focused()), (view, Pane::Tasks));

        // With the focus on the middle, the key belongs to what is there.
        press(&mut app, '2');
        enter(&mut app);
        assert_eq!(app.view(), View::Review);
    }

    #[test]
    fn the_arrows_go_through_the_visible_rows() {
        for is_open in [false, true] {
            let mut app = some_finished();
            if is_open {
                click_row(&mut app, LINE);
                app.finished.leave();
            }
            let rows = targets(&app);
            assert_eq!(rows.len(), if is_open { 5 } else { 3 });
            for row in &rows {
                press(&mut app, 'j');
                assert_eq!(current(&app), *row);
                assert_eq!(targets(&app), rows);
            }
            for row in rows.iter().rev().skip(1) {
                press(&mut app, 'k');
                assert_eq!(current(&app), *row);
            }
        }
    }

    #[test]
    fn a_finished_task_from_elsewhere_opens_its_line() {
        let mut linked = some_finished();
        linked.open_task(TaskId(3));
        let mut found = some_finished();
        press(&mut found, '/');
        press(&mut found, '3');
        enter(&mut found);
        for app in [linked, found] {
            assert_eq!(current(&app), task(3));
            assert_eq!(targets(&app).len(), 5);
        }
    }

    #[test]
    fn a_selected_task_that_becomes_finished_stays_visible() {
        let mut app = some_finished();
        click_row(&mut app, task(4));
        app.plan.states[3].progress = Progress::Satisfied;
        let kept = [task(2), LINE, task(4)];
        assert_eq!(targets(&app), kept);
        press(&mut app, 'k');
        press(&mut app, 'j');
        assert_eq!(current(&app), task(4), "the line is current first");
        assert_eq!(targets(&app), kept);
        press(&mut app, 'k');
        press(&mut app, 'k');
        assert_eq!(targets(&app), [task(2), LINE]);

        // The same if the user closes the line around it.
        click_row(&mut app, LINE);
        click_row(&mut app, task(3));
        click_row(&mut app, LINE);
        assert_eq!(targets(&app), [task(2), LINE, task(3)]);
    }
}
