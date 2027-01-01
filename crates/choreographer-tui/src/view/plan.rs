//! The plan, and proposals to change it.

use super::progress::bar_spans;
use super::related::{Linked, image_lines, list_lines, place_images, remove_button, reveal};
use super::state::{self, Colored, State};
use super::{
    SELECTED, UNSENT, approach, cut, draw_rows, draw_scrollbar, draw_selectable, elapsed,
    from_edge, from_top, is_unsent, mark_place, models, sentence, style, usage, with_bar, wrap,
    wrap_lines,
};
use crate::app::finished::{Item as ListItem, Listed, Row as ListRow, Section};
use crate::app::related::{List, Related, Row as RelatedRow};
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Selection};
use crate::bars::BarKey;
use crate::mouse::Target;
use crate::selection::{Region, decoration};
use crate::theme;
use choreographer_core::graph::{Detail, Kind, MilestoneId, Progress, Proposal, Task};
use choreographer_core::queue::{Queue, ordinal};
use choreographer_core::search;
use choreographer_core::times;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use std::collections::HashSet;

/// A line of the list of tasks, with what a click on it does.
type Row = (Line<'static>, Option<Target>);

pub fn draw_tasks(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let inner = area;
    let area = from_edge(area);
    let width = area.width as usize;
    let mut rows: Vec<Row> = Vec::new();
    let queue = Queue::new(app.known());
    let current_line = app.finished_line().map(|(section, _)| section);
    for listed in app.listed() {
        add_heading(&mut rows, heading(app, listed.section), width);
        if let Section::Milestone(id) = listed.section
            && listed.count > 0
        {
            rows.push((progress(app, id, &listed, width), None));
        }
        for row in listed.rows {
            let item = match row {
                ListRow::Finished {
                    section,
                    count,
                    is_open,
                } => {
                    let line = finished_line(count, is_open, current_line == Some(section), width);
                    rows.push((line, Some(Target::Finished(section))));
                    continue;
                }
                ListRow::Item(ListItem::Task(task, state)) => Item {
                    selection: Selection::Task(task.id),
                    title: format!("{} {}", task.id.0, task.title),
                    state: state::of_task(app.known(), &queue, task, state),
                    place: queue.place(task.id),
                },
                ListRow::Item(ListItem::Work(work)) => Item {
                    selection: Selection::Work(work.id),
                    title: work.title.clone(),
                    state: state::of_work(app.known(), work),
                    place: None,
                },
            };
            // Only one row looks current.
            let is_current = current_line.is_none() && app.selection == Some(item.selection);
            add_item(&mut rows, app, item, is_current, width);
        }
    }
    if rows.is_empty() {
        app.tasks_top.set(0);
        let lines = first_step(app, inner.width as usize);
        sentence::add_buttons(app, &lines, inner);
        draw_rows(frame, lines, inner);
        return None;
    }

    let current = match current_line {
        Some(section) => Some(Target::Finished(section)),
        None => app.selection.map(Target::Select),
    };
    let is_selected = |row: &Row| row.1.is_some() && row.1 == current;
    let start = rows.iter().position(is_selected);
    // The heading above the first task is worth more than a gap below the last one.
    let start = start.map_or(0, |start| if start <= 2 { 0 } else { start });
    let end = rows.iter().rposition(is_selected).unwrap_or(start);
    let visible = area.height as usize;
    let first = if app.keeps_tasks() {
        // The wheel or the scrollbar moves the list without selecting anything.
        app.tasks_top.get().min(rows.len().saturating_sub(visible))
    } else {
        first_visible(app.tasks_top.get(), start, end, rows.len(), visible)
    };
    app.tasks_top.set(first);
    let count = rows.len();
    let rows = rows.split_off(first);
    for (row, (_, target)) in area.rows().zip(&rows) {
        if let Some(target) = target {
            // The background of the selection reaches the edge of the pane.
            let row = Rect::new(row.x, row.y, row.width + 1, 1);
            app.hits.borrow_mut().add(row, *target);
        }
    }
    draw_rows(
        frame,
        rows.into_iter().map(|(line, _)| line).collect(),
        area,
    );
    let lines = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Tasks, area, lines);
    (count > visible).then_some("\u{2191}\u{2193}")
}

