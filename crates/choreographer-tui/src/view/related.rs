//! The lists of tasks that belong to the shown one. Each row leads to its task.

use super::state::{Colored, State};
use super::{SELECTED, cut, preview, wrap, wrap_lines};
use crate::app::App;
use crate::app::related::{List, Related, Row};
use crate::selection::decoration;
use crate::theme;
use choreographer_core::image::Image;
use choreographer_texts::tui as texts;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;

/// Below this width, the words of a state have a line of their own.
const NARROW: usize = 44;
/// Enough for the words of nearly all states. Only reasons are longer.
const WORDS: usize = 27;
/// Shows that a row leads somewhere, also without colors.
const ARROW: &str = "\u{2192}";

/// A line, and what a click on it does.
pub type Linked = (Line<'static>, Option<Row>);

pub fn list_lines(app: &App, related: &Related, width: usize) -> Vec<Linked> {
    let selected = app.related_row();
    let words = |state: &Option<State>| match state {
        Some(state) => state.words(),
        None => "not in the plan yet".into(),
    };
    let columns = related.tasks.iter();
    let columns = columns.map(|(_, state)| Span::raw(words(state)).width());
    // Short rows look like a table.
    let column = columns.max().unwrap_or(0).min(WORDS.max(width / 3));
    let mut lines = Vec::new();
    for (id, state) in &related.tasks {
        let row = Row::Task(related.list, *id);
        let is_selected = selected == Some(row);
        let (symbol, color) = match state {
            Some(state) => (state.symbol(), state.color()),
            None => (" ", theme::SECONDARY),
        };
        let title = app.shown_graph().task(*id).map_or("", |task| &task.title);
        let title = format!("{} {title}", id.0);
        let title = |room: usize| {
            let title = cut(&title, room);
            let padding = room.saturating_sub(Span::raw(&title).width());
            let title = title + &" ".repeat(padding);
            match state {
                Some(state) if state.is_over() => title.fg(theme::SECONDARY),
                _ => title.into(),
            }
        };
        let mark = || mark(is_selected);
        let mut add = |spans| lines.push((style(Line::from(spans), is_selected), Some(row)));
        let arrow = decoration(format!(" {ARROW}").fg(theme::KEY));
        let symbol = format!("{symbol} ").fg(color);
        if width < NARROW {
            add(vec![mark(), symbol, title(width.saturating_sub(5)), arrow]);
            // The words start below the title.
            let room = width.saturating_sub(5);
            // A reason can be long.
            for words in wrap(&cut(&words(state), room * 2), room) {
                add(vec![mark(), "  ".into(), words.fg(color)]);
            }
            continue;
        }
        let words = cut(&words(state), column);
        let words = format!("{words:column$}  ").fg(color);
        let title = title(width - column - 7);
        add(vec![mark(), symbol, words, title, arrow]);
    }
    if related.can_fold {
        let row = Row::Fold(related.list);
        let is_selected = selected == Some(row);
        let text = match related.hidden.len() {
            0 => texts::key_hints::SHOW_FEWER.into(),
            count => {
                let states = related.hidden.iter().flatten();
                match states.filter(|state| **state == State::Done).count() {
                    0 => format!("+{count} more"),
                    done if done == count => format!("+{count} more, all done"),
                    done => format!("+{count} more, {done} done"),
                }
            }
        };
        let text = cut(&format!("  {text}"), width.saturating_sub(1)).fg(theme::KEY);
        let line = Line::from(vec![mark(is_selected), text]);
        lines.push((style(line, is_selected), Some(row)));
    }
    if related.list == List::WaitsFor {
        let text = texts::task::SAME_CODE;
        let text = wrap_lines(text, width, Style::new()).into_iter();
        lines.extend(text.map(|line| (line, None)));
    }
    lines
}

/// Asks whether to remove an image. It is next to the name.
const REMOVE: &str = " \u{2717} ";

/// The columns for an image and its name: without the mark in front of them and the button.
pub fn image_room(width: usize) -> usize {
    width.saturating_sub(6)
}

/// The images of a task. A click on one opens it, and [`remove_button`] is where the button is.
pub fn image_lines(app: &App, images: &[Image], width: usize) -> Vec<Linked> {
    let selected = app.related_row();
    let room = image_room(width);
    let mut lines = Vec::new();
    for image in images {
        let row = Row::Image(image.id);
        let is_selected = selected == Some(row);
        let mut all = preview::rows(app, image, room);
        let remove = REMOVE.fg(theme::KEY).bg(theme::BUTTON);
        all.push(Line::from(vec![
            preview::name(app, image, room),
            decoration(" "),
            decoration(remove),
        ]));
        lines.extend(all.into_iter().map(|mut line| {
            line.spans.insert(0, mark(is_selected));
            (style(line, is_selected), Some(row))
        }));
    }
    lines
}

/// The columns of the button that removes an image, if this line has it.
pub fn remove_button(line: &Line<'_>) -> Option<Range<u16>> {
    let last = line.spans.last().filter(|last| last.content == REMOVE)?;
    let end = line.width() as u16;
    Some(end - last.width() as u16..end)
}

/// Loads the images of a task that are near to the visible lines.
pub fn place_images(
    app: &App,
    images: &[Image],
    width: usize,
    lines: &[Linked],
    visible: &Range<usize>,
) {
    for image in images {
        let is_row = |line: &Linked| line.1 == Some(Row::Image(image.id));
        let first = lines.iter().position(is_row);
        if let Some((first, last)) = first.zip(lines.iter().rposition(is_row)) {
            preview::place(app, image, image_room(width), &(first..last + 1), visible);
        }
    }
}

fn mark(is_selected: bool) -> Span<'static> {
    decoration(if is_selected { SELECTED } else { " " }.fg(theme::ACCENT))
}

