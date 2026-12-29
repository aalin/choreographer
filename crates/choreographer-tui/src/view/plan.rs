//! The plan, proposals to change it, and the conversation with the planner.

use super::choice::option_lines;
use super::output::status_line;
use super::related::{Linked, list_lines, reveal};
use super::state::{self, State};
use super::{
    SELECTED, UNSENT, cut, draw_lines, draw_message, draw_rows, draw_scrollbar, draw_selectable,
    draw_text, form_height, from_edge, from_top, is_unsent, mark, mark_place, message_form, style,
    usage, with_bar, wrap, wrap_lines,
};
use crate::activity::doing;
use crate::app::related::{List, Related};
use crate::app::{App, Selection, WRITING};
use crate::choice;
use crate::mouse::Target;
use crate::panes::Columns;
use crate::queue::{Queue, ordinal};
use crate::selection::{Region, decoration};
use crate::theme;
use choreographer_core::graph::{Detail, Kind, MilestoneId, Progress, Proposal, Task};
use choreographer_core::protocol::{ChatMessage, Speaker, TaskState};
use choreographer_core::question::{QuestionId, title};
use choreographer_core::search;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use std::collections::HashSet;
use std::iter::once;
use std::ops::Range;

/// Reports are cut, so that they do not hide what was said.
const EVENT_LENGTH: usize = 90;

/// A line of the list of tasks, with what a click on it selects.
type Row = (Line<'static>, Option<Selection>);

pub fn draw_tasks(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let inner = area;
    let area = from_edge(area);
    let width = area.width as usize;
    let mut rows: Vec<Row> = Vec::new();
    let queue = Queue::new(app);
    let milestones = app.plan.graph.milestones.iter();
    let headings = milestones.map(|m| (Some(m.id), m.title.as_str()));
    let has_milestones = !app.plan.graph.milestones.is_empty();
    let rest = if has_milestones {
        "Without a milestone"
    } else {
        "Tasks"
    };
    for (id, title) in headings.chain([(None, rest)]) {
        let tasks: Vec<_> = tasks(app, id).collect();
        if id.is_none() && tasks.is_empty() {
            continue;
        }
        add_heading(&mut rows, title, width);
        if id.is_some() && !tasks.is_empty() {
            rows.push((progress(&tasks, width), None));
        }
        for (task, state) in tasks {
            let title = format!("{} {}", task.id.0, task.title);
            let item = Item {
                selection: Selection::Task(task.id),
                title,
                state: state::of_task(app, &queue, task, state),
                place: queue.place(task.id),
            };
            add_item(&mut rows, app, item, width);
        }
    }
    let mut other = app.other_work().peekable();
    if other.peek().is_some() {
        add_heading(&mut rows, "Other work", width);
    }
    for work in other {
        let item = Item {
            selection: Selection::Work(work.id),
            title: work.title.clone(),
            state: state::of_work(app, work),
            place: None,
        };
        add_item(&mut rows, app, item, width);
    }
    if rows.is_empty() {
        app.tasks_top.set(0);
        return draw_lines(frame, first_step(app, inner.width as usize), 0, inner);
    }

    let is_selected = |row: &Row| row.1.is_some() && row.1 == app.selection;
    let start = rows.iter().position(is_selected);
    // The heading above the first task is worth more than a gap below the last one.
    let start = start.map_or(0, |start| if start <= 2 { 0 } else { start });
    let end = rows.iter().rposition(is_selected).unwrap_or(start);
    let visible = area.height as usize;
    let first = if app.writes_beside_details() {
        // The wheel moves the list without selecting anything.
        app.tasks_top.get().min(rows.len().saturating_sub(visible))
    } else {
        first_visible(app.tasks_top.get(), start, end, rows.len(), visible)
    };
    app.tasks_top.set(first);
    let count = rows.len();
    let rows = rows.split_off(first);
    for (row, (_, selection)) in area.rows().zip(&rows) {
        if let Some(selection) = selection {
            // The background of the selection reaches the edge of the pane.
            let row = Rect::new(row.x, row.y, row.width + 1, 1);
            app.hits.borrow_mut().add(row, Target::Select(*selection));
        }
    }
    draw_rows(
        frame,
        rows.into_iter().map(|(line, _)| line).collect(),
        area,
    );
    draw_scrollbar(frame, area, first, visible, count);
    (count > visible).then_some(" more: \u{2191}\u{2193} ")
}

/// What to do as long as there are no tasks.
pub fn first_step(app: &App, width: usize) -> Vec<Line<'static>> {
    let hint = if app.plan.proposals.is_empty() {
        "There are no tasks yet. Press m and tell the planner what you want."
    } else {
        "The planner proposes tasks. Press o to read the proposal, then a to accept it."
    };
    let hint = wrap(hint, width).into_iter();
    hint.map(|line| line.fg(theme::SECONDARY).into()).collect()
}