/// What to do as long as there are no tasks.
pub fn first_step(app: &App, width: usize) -> Vec<Line<'static>> {
    let hint = if app.plan.proposals.is_empty() {
        "There are no tasks yet. Press m and tell the planner what you want."
    } else {
        "The planner proposes tasks. Press o to read the proposal and to decide."
    };
    let style = Style::new().fg(theme::SECONDARY);
    sentence::lines(app, &wrap(hint, width), style)
}

fn heading(app: &App, section: Section) -> &str {
    let mut milestones = app.plan.graph.milestones.iter();
    match section {
        Section::Milestone(id) => {
            let milestone = milestones.find(|milestone| milestone.id == id);
            milestone.map_or("", |milestone| &milestone.title)
        }
        Section::Rest if milestones.next().is_some() => "Without a milestone",
        Section::Rest => "Tasks",
        Section::Other => "Other work",
    }
}

/// The line that opens and closes the finished tasks. They are below it.
fn finished_line(count: usize, is_open: bool, is_current: bool, width: usize) -> Line<'static> {
    let mark = if is_current { SELECTED } else { " " };
    let arrow = if is_open { "\u{25be}" } else { "\u{25b8}" };
    let text = cut(
        &format!("{arrow} {count} finished"),
        width.saturating_sub(1),
    );
    let line = Line::from(vec![mark.fg(theme::ACCENT), text.fg(theme::KEY)]);
    if is_current {
        line.bold().bg(theme::SELECTED)
    } else {
        line
    }
}

fn add_heading(rows: &mut Vec<Row>, title: &str, width: usize) {
    if !rows.is_empty() {
        rows.push((Line::default(), None));
    }
    rows.push((style::section_from_edge(title, width), None));
}

/// How much of a milestone is done. The bar grows in eighths of a column, like that of a worker.
fn progress(app: &App, milestone: MilestoneId, listed: &Listed<'_>, width: usize) -> Line<'static> {
    const BAR: usize = 10;
    let (done, count) = (listed.finished, listed.count);
    // The first step is visible, and only a complete milestone has a full bar.
    let wanted = (done * BAR * 8 / count).max(usize::from(done > 0));
    let key = BarKey::Milestone(milestone);
    let eighths = app.bars.grow(&app.animations, key, BAR * 8, wanted);
    let text = cut(
        &format!(" {done} of {count} done"),
        width.saturating_sub(BAR + 1),
    );
    let [full, part, rest] = bar_spans(eighths as usize, BAR, theme::DONE);
    // The band of the title goes on.
    Line::from(vec![decoration(" "), full, part, rest, text.into()]).bg(theme::SECTION)
}

struct Item {
    selection: Selection,
    title: String,
    state: State,
    /// The place among the coming tasks.
    place: Option<usize>,
}

/// Adds a title with the symbol of the state, and below it what the state means and since when. For
/// what is over, the symbol and how long it took are enough.
fn add_item(rows: &mut Vec<Row>, app: &App, item: Item, is_current: bool, width: usize) {
    /// The words start below the title.
    const INDENT: usize = 5;
    let Item {
        selection,
        title,
        state,
        place,
    } = item;
    let is_selected = app.selection == Some(selection);
    let mark = if is_selected { SELECTED } else { " " };
    let title = cut(&title, width.saturating_sub(3));
    let style = if state.is_over() || matches!(state, State::OnHold(_) | State::WorkPaused(_)) {
        Style::new().fg(theme::SECONDARY)
    } else {
        Style::new()
    };
    let mut add = |line: Line<'static>| {
        let line = if is_current {
            line.bold().bg(theme::SELECTED)
        } else {
            line
        };
        rows.push((line, Some(Target::Select(selection))));
    };
    let mut spans = vec![
        mark.fg(theme::ACCENT),
        state::sign(app, selection, &state),
        " ".into(),
    ];
    spans.extend(style::numbered(&title, selection, style));
    let mut line = Line::from(spans);
    let time = elapsed::of(app, selection);
    if state.is_over() {
        elapsed::add_right(app, &mut line, time, width);
        add(line);
        return;
    }
    add(line);
    // The words follow the place in the same line.
    let place = place.map(style::place);
    let place_width = place.as_ref().map_or(0, |place| place.width() + 1);
    let room = width.saturating_sub(INDENT + place_width);
    let words = wrap(&state.words(), room);
    let last = words.len().saturating_sub(1);
    for (index, words) in words.into_iter().enumerate() {
        let start = match &place {
            Some(place) if index == 0 => vec![place.clone(), " ".into()],
            _ => vec![" ".repeat(place_width).into()],
        };
        let mut spans = vec![mark.fg(theme::ACCENT), " ".repeat(INDENT - 1).into()];
        spans.extend(start);
        spans.push(words.fg(state.color()));
        let mut line = Line::from(spans);
        elapsed::add(app, &mut line, time.filter(|_| index == last), width);
        add(line);
    }
    if is_unsent(app, selection) {
        add(Line::from(vec![
            mark.fg(theme::ACCENT),
            " ".repeat(INDENT - 1).into(),
            cut(
                &format!("{UNSENT} unsent text"),
                width.saturating_sub(INDENT),
            )
            .fg(theme::NEEDS_YOU),
        ]));
    }
}