fn style(line: Line<'static>, is_selected: bool) -> Line<'static> {
    if is_selected {
        line.bold().bg(theme::SELECTED)
    } else {
        line.bg(theme::RAISED)
    }
}

/// Moves the text so that the selected row is visible, after the keys have selected it.
pub fn reveal(app: &App, lines: &[Linked], area: Rect) {
    if !app.trail.reveal.take() {
        return;
    }
    let row = app.related_row();
    let is_row = |line: &Linked| line.1.is_some() && line.1 == row;
    let Some(start) = lines.iter().position(is_row) else {
        return;
    };
    let end = start
        + lines[start..]
            .iter()
            .take_while(|line| is_row(line))
            .count();
    // The title of the list is worth seeing, too.
    let start = match lines[start - start.min(1)].1 {
        None => start - start.min(1),
        Some(_) => start,
    };
    let least = end.saturating_sub(area.height.into());
    let first = app.details_scroll.get().max(least).min(start.max(least));
    app.details_scroll.set(first);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::related::Trail;
    use crate::app::scrollbars::Scrolled;
    use crate::app::tests::{event, press};
    use crate::app::{Message, Selection, View};
    use crate::board::tests::{hold, planned, work};
    use crate::mouse::Target;
    use crate::panes::Pane;
    use crate::view::tests::{button, cells, click_at, sized};
    use choreographer_core::assignment::AssignmentState::{Done, Failed, Running};
    use choreographer_core::graph::{Author, Proposal, ProposalId, TaskId};
    use choreographer_core::protocol::Event;
    use ratatui::crossterm::event::KeyCode;

    const WIDE: (u16, u16) = (200, 60);
    const SIZES: [(u16, u16); 4] = [WIDE, (120, 40), (80, 24), (50, 24)];

    fn key(app: &mut App, code: KeyCode) {
        app.update(Message::Key(code.into()));
    }

    /// Selects a task like a click in the list of tasks, and shows its instructions.
    fn open(app: &mut App, task: i64) {
        app.panes.focus(Pane::Tasks);
        app.update(Message::Key(KeyCode::Null.into()));
        let selection = Selection::Task(TaskId(task));
        let (x, y) = find(app, WIDE, Target::Select(selection));
        click_at(app, x, y);
        instructions(app);
        assert_eq!(app.selected_id(), Some(TaskId(task)));
    }

    fn instructions(app: &mut App) {
        while app.view() != View::Instructions {
            press(app, 'v');
        }
    }

    /// The first cell that does this.
    fn find(app: &App, size: (u16, u16), target: Target) -> (u16, u16) {
        let shown = sized(app, size.0, size.1);
        let hits = app.hits.borrow();
        let mut cells = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        let found = cells.find(|place| hits.target((*place).into()) == Some(target));
        found.unwrap_or_else(|| panic!("no {target:?} in\n{shown}"))
    }

    fn click_row(app: &mut App, size: (u16, u16), row: Row) {
        let (x, y) = find(app, size, Target::Related(row));
        click_at(app, x, y);
    }

    fn needs(task: i64) -> Row {
        Row::Task(List::Needs, TaskId(task))
    }

    /// The rows that are visible, from top to bottom.
    fn rows(app: &App, size: (u16, u16)) -> Vec<Row> {
        sized(app, size.0, size.1);
        let hits = app.hits.borrow();
        let mut rows: Vec<Row> = Vec::new();
        for y in 0..size.1 {
            let targets = (0..size.0).filter_map(|x| hits.target((x, y).into()));
            let mut found = targets.filter_map(|target| match target {
                Target::Related(row) => Some(row),
                _ => None,
            });
            rows.extend(found.next().filter(|row| rows.last() != Some(row)));
        }
        rows
    }

    fn selected(app: &App) -> i64 {
        app.selected_id().unwrap().0
    }

    /// 5 needs 1 to 4, which are done, running, failed and on hold. 6 needs 5.
    fn sample() -> App {
        let mut app = planned(&[&[], &[], &[], &[], &[1, 2, 3, 4], &[5]]);
        work(&mut app, 1, Done);
        work(&mut app, 2, Running);
        work(&mut app, 3, Failed);
        hold(&mut app, 4, "until Monday");
        app
    }

    #[test]
    fn needed_tasks_show_their_state_at_every_size() {
        let mut app = sample();
        open(&mut app, 5);
        app.panes.focus(Pane::Details);
        for size in SIZES {
            app.details_scroll.set(0);
            let shown = sized(&app, size.0, size.1);
            for text in ["Waits for what is on hold", "Needs", "until Monday"] {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
            let grid = cells(&app, size.0, size.1);
            for (task, symbol, words, color) in [
                (1, "\u{2713}", "done", theme::DONE),
                (2, "\u{25cf}", "working", theme::WORKING),
                (3, "\u{2717}", "failed: retry or cancel", theme::FAILED),
                (4, "\u{25a0}", "on hold: until Monday", theme::ON_HOLD),
            ] {
                app.details_scroll.set(0);
                // Scrolls until it is visible.
                while !rows(&app, size).contains(&needs(task)) {
                    app.details_scroll.set(app.details_scroll.get() + 1);
                }
                let (x, y) = find(&app, size, Target::Related(needs(task)));
                app.details_scroll
                    .set(app.details_scroll.get() + usize::from(y > size.1 / 2));
                let (_, y) = find(&app, size, Target::Related(needs(task)));
                let grid = cells(&app, size.0, size.1);
                let text = |y: u16| -> String {
                    let row = grid[y as usize][x as usize..].iter();
                    row.map(|cell| cell.symbol()).collect()
                };
                let both = text(y) + &text(y + 1);
                assert!(both.contains(symbol) && both.contains(words), "{both}");
                assert!(both.contains(&format!("{task} Task {task}")), "{both}");
                let cell = &grid[y as usize][x as usize + 1];
                assert_eq!((cell.symbol(), cell.fg), (symbol, color));
            }
            assert_eq!(grid.len(), size.1 as usize);
        }
    }

    #[test]
    fn what_is_done_is_quieter() {
        let mut app = sample();
        open(&mut app, 5);
        let color = |task: i64| {
            let (_, y) = find(&app, WIDE, Target::Related(needs(task)));
            let grid = cells(&app, WIDE.0, WIDE.1);
            let row = &grid[y as usize];
            let title = row.windows(4).rposition(|cells| {
                let text: String = cells.iter().map(|cell| cell.symbol()).collect();
                text == "Task"
            });
            // The conversation on the right has no tasks.
            row[title.unwrap()].fg
        };
        assert_eq!(color(1), theme::SECONDARY);
        assert_eq!(color(2), theme::TEXT);
    }

    #[test]
    fn needed_by_is_only_there_if_a_task_needs_this_one() {
        let mut app = sample();
        open(&mut app, 5);
        assert!(sized(&app, 200, 60).contains("Needed by"));
        assert!(rows(&app, WIDE).contains(&Row::Task(List::NeededBy, TaskId(6))));
        open(&mut app, 6);
        assert!(!sized(&app, 200, 60).contains("Needed by"));
    }

    #[test]
    fn what_a_task_waits_for_can_be_opened_too() {
        let mut app = planned(&[&[], &[], &[1]]);
        app.plan.states[1].held_back_by = Some(TaskId(1));
        open(&mut app, 2);
        let shown = sized(&app, 200, 60);
        assert!(shown.contains("Both change the same code."), "{shown}");
        click_row(&mut app, WIDE, Row::Task(List::WaitsFor, TaskId(1)));
        assert_eq!(selected(&app), 1);

        hold(&mut app, 1, "");
        open(&mut app, 3);
        click_row(&mut app, WIDE, Row::Task(List::OnHold, TaskId(1)));
        assert_eq!(selected(&app), 1);
    }

    /// Adds a proposal with a task 7, which 5 needs and which needs 1.
    fn proposed(app: &mut App) {
        let mut plan = app.plan.clone();
        let mut graph = plan.graph.clone();
        let mut new = graph.tasks[0].clone();
        (new.id, new.title) = (TaskId(7), "Task 7".into());
        new.depends_on = [TaskId(1)].into();
        graph.tasks.push(new);
        graph.tasks[4].depends_on.insert(TaskId(7));
        plan.proposals = vec![Proposal {
            id: ProposalId(1),
            author: Author::Planner,
            reason: "More".into(),
            revision: plan.revision,
            causes: Vec::new(),
            created_at: None,
            edits: Vec::new(),
            result: Ok(graph),
        }];
        event(app, Event::PlanChanged { plan });
    }

    #[test]
    fn a_task_that_only_a_proposal_knows_has_no_state() {
        let mut app = sample();
        open(&mut app, 5);
        proposed(&mut app);
        press(&mut app, 'o');
        press(&mut app, 'g');
        app.update(Message::Key(KeyCode::Null.into()));
        let size = (200, 100);
        let shown = sized(&app, size.0, size.1);
        assert!(shown.contains("not in the plan yet"), "{shown}");
        assert!(shown.contains("\u{25cf} working"), "{shown}");
        click_row(&mut app, size, needs(7));
        assert_eq!((selected(&app), app.view()), (7, View::Graph));
        assert!(app.shown_proposal().is_some());
        assert_eq!(app.way_back(), Some(TaskId(5)));
        // The new task is gone together with the proposal.
        click_row(&mut app, size, needs(1));
        assert_eq!(app.way_back(), Some(TaskId(7)));
        press(&mut app, 'g');
        assert_eq!((app.view(), app.way_back()), (View::Changes, None));
        key(&mut app, KeyCode::Esc);
        assert_eq!((selected(&app), app.way_back()), (1, Some(TaskId(5))));
        key(&mut app, KeyCode::Backspace);
        assert_eq!((selected(&app), app.way_back()), (5, None));
    }

    #[test]
    fn a_click_anywhere_on_a_row_opens_it_also_after_scrolling() {
        for size in SIZES {
            for scroll in [0, 3, 6] {
                let start = || {
                    let mut app = sample();
                    app.plan.graph.tasks[4].description = "word\n\n".repeat(4);
                    app.plan.graph.tasks[4].specification = Some("more\n\n".repeat(60));
                    open(&mut app, 5);
                    app.panes.focus(Pane::Details);
                    app.details_scroll.set(scroll);
                    app
                };
                let visible = rows(&start(), size);
                for row in visible {
                    let Row::Task(_, task) = row else { panic!() };
                    let mut app = start();
                    let (x, y) = find(&app, size, Target::Related(row));
                    let grid = cells(&app, size.0, size.1);
                    let line = grid[y as usize][x as usize..].iter();
                    // All of the row looks the same, and nothing next to it.
                    let width = line.take_while(|cell| cell.bg == theme::RAISED).count() as u16;
                    assert!(width > 20);
                    let text: String = grid[y as usize].iter().map(|c| c.symbol()).collect();
                    // In a narrow pane, the first visible line can be the one with the words.
                    assert!(text.contains(&format!("Task {}", task.0)) || size.0 < 120);
                    let hits = |x| app.hits.borrow().target((x, y).into());
                    // The scrollbar is in the last column.
                    let bar = Some(Target::Scrollbar(Scrolled::Details));
                    let width = width - u16::from(hits(x + width - 1) == bar);
                    assert_eq!(hits(x + width - 1), Some(Target::Related(row)));
                    assert_ne!(hits(x + width), Some(Target::Related(row)));
                    click_at(&mut app, x + width - 1, y);
                    assert_eq!(app.selected_id(), Some(task));
                }
            }
        }
    }

    #[test]
    fn keys_select_and_open_a_row_that_is_visible() {
        for size in SIZES {
            let mut app = sample();
            app.plan.graph.tasks[4].description = "word\n\n".repeat(40);
            open(&mut app, 5);
            app.panes.focus(Pane::Details);
            assert_eq!(app.related_row(), None);
            let order = [4, 1, 2, 3, 4, 6];
            for task in order {
                sized(&app, size.0, size.1);
                press(&mut app, ']');
                let row = app.related_row().unwrap();
                assert!(matches!(row, Row::Task(_, id) if id.0 == task), "{row:?}");
                assert!(rows(&app, size).contains(&row), "{row:?} at {size:?}");
            }
            press(&mut app, ']');
            assert_eq!(
                app.related_row(),
                Some(Row::Task(List::NeededBy, TaskId(6)))
            );
            (0..3).for_each(|_| drop(press(&mut app, '[')));
            assert_eq!(app.related_row(), Some(needs(2)));
            sized(&app, size.0, size.1);
            // The first press shows the row again if it was scrolled away.
            app.details_scroll.set(0);
            sized(&app, size.0, size.1);
            key(&mut app, KeyCode::Enter);
            assert_eq!(selected(&app), 5);
            assert!(rows(&app, size).contains(&needs(2)));
            key(&mut app, KeyCode::Enter);
            assert_eq!(selected(&app), 2);
        }
    }

    #[test]
    fn escape_leaves_the_rows_before_the_task() {
        let mut app = sample();
        open(&mut app, 5);
        sized(&app, 120, 40);
        press(&mut app, ']');
        assert!(sized(&app, 120, 40).contains("open task"));
        key(&mut app, KeyCode::Esc);
        assert_eq!((app.related_row(), selected(&app)), (None, 5));
        press(&mut app, ']');
        // The arrows belong to the list there, and enter as well.
        press(&mut app, '1');
        assert_eq!(app.related_row(), None);
    }

    #[test]
    fn the_way_back_leads_over_several_steps_to_the_same_place() {
        // 1 is needed by 2, 2 by 3, and so on.
        let mut app = planned(&[&[], &[1], &[2], &[3]]);
        for task in &mut app.plan.graph.tasks {
            task.description = "word\n\n".repeat(30);
        }
        let size = (120, 40);
        open(&mut app, 4);
        assert!(!sized(&app, 120, 40).contains("Back to"));
        app.details_scroll.set(39);
        click_row(&mut app, size, needs(3));
        assert_eq!((selected(&app), app.details_scroll.get()), (3, 0));
        sized(&app, 120, 40);
        press(&mut app, ']');
        sized(&app, 120, 40);
        let scroll = app.details_scroll.get();
        assert!(scroll > 0);
        key(&mut app, KeyCode::Enter);
        assert_eq!(selected(&app), 2);

        let (first, last, row) = button(&app, size, " backspace Back to 3 ");
        for column in [first, last] {
            assert!(app.hits.borrow().target((column, row).into()).is_some());
        }
        click_at(&mut app, first, row);
        assert_eq!((selected(&app), app.details_scroll.get()), (3, scroll));
        assert_eq!(app.related_row(), Some(needs(2)));
        button(&app, size, " backspace Back to 4 ");
        key(&mut app, KeyCode::Backspace);
        sized(&app, 120, 40);
        assert_eq!((selected(&app), app.details_scroll.get()), (4, 39));
        assert_eq!(app.way_back(), None);
        key(&mut app, KeyCode::Backspace);
        assert_eq!(selected(&app), 4);

        // Another task from the list starts again.
        click_row(&mut app, size, needs(3));
        assert!(app.way_back().is_some());
        open(&mut app, 1);
        assert_eq!(app.way_back(), None);
    }

    #[test]
    fn the_button_leads_back_in_every_view_and_size() {
        for size in SIZES.into_iter().chain([(80, 15)]) {
            let mut app = sample();
            open(&mut app, 5);
            click_row(&mut app, WIDE, needs(2));
            assert_eq!(app.view(), View::Output);
            for _ in app.views() {
                button(&app, size, " backspace Back to 5 ");
                press(&mut app, 'v');
            }
        }
    }

    #[test]
    fn the_graph_stays_open() {
        let mut app = sample();
        open(&mut app, 5);
        press(&mut app, 'g');
        click_row(&mut app, WIDE, needs(2));
        assert_eq!((app.view(), selected(&app)), (View::Graph, 2));
        press(&mut app, 'g');
        key(&mut app, KeyCode::Backspace);
        assert_eq!((app.view(), selected(&app)), (View::Graph, 5));
        // The arrows start again.
        click_row(&mut app, WIDE, needs(2));
        key(&mut app, KeyCode::Down);
        assert_ne!(selected(&app), 2);
        assert_eq!(app.way_back(), None);
    }

    #[test]
    fn a_task_that_was_removed_is_left_out_of_the_way_back() {
        let mut app = planned(&[&[], &[1], &[2], &[]]);
        open(&mut app, 3);
        click_row(&mut app, WIDE, needs(2));
        click_row(&mut app, WIDE, needs(1));
        assert_eq!(app.way_back(), Some(TaskId(2)));
        let mut plan = app.plan.clone();
        plan.graph.tasks.remove(1);
        plan.states.remove(1);
        plan.graph.tasks[1].depends_on.clear();
        event(&mut app, Event::PlanChanged { plan: plan.clone() });
        button(&app, (120, 40), " backspace Back to 3 ");
        key(&mut app, KeyCode::Backspace);
        assert_eq!((selected(&app), app.way_back()), (3, None));
        // Nothing is left when the shown task is removed.
        plan.graph.tasks.clear();
        plan.states.clear();
        event(&mut app, Event::PlanChanged { plan });
        key(&mut app, KeyCode::Backspace);
        assert_eq!(app.selection, None);
    }

    #[test]
    fn a_long_list_shows_what_is_open_and_can_be_unfolded() {
        let all: Vec<i64> = (1..=12).collect();
        let mut needed: Vec<&[i64]> = vec![&[]; 12];
        needed.push(&all);
        let mut app = planned(&needed);
        (1..=8).for_each(|task| work(&mut app, task, Done));
        open(&mut app, 13);
        let short = [needs(1), needs(9), needs(10), needs(11), needs(12)];
        let short: Vec<_> = short.into_iter().chain([Row::Fold(List::Needs)]).collect();
        assert_eq!(rows(&app, WIDE), short);
        assert!(sized(&app, 200, 60).contains("+7 more, all done"));

        click_row(&mut app, WIDE, Row::Fold(List::Needs));
        assert_eq!(rows(&app, WIDE).len(), 13);
        assert_eq!(app.related_row(), Some(needs(2)));
        click_row(&mut app, WIDE, Row::Fold(List::Needs));
        assert_eq!(rows(&app, WIDE), short);

        // Everything can be reached with the keys in a small terminal, and stays open on return.
        let size = (80, 24);
        sized(&app, 80, 24);
        assert_eq!(app.related_row(), Some(Row::Fold(List::Needs)));
        key(&mut app, KeyCode::Enter);
        for task in 2..=8 {
            assert_eq!(app.related_row(), Some(needs(task)));
            assert!(rows(&app, size).contains(&needs(task)));
            press(&mut app, ']');
        }
        press(&mut app, '[');
        sized(&app, 80, 24);
        key(&mut app, KeyCode::Enter);
        assert_eq!(selected(&app), 8);
        key(&mut app, KeyCode::Backspace);
        assert_eq!(app.related_row(), Some(needs(8)));
        assert!(rows(&app, size).contains(&needs(8)));
    }

    #[test]
    fn a_list_of_six_is_complete() {
        let mut app = planned(&[&[], &[], &[], &[], &[], &[], &[1, 2, 3, 4, 5, 6]]);
        open(&mut app, 7);
        assert_eq!(rows(&app, WIDE), (1..=6).map(needs).collect::<Vec<_>>());
    }

    #[test]
    fn a_click_on_a_row_keeps_the_text() {
        let mut app = sample();
        open(&mut app, 5);
        press(&mut app, 'm');
        app.update(Message::Paste("Not finished".into()));
        key(&mut app, KeyCode::Backspace);
        key(&mut app, KeyCode::Char(']'));
        click_row(&mut app, WIDE, needs(2));
        assert_eq!((selected(&app), app.form.is_none()), (2, true));
        assert_eq!(app.drafts[0].text(), "Not finishe]");
    }

    #[test]
    fn backspace_does_nothing_elsewhere() {
        let mut app = sample();
        open(&mut app, 5);
        click_row(&mut app, WIDE, needs(2));
        press(&mut app, 'b');
        key(&mut app, KeyCode::Backspace);
        assert_eq!(selected(&app), 2);
        assert!(app.board.is_open());
        assert!(Trail::default().is_drawn.take() == app.selection.is_none());
    }
}