fn add_heading(rows: &mut Vec<Row>, title: &str, width: usize) {
    if !rows.is_empty() {
        rows.push((Line::default(), None));
    }
    let title = cut(&format!(" {title}"), width).fg(theme::HEADING).bold();
    rows.push((section(title.into()), None));
}

/// A line of a heading, with its own background.
fn section(line: Line<'static>) -> Line<'static> {
    line.bg(theme::SECTION)
}

/// How much of a milestone is done.
fn progress(tasks: &[(&Task, &TaskState)], width: usize) -> Line<'static> {
    const BAR: usize = 10;
    let is_done = |(_, state): &&(&Task, &TaskState)| state.progress == Progress::Satisfied;
    let (done, count) = (tasks.iter().filter(is_done).count(), tasks.len());
    // The first step is visible, and only a complete milestone has a full bar.
    let filled = (done * BAR / count).max(usize::from(done > 0));
    let text = cut(
        &format!(" {done} of {count} done"),
        width.saturating_sub(BAR + 1),
    );
    section(Line::from(vec![
        " ".into(),
        "\u{2588}".repeat(filled).fg(theme::DONE),
        "\u{2591}".repeat(BAR - filled).fg(theme::LINE),
        text.into(),
    ]))
}

struct Item {
    selection: Selection,
    title: String,
    state: State,
    /// The place among the coming tasks.
    place: Option<usize>,
}