/// The first visible line of a list. It only changes when the selection would be hidden, so that
/// lines do not move away under the mouse.
fn first_visible(first: usize, start: usize, end: usize, count: usize, visible: usize) -> usize {
    let first = first.max((end + 1).saturating_sub(visible));
    first.min(start).min(count.saturating_sub(visible))
}

/// `title` is the whole title, if there is no room for it above.
pub fn draw_task(
    frame: &mut Frame<'_>,
    app: &App,
    task: &Task,
    title: Option<&str>,
    area: Rect,
) -> Option<&'static str> {
    if let Some(list) = app.model_list.as_ref().filter(|list| list.task == task.id) {
        models::draw_list(frame, app, list, area);
        return None;
    }
    let width = area.width as usize;
    let mut lines: Vec<Linked> = Vec::new();
    if let Some(title) = title {
        let title = wrap_lines(title, width, Style::new().bold()).into_iter();
        lines.extend(title.map(|line| (line, None)));
        lines.push((Line::default(), None));
    }
    if let Some(usage) = app.work_on(task.id).and_then(|work| usage(app, work)) {
        let style = Style::new().fg(theme::SECONDARY);
        let usage = wrap_lines(&format!("Usage: {usage}"), width, style).into_iter();
        lines.extend(usage.map(|line| (line, None)));
        lines.push((Line::default(), None));
    }
    let times = times::work_on(app.known(), task.id);
    let times = times.map_or_else(Vec::new, |work| elapsed::lines(app, work, width));
    if !times.is_empty() {
        lines.extend(times.into_iter().map(|line| (line, None)));
        lines.push((Line::default(), None));
    }
    let model = models::lines(app, task, width);
    if !model.is_empty() {
        lines.extend(model.into_iter().map(|line| (line, None)));
        lines.push((Line::default(), None));
    }
    let approach = approach::setting_lines(app, task, width);
    if !approach.is_empty() {
        lines.extend(approach.into_iter().map(|line| (line, None)));
        lines.push((Line::default(), None));
    }
    let plain = |text: &str| -> Vec<Linked> {
        let lines = wrap_lines(text, width, Style::new()).into_iter();
        lines.map(|line| (line, None)).collect()
    };
    let formatted = |text: &str| -> Vec<Linked> {
        let lines = app.markdown.format(text, width);
        lines.iter().map(|line| (line.clone(), None)).collect()
    };
    let mut add = |heading: &'static str, text: Vec<Linked>| {
        lines.push((style::section(heading), None));
        lines.extend(text);
        lines.push((Line::default(), None));
    };
    let queue = Queue::new(app.known());
    // Without the changes of a proposal, because this is about what happens now.
    let state = app.state_of(&queue, task.id);
    let related = app.related(&queue, task);
    // What is on hold keeps everything else from happening, so it comes before the description.
    let is_first = |related: &&Related| related.list == List::OnHold;
    match &state {
        Some(State::OnHold(reason)) => {
            let reason = match reason.as_str() {
                "" => "Nobody gave a reason.",
                reason => reason,
            };
            let release = "It starts only after it is released with H.";
            add("On hold", plain(&format!("{reason}\n{release}")));
        }
        Some(state @ (State::WorkPaused(_) | State::WorkPausing)) => {
            let resume = "The worker goes on only after you resume it with H.";
            add("Paused", plain(&format!("{}\n{resume}", state.words())));
        }
        Some(State::BehindHold(_)) => {
            for held in related.iter().filter(is_first) {
                add(held.list.title(), list_lines(app, held, width));
            }
        }
        Some(state) => {
            if let Some(place) = queue.place(task.id) {
                let (place, count) = (ordinal(place), queue.order.len());
                let words = state.words();
                add(
                    "Starts",
                    plain(&format!("{place} of {count} coming tasks: {words}")),
                );
            }
        }
        None => {}
    }
    if !task.description.is_empty() {
        add("Description", formatted(&task.description));
    }
    let group = app.shown_graph().group_of(task.id);
    for list in related.iter().filter(|related| !is_first(related)) {
        let mut text = list_lines(app, list, width);
        if let Some(group) =
            group.filter(|group| list.list == List::Together && !group.text.is_empty())
        {
            text.push((Line::default(), None));
            text.extend(formatted(&group.text));
        }
        add(list.list.title(), text);
    }
    if !task.images.is_empty() {
        let mut images = image_lines(app, &task.images, width);
        let mut states = app.plan.states.iter();
        if states.any(|now| {
            let has_worker = matches!(now.progress, Progress::Assigned | Progress::Finished);
            now.task == task.id && has_worker
        }) {
            images.extend(plain(
                "A change here reaches the worker with its next turn.",
            ));
        }
        add("Images", images);
    }
    if !task.paths.is_empty() {
        let paths: Vec<_> = task.paths.iter().map(String::as_str).collect();
        add("Likely changes", plain(&paths.join("\n")));
    }
    match &task.specification {
        Some(specification) => add("Instructions", formatted(specification)),
        None => add(
            "Instructions",
            plain("The planner writes it shortly before the task starts."),
        ),
    }
    if task.agent_review {
        lines.push(("An agent reviews the work.".into(), None));
    }
    app.trail.is_drawn.set(true);
    reveal(app, &lines, area);
    let mut all: Vec<_> = lines.iter().map(|(line, _)| line.clone()).collect();
    if let Some(line) = mark_place(app, &mut all, &[search::Kind::Instructions]) {
        app.details_scroll.set(line.saturating_sub(2));
    }
    let first = from_top(lines.len(), &app.details_scroll, area);
    let visible = first..first + area.height as usize;
    place_images(app, &task.images, width, &lines, &visible);
    for (row, (line, related)) in area.rows().zip(&lines[first..]) {
        if let Some(related) = related {
            // The background reaches the edge of the pane.
            let mut row = Rect::new(row.x, row.y, row.width + 1, 1);
            if matches!(related, RelatedRow::Image(_)) {
                // Everything else in it is a link.
                let Some(button) = remove_button(line) else {
                    continue;
                };
                row.x += button.start;
                row.width = button.len() as u16;
            }
            app.hits.borrow_mut().add(row, Target::Related(*related));
        }
    }
    draw_selectable(frame, app, Region::Details, &all, first, area)
}

pub fn draw_proposal(
    frame: &mut Frame<'_>,
    app: &App,
    proposal: &Proposal,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.extend(app.markdown.format(&proposal.reason, width).iter().cloned());
    for cause in &proposal.causes {
        lines.extend(wrap_lines(
            &cause.words(),
            width,
            Style::new().fg(theme::QUIET),
        ));
    }
    lines.push(Line::default());
    match &proposal.result {
        Err(problem) => {
            let text = format!("It does not fit the plan any more: {problem}");
            lines.extend(wrap_lines(&text, width, Style::new().fg(theme::FAILED)));
        }
        Ok(next) => {
            for difference in app.plan.graph.differences(next) {
                let color = match difference.kind {
                    Kind::Added => theme::ADDED,
                    Kind::Changed => theme::CHANGED,
                    Kind::Removed => theme::REMOVED,
                };
                let title = format!("{} {}", difference.kind.sign(), difference.name());
                lines.extend(wrap_lines(&title, width, Style::new().fg(color).bold()));
                // The bar shows how far the difference reaches, also below a long text.
                let mut add = |details| lines.extend(with_bar(details, color));
                let width = width.saturating_sub(2);
                for detail in difference.below_title() {
                    match detail {
                        Detail::Line(line) => {
                            add(wrap_lines(line, width, Style::new()));
                        }
                        Detail::Text { name, text, old } => {
                            if let Some(name) = name {
                                add(vec![style::section(format!("{name}:"))]);
                            }
                            add(text_lines(app, text, old, width));
                        }
                    }
                }
            }
        }
    }
    let first = from_top(lines.len(), &app.details_scroll, area);
    draw_selectable(frame, app, Region::Details, &lines, first, area)
}