/// Adds a title with the symbol of the state, and below it what the state means. For what is over,
/// the symbol is enough.
fn add_item(rows: &mut Vec<Row>, app: &App, item: Item, width: usize) {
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
    let style = if state.is_over() || matches!(state, State::OnHold(_)) {
        Style::new().fg(theme::SECONDARY)
    } else {
        Style::new()
    };
    let mut add = |line: Line<'static>| {
        let line = if is_selected {
            line.bold().bg(theme::SELECTED)
        } else {
            line
        };
        rows.push((line, Some(selection)));
    };
    let mut spans = vec![
        mark.fg(theme::ACCENT),
        state.symbol().fg(state.color()),
        " ".into(),
    ];
    spans.extend(style::numbered(&title, selection, style));
    add(spans.into());
    if state.is_over() {
        return;
    }
    // The words follow the place in the same line.
    let place = place.map(style::place);
    let place_width = place.as_ref().map_or(0, |place| place.width() + 1);
    let room = width.saturating_sub(INDENT + place_width);
    for (index, words) in wrap(&state.words(), room).into_iter().enumerate() {
        let start = match &place {
            Some(place) if index == 0 => vec![place.clone(), " ".into()],
            _ => vec![" ".repeat(place_width).into()],
        };
        let mut spans = vec![mark.fg(theme::ACCENT), " ".repeat(INDENT - 1).into()];
        spans.extend(start);
        spans.push(words.fg(state.color()));
        add(Line::from(spans));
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

fn tasks(app: &App, milestone: Option<MilestoneId>) -> impl Iterator<Item = (&Task, &TaskState)> {
    let tasks = app.plan.graph.tasks.iter().zip(&app.plan.states);
    tasks.filter(move |(task, _)| task.milestone == milestone)
}

/// `title` is the whole title, if there is no room for it above.
pub fn draw_task(
    frame: &mut Frame<'_>,
    app: &App,
    task: &Task,
    title: Option<&str>,
    area: Rect,
) -> Option<&'static str> {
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
    let plain = |text: &str| -> Vec<Linked> {
        let lines = wrap_lines(text, width, Style::new()).into_iter();
        lines.map(|line| (line, None)).collect()
    };
    let formatted = |text: &str| -> Vec<Linked> {
        let lines = app.markdown.format(text, width);
        lines.iter().map(|line| (line.clone(), None)).collect()
    };
    let mut add = |heading: &'static str, text: Vec<Linked>| {
        lines.push((heading.fg(theme::HEADING).bold().into(), None));
        lines.extend(text);
        lines.push((Line::default(), None));
    };
    let queue = Queue::new(app);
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
    for list in related.iter().filter(|related| !is_first(related)) {
        add(list.list.title(), list_lines(app, list, width));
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
    for (row, (_, related)) in area.rows().zip(&lines[first..]) {
        if let Some(related) = related {
            // The background reaches the edge of the pane.
            let row = Rect::new(row.x, row.y, row.width + 1, 1);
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
    lines.push(Line::default());
    match &proposal.result {
        Err(problem) => {
            let text = format!("It does not fit the plan any more: {problem}");
            lines.extend(wrap_lines(&text, width, Style::new().fg(theme::FAILED)));
        }
        Ok(next) => {
            for difference in app.plan.graph.differences(next) {
                let (mark, color) = match difference.kind {
                    Kind::Added => ("+", theme::ADDED),
                    Kind::Changed => ("~", theme::CHANGED),
                    Kind::Removed => ("-", theme::REMOVED),
                };
                let title = format!("{mark} {}", difference.title);
                lines.extend(wrap_lines(&title, width, Style::new().fg(color).bold()));
                // The bar shows how far the difference reaches, also below a long text.
                let mut add = |details| lines.extend(with_bar(details, color));
                let width = width.saturating_sub(2);
                for detail in &difference.details {
                    match detail {
                        // The heading already shows the title.
                        Detail::Line(line)
                            if difference.kind == Kind::Added && line.starts_with("Title: ") => {}
                        Detail::Line(line) => {
                            add(wrap_lines(line, width, Style::new()));
                        }
                        Detail::Text { name, text, old } => {
                            if let Some(name) = name {
                                add(vec![format!("{name}:").fg(theme::HEADING).bold().into()]);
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

/// The conversation. With three panes, the box for messages is below it.
pub fn draw_planner(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let height = match message_form(app) {
        _ if app.panes.columns.get() != Columns::Three => 0,
        Some((form, has_focus)) => form_height(app, form, has_focus, area),
        _ if area.height < 8 => 1,
        _ => 3,
    };
    let [area, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
    if height > 0 {
        draw_message(frame, app, bottom);
    }
    let width = area.width as usize;
    if app.chat.is_empty() {
        let hint = "There is no conversation yet. Press m and tell the planner what you want to \
                    build.";
        let lines = wrap(hint, width).into_iter();
        let lines = lines
            .map(|line| Line::from(line.fg(theme::SECONDARY)))
            .collect();
        return draw_lines(frame, lines, 0, area);
    }
    let area = from_edge(area);
    let height = area.height as usize;
    // An empty line follows each message.
    let sizes = app.chat.iter().enumerate();
    let sizes = sizes.map(|(index, message)| (message.id, message_height(app, index, width) + 1));
    let mut sizes: Vec<_> = sizes.collect();
    let mut writing = app.writing.borrow_mut();
    writing.format(width);
    let status = planner_status(app, width);
    if !writing.is_empty() {
        sizes.push((WRITING, writing.lines().len() + 1));
    } else if status.is_some() {
        sizes.push((i64::MAX, 1));
    } else if let Some((_, size)) = sizes.last_mut() {
        *size -= 1;
    }
    let place = app.place.as_ref();
    let place = place.filter(|place| place.kind == search::Kind::Conversation);
    if let Some(place) = place
        && let Some(index) = app.chat.iter().position(|message| message.id == place.id)
        && place.arrive((app.clock)())
    {
        // The passage can be far down in a long message.
        let lines = message_lines(app, index, width, 0..usize::MAX);
        let line = place.line(&lines).unwrap_or(0);
        app.chat_follow.go_to(place.id, line);
    }
    let first = app.chat_follow.first(&sizes, height);
    // Only what is visible is built, because a conversation can have many thousand lines.
    let build = |needed: Range<usize>| {
        let mut lines = Vec::new();
        let mut count = 0;
        for (index, (_, size)) in sizes.iter().enumerate() {
            let line = |line: usize| line.saturating_sub(count).min(*size);
            let visible = line(needed.start)..line(needed.end);
            count += size;
            if visible.is_empty() {
                continue;
            }
            let end = lines.len() + visible.len();
            match app.chat.get(index) {
                Some(message) => {
                    let mut message_lines = message_lines(app, index, width, visible);
                    if place.is_some_and(|p| p.id == message.id && p.is_marked((app.clock)())) {
                        message_lines.iter_mut().for_each(mark);
                    }
                    lines.extend(message_lines);
                }
                None if writing.is_empty() => lines.extend(status.clone()),
                None => lines.extend(framed(Speaker::Planner, writing.lines(), visible)),
            }
            lines.resize(end, Line::default());
        }
        lines
    };
    let region = Region::Conversation;
    let hint = draw_text(frame, app, region, &sizes, first, area, build);
    let mut start = 0;
    for (index, (id, size)) in sizes.iter().enumerate() {
        // The empty line after a message belongs to nothing.
        let message = app.chat.get(index).filter(|message| is_open(app, message));
        let visible = start.max(first)..(start + size.saturating_sub(1)).min(first + height);
        start += size;
        if message.is_some() && !visible.is_empty() {
            let row = area.y + (visible.start - first) as u16;
            let place = Rect::new(area.x, row, area.width + 1, visible.len() as u16);
            let target = Target::Question(QuestionId(*id));
            app.hits.borrow_mut().add(place, target);
        }
    }
    hint
}

/// What the planner does while it writes nothing, and for how long.
fn planner_status(app: &App, width: usize) -> Option<Line<'static>> {
    let project = app.project.as_ref().filter(|project| project.planning)?;
    let now = app.planner_now.as_ref()?;
    let text = match &now.running {
        Some(line) => doing(line, &project.path),
        None => "Thinking".into(),
    };
    let color = theme::PLANNER;
    Some(status_line(app, &text, Some(now.since), color, width))
}

/// The number of lines of a message.
fn message_height(app: &App, index: usize, width: usize) -> usize {
    let message = &app.chat[index];
    match message.speaker {
        Speaker::Event => event_lines(app, message, width).len(),
        _ => match question_text(app, index, width) {
            Some(lines) => lines.len() + 1,
            None => {
                let text = app.markdown.format(&message.text, width).len();
                text + usize::from(message.is_unfinished) + 1
            }
        },
    }
}

/// Whether the message asks something that still waits for the user.
fn is_open(app: &App, message: &ChatMessage) -> bool {
    let mut open = app.questions.iter();
    !message.asks.is_empty() && open.any(|question| question.id.0 == message.id)
}

/// The text of a message that has to do with a question of the planner: the question with the
/// titles of its options, or an answer that does not follow its question directly.
fn question_text(app: &App, index: usize, width: usize) -> Option<Vec<Line<'static>>> {
    let message = &app.chat[index];
    let mut lines = Vec::new();
    if let Some(question) = message.closes {
        let mut before = app.chat[..index].iter().rev();
        let last = before.find(|message| message.speaker != Speaker::Event);
        if last.is_some_and(|last| last.id == question.0) {
            return None;
        }
        let asked = before.find(|message| message.id == question.0);
        let about = asked.map_or("an earlier question".into(), |asked| title(&asked.asks));
        let about = cut(&format!("To: {about}"), width);
        lines.push(about.fg(theme::SECONDARY).into());
        lines.extend(app.markdown.format(&message.text, width).iter().cloned());
        return Some(lines);
    }
    if message.asks.is_empty() {
        return None;
    }
    for (number, part) in (1..).zip(&message.asks) {
        if message.asks.len() > 1 {
            let text = format!("Question {number} of {}", message.asks.len());
            lines.push(text.fg(theme::HEADING).bold().into());
        }
        lines.extend(app.markdown.format(&part.question, width).iter().cloned());
        for (number, option) in (1..).zip(&part.options) {
            let star = option.recommendation.as_ref().map_or("", |_| " \u{2605}");
            let short = choice::Item {
                title: format!("{}{star}", option.title),
                ..choice::Item::default()
            };
            let lead = vec![style::key(&number.to_string())];
            lines.extend(option_lines(&app.markdown, lead, &short, width));
        }
    }
    if is_open(app, message) {
        let button = style::decision("Answer", theme::NEEDS_YOU, false);
        lines.push(decoration(button).into());
    }
    Some(lines)
}

fn event_lines(app: &App, message: &ChatMessage, width: usize) -> Vec<Line<'static>> {
    let place = app.place.as_ref();
    if place.is_some_and(|one| (one.kind, one.id) == (search::Kind::Conversation, message.id)) {
        // The user looks for something in it.
        let text = format!("* {}", message.text);
        return wrap_lines(&text, width, Style::new().fg(theme::SECONDARY));
    }
    // The work itself shows the whole report.
    let first = message.text.lines().next().unwrap_or_default();
    let text = cut(&format!("* {first}"), EVENT_LENGTH);
    wrap_lines(&text, width, Style::new().fg(theme::QUIET))
}

/// `width` is what is left for the text. Returns only the visible lines.
fn message_lines(
    app: &App,
    index: usize,
    width: usize,
    visible: Range<usize>,
) -> Vec<Line<'static>> {
    let message = &app.chat[index];
    if message.speaker == Speaker::Event {
        let lines = event_lines(app, message, width).into_iter();
        return lines
            .skip(visible.start)
            .take(visible.len())
            .map(|mut line| {
                line.spans.insert(0, decoration(" "));
                line
            })
            .collect();
    }
    let mut text = question_text(app, index, width)
        .unwrap_or_else(|| app.markdown.format(&message.text, width).to_vec());
    if message.is_unfinished {
        text.push(decoration("\u{25cb} Not finished".fg(theme::WARNING)).into());
    }
    framed(message.speaker, &text, visible)
}

/// A message has a bar and a background in the colors of its speaker on every line.
fn framed(speaker: Speaker, text: &[Line<'static>], visible: Range<usize>) -> Vec<Line<'static>> {
    let (name, color, background) = match speaker {
        Speaker::User => ("You", theme::USER, theme::USER_MESSAGE),
        Speaker::Planner => ("Planner", theme::PLANNER, theme::PLANNER_MESSAGE),
        Speaker::Mcp => ("Connected agent", theme::AGENT, theme::AGENT_MESSAGE),
        Speaker::Event => ("", theme::QUIET, theme::SECTION),
    };
    let name = vec![name.fg(color).bold()];
    let lines = once(&name).chain(text.iter().map(|line| &line.spans));
    lines
        .skip(visible.start)
        .take(visible.len())
        .map(|spans| {
            let mut spans = spans.clone();
            spans.insert(0, decoration("\u{258e}".fg(color)));
            Line::from(spans).style(Style::new().bg(background))
        })
        .collect()
}

#[cfg(test)]
mod tests;