/// A text in a proposal. If it replaces another one, only the lines that are new are shown, but
/// formatted as a part of the whole text.
fn text_lines(app: &App, text: &str, old: &str, width: usize) -> Vec<Line<'static>> {
    let lines = app.markdown.format(text, width);
    if old.is_empty() {
        return lines.to_vec();
    }
    // Two links with the same address have different marks, and the other way round.
    let content = |line: &Line<'static>| -> Vec<_> {
        let spans = line.spans.iter().map(|span| {
            let mut style = span.style;
            let mark = style.underline_color.take();
            let link = mark.and_then(|mark| app.markdown.links().find(mark));
            let address = link.map(|(_, address)| address.as_str().to_owned());
            // A block that has changed keeps its button.
            let code = mark.and_then(|mark| app.markdown.links().code(mark));
            (span.content.clone(), style, address, code)
        });
        spans.collect()
    };
    let old: HashSet<_> = app
        .markdown
        .format(old, width)
        .iter()
        .map(content)
        .collect();
    let more = || Line::from("\u{2026}".fg(theme::QUIET));
    let mut shown: Vec<Line<'_>> = Vec::new();
    // What was left out since the last line that is shown.
    let (mut has_gap, mut has_empty) = (false, false);
    for line in lines.iter() {
        if line.width() == 0 {
            has_empty = true;
        } else if old.contains(&content(line)) {
            has_gap = true;
        } else {
            if has_gap {
                shown.push(more());
            } else if has_empty && !shown.is_empty() {
                shown.push(Line::default());
            }
            shown.push(line.clone());
            (has_gap, has_empty) = (false, false);
        }
    }
    if shown.is_empty() {
        let hint = "Nothing new. Something was removed or moved.";
        return wrap_lines(hint, width, Style::new().fg(theme::SECONDARY));
    }
    if has_gap {
        shown.push(more());
    }
    shown
}
