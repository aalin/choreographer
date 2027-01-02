//! The output of an agent, as blocks: messages, calls of tools with their results, changed files
//! and lists of steps.

use super::code::mark;
use super::seen::Strip;
use super::{cut, draw_recorded, draw_scrollbar, steer, style, wrap_lines, wrap_marked};
use crate::app::scrollbars::Scrolled;
use crate::app::{App, is_running};
use crate::mouse::Target;
use crate::output::{Block, Changes};
use crate::previews::LARGEST;
use crate::review::Kind;
use crate::selection::{Key, Region, decoration, left_out, line_break};
use crate::theme::{self, Color};
use choreographer_core::activity::{
    Call, CallState, ChangeKind, DiffLine, Entry, EntryId, FileChange, Output, StepState, Subagent,
    What,
};
use choreographer_core::assignment::Assignment;
use choreographer_core::doing::{doing, relative};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;
use std::path::Path;

/// How many rows of a closed block are visible: of a result, of an error at its start and at its
/// end, of changed files, and of a list of steps.
const RESULT: usize = 4;
const ERROR: [usize; 2] = [2, 6];
const CHANGES: usize = 16;
const STEPS: usize = 14;
/// The rows of a command or a file name in a closed block.
const TARGET: usize = 2;
/// A lower pane has no empty lines between the blocks.
const COMFORTABLE: u16 = 12;
/// A lower pane has no line that says what happens now. The row NOW has it, too.
const WITH_STATUS: u16 = 8;
/// A step that took less time does not say how long, so that the long ones stand out. Milliseconds.
const LONG: u64 = 2000;
/// A narrower pane has no times, because the titles need the room.
const WITH_TIMES: usize = 30;
/// The least space between a title and its time.
const BEFORE_TIME: usize = 2;

const MARK: &str = "\u{25cf}";
const FAILED: &str = "\u{2717}";
const UNFINISHED: &str = "\u{25cb}";
const RESULT_MARK: &str = "\u{23bf} ";
const SUBAGENT_BAR: &str = "\u{250a} ";

/// Draws the entries with the messages to the worker, and after them `rest`, which says what came of the work.
pub fn draw(
    frame: &mut Frame<'_>,
    app: &App,
    work: &Assignment,
    messages: &steer::Arranged<'_>,
    rest: Vec<Line<'static>>,
    mut area: Rect,
) -> Option<&'static str> {
    if is_running(work) && area.height >= WITH_STATUS {
        area.height -= 1;
        let line = Rect::new(area.x, area.bottom(), area.width, 1);
        frame.render_widget(status(app, area.width.into()), line);
    }
    let width = usize::from(area.width);
    let height = usize::from(area.height);
    let entries = app.output.log().entries();
    let mut sizes = Vec::with_capacity(entries.len() + messages.earlier.len() + 2);
    // They are older than everything else.
    let mut earlier = Vec::new();
    for (id, message) in (i64::MIN..).zip(&messages.earlier) {
        let mut lines = steer::message(app, message, width);
        lines.push(Line::default());
        sizes.push((id, lines.len()));
        earlier.push((id, lines));
    }
    let dropped = app.output.log().dropped();
    if dropped > 0 {
        sizes.push((-1, 1));
    }
    let mut placed = Vec::with_capacity(entries.len());
    let mut before: Option<(&Entry, bool)> = None;
    for entry in entries {
        let mut seen = None;
        let block = match messages.noted.get(&entry.id) {
            None => {
                seen = images(app, entry, width);
                block(app, entry, width)
            }
            // The note before it was about the same message.
            Some(None) => continue,
            Some(Some(message)) => {
                let lines = steer::message(app, message, width);
                std::rc::Rc::new(Block {
                    width,
                    is_open: false,
                    count: lines.len(),
                    lines: Some(lines),
                    switches: Vec::new(),
                    is_short: false,
                    code: Vec::new(),
                })
            }
        };
        let label = label(app, before.map(|(entry, _)| entry), entry);
        // An image is separated from what is above and below.
        let is_short = block.is_short && seen.is_none();
        let is_near = |(other, was_short): (&Entry, bool)| {
            was_short && is_short && other.subagent == entry.subagent
        };
        let is_first = before.is_none() && dropped == 0;
        let has_gap = area.height >= COMFORTABLE && !is_first && !before.is_some_and(is_near);
        let above = usize::from(has_gap) + usize::from(label.is_some());
        let below = seen.as_ref().map_or(0, Strip::height);
        sizes.push((key(entry.id), above + block.count + below));
        before = Some((entry, is_short));
        placed.push((entry, block, label, has_gap, seen));
    }
    sizes.push((i64::MAX, rest.len()));
    let count: usize = sizes.iter().map(|(_, lines)| lines).sum();
    let first = app.details_follow.first(&sizes, height);

    // Only what is visible is copied, and what the mouse can select around it, so that a long
    // output costs nothing.
    let window = (app.selecting.borrow()).window(Region::Details, &sizes, first, height);
    let mut lines: Vec<(Key, Line<'static>)> = Vec::with_capacity(window.len());
    let mut start = 0;
    // `get` is told which of its lines are on the screen.
    let mut show = |id: i64, count: usize, get: &dyn Fn(Range<usize>) -> Vec<Line<'static>>| {
        let from = window.start.saturating_sub(start).min(count);
        let to = window.end.saturating_sub(start).min(count);
        if from < to {
            let keys = (from..to).map(|line| (id, line));
            let visible = first.saturating_sub(start)..(first + height).saturating_sub(start);
            lines.extend(keys.zip(get(visible).drain(from..to)));
        }
        let begin = start;
        start += count;
        begin
    };
    for (id, lines) in &earlier {
        show(*id, lines.len(), &|_| lines.clone());
    }
    if dropped > 0 {
        let text = format!("{dropped} earlier entries are not shown");
        show(-1, 1, &|_| {
            let text = cut(&text, width).fg(theme::QUIET);
            vec![vec![left_out(), decoration(text)].into()]
        });
    }
    for (entry, block, label, has_gap, seen) in &placed {
        let above = usize::from(*has_gap) + usize::from(label.is_some());
        let below = seen.as_ref().map_or(0, Strip::height);
        let count = above + block.count + below;
        let begin = show(key(entry.id), count, &|visible| {
            let mut all = Vec::with_capacity(count);
            all.extend(has_gap.then(Line::default));
            all.extend(label.iter().map(|text| {
                let text = cut(text, width.saturating_sub(2));
                Line::from(vec![
                    decoration(SUBAGENT_BAR.fg(theme::NEXT)),
                    text.fg(theme::NEXT).bold(),
                ])
            }));
            match &block.lines {
                Some(lines) => {
                    all.extend(lines.iter().cloned());
                    let visible =
                        visible.start.saturating_sub(above)..visible.end.saturating_sub(above);
                    color(app, entry, block, &mut all[above..], visible);
                }
                None => all.extend(message(app, entry, width)),
            }
            if let Some(seen) = seen {
                let mut lines = seen.lines(app);
                mark_subagent(entry, &mut lines);
                all.extend(lines);
            }
            #[cfg(test)]
            app.output.count_work(0, all.len());
            all
        });
        if let Some(seen) = seen {
            seen.place(app, begin + above + block.count, &(first..first + height));
        }
        for switch in block.switches.iter().map(|switch| begin + above + switch) {
            if (first..first + height).contains(&switch) {
                let y = area.y + (switch - first) as u16;
                let place = Rect::new(area.x, y, area.width, 1);
                app.hits.borrow_mut().add(place, Target::Fold(entry.id));
            }
        }
    }
    show(i64::MAX, rest.len(), &|_| rest.clone());
    let before = first - window.start;
    draw_recorded(frame, app, Region::Details, &lines, before, area);
    let lines = [first, height, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Output, area, lines);
    (count > height).then_some(super::MORE.0)
}

/// Colors the changed code in the visible lines of a block. The rest is not even parsed.
fn color(
    app: &App,
    entry: &Entry,
    block: &Block,
    lines: &mut [Line<'static>],
    visible: Range<usize>,
) {
    // A line of code can need several rows, and its first one can be above the screen.
    for rows in block.code.chunk_by(|(_, one), (_, other)| one == other) {
        let (Some((first, index)), Some((last, _))) = (rows.first(), rows.last()) else {
            continue;
        };
        if *last < visible.start || visible.end <= *first {
            continue;
        }
        let changes = app.output.changes(entry);
        if let Some((row, marks)) = changes.line(*index) {
            let changed = match row.kind {
                Kind::Removed => theme::REMOVED_WORD,
                _ => theme::ADDED_WORD,
            };
            mark(&mut lines[*first..=*last], &row.text, marks, changed);
        }
    }
}

/// A number for the position in the text, which grows from entry to entry.
fn key(id: EntryId) -> i64 {
    id.run << 32 | i64::from(id.number)
}

/// Says which subagent did something, where that is not clear from the line before.
fn label(app: &App, before: Option<&Entry>, entry: &Entry) -> Option<String> {
    let Subagent { call } = entry.subagent?;
    if let Some(before) = before
        && (before.subagent == entry.subagent
            || before.id.run == entry.id.run && Some(before.id.number) == call)
    {
        return None;
    }
    let mut entries = app.output.log().entries().iter();
    let started = entries.find(|one| one.id.run == entry.id.run && Some(one.id.number) == call);
    let task = started.and_then(|entry| match &entry.what {
        What::Call(call) => call.target.lines().next(),
        _ => None,
    });
    Some(task.map_or("Subagent".into(), |task| format!("Subagent: {task}")))
}

/// What the agent does now, and for how long.
fn status(app: &App, width: usize) -> Line<'static> {
    let log = app.output.log();
    // An agent's own command runs while it waits for its turn, and then the wait says more.
    let waiting = log.entries().last().filter(|entry| is_waiting(entry));
    let running = waiting.or_else(|| log.running());
    let project = app.project.as_ref().map(|project| &*project.path);
    let project = project.unwrap_or(Path::new("/"));
    let text = match running {
        Some(entry) => doing(&entry.line(), project),
        None if log.entries().is_empty() => "Getting ready".into(),
        None if log
            .entries()
            .last()
            .is_some_and(|e| matches!(e.what, What::Ended { .. })) =>
        {
            "Finishing".into()
        }
        None => texts::conversation::THINKING.into(),
    };
    let since = running.map_or(app.output.since, |entry| entry.since);
    status_line(app, &text, since, theme::WORKING, width)
}

/// Whether this is a note about a wait that goes on.
fn is_waiting(entry: &Entry) -> bool {
    matches!(entry.what, What::Note { .. }) && entry.since.is_some()
}

/// Says what an agent does, and since when. It moves once a second.
pub fn status_line(
    app: &App,
    text: &str,
    since: Option<i64>,
    color: Color,
    width: usize,
) -> Line<'static> {
    let now = (app.clock)();
    let time = since.map_or(String::new(), |since| {
        format!(", {}", duration(now - since))
    });
    let marks = [MARK, "\u{2022}"];
    let mark = marks[(now / 1000).rem_euclid(2) as usize];
    let text = cut(text, width.saturating_sub(time.len() + 2));
    Line::from(vec![
        mark.fg(color),
        " ".into(),
        text.fg(color).bold(),
        time.fg(theme::SECONDARY),
    ])
}

/// Such as "1m 12s".
fn duration(milliseconds: i64) -> String {
    let seconds = milliseconds.max(0) / 1000;
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds}s"),
        (0, minutes, seconds) => format!("{minutes}m {seconds}s"),
        (hours, minutes, _) => format!("{hours}h {minutes}m"),
    }
}

/// How long a finished step took, if that is worth a place in a pane of this width.
fn time(entry: &Entry, width: usize) -> Option<String> {
    let is_step = matches!(
        entry.what,
        What::Call(_) | What::Command { .. } | What::Note { .. }
    );
    let took = entry.took.filter(|took| *took >= LONG)?;
    (is_step && width >= WITH_TIMES).then(|| duration(took.try_into().unwrap_or(i64::MAX)))
}

/// Puts a time at the right edge of the first line, which has left room for it.
fn add_time(lines: &mut [Line<'static>], time: String, width: usize) {
    if let Some(line) = lines.first_mut() {
        let space = width.saturating_sub(line.width() + time.len());
        line.push_span(decoration(" ".repeat(space)));
        line.push_span(decoration(time.fg(theme::QUIET)));
    }
}

/// How an entry looks. What a subagent did has a bar at its left.
fn block(app: &App, entry: &Entry, width: usize) -> std::rc::Rc<Block> {
    app.output.block(entry, width, |is_open| {
        if let What::Message { .. } = entry.what {
            return Block {
                width,
                is_open,
                count: message(app, entry, width).len(),
                lines: None,
                switches: Vec::new(),
                is_short: false,
                code: Vec::new(),
            };
        }
        let project = app.project.as_ref().map(|project| &*project.path);
        let project = project.unwrap_or(Path::new("/"));
        let room = width.saturating_sub(indent(entry));
        let time = time(entry, width);
        let reserved = time.as_ref().map_or(0, |time| time.len() + BEFORE_TIME);
        let mut parts = match &entry.what {
            What::Call(call) => format_call(call, project, room, reserved, is_open),
            What::Command {
                command,
                state,
                output,
            } => format_command(command, *state, output, room, reserved, is_open),
            What::Note { text } => {
                Parts::plain(text, theme::SECONDARY, room.saturating_sub(reserved))
            }
            What::Ended { error, denied } => {
                let color = match (error, denied.is_empty()) {
                    (Some(_), _) => theme::FAILED,
                    (None, false) => theme::WARNING,
                    (None, true) => theme::QUIET,
                };
                Parts::plain(&entry.line(), color, room)
            }
            What::Message { .. } => Parts::default(),
        };
        if let Some(time) = time {
            add_time(&mut parts.lines, time, room);
        }
        mark_subagent(entry, &mut parts.lines);
        Block {
            width,
            is_open,
            count: parts.lines.len(),
            is_short: parts.lines.len() == 1,
            lines: Some(parts.lines),
            switches: parts.switches,
            code: parts.code,
        }
    })
}

/// The images that a call opened, which are below it. What marks a subagent comes before them.
fn images(app: &App, entry: &Entry, width: usize) -> Option<Strip> {
    let What::Call(call) = &entry.what else {
        return None;
    };
    let width = width.saturating_sub(indent(entry));
    let files = call.images.iter().map(String::as_str);
    let strip = Strip::new(app, files, Some(LARGEST), width, indent_of(width));
    (!strip.is_empty()).then_some(strip)
}

fn indent(entry: &Entry) -> usize {
    entry.subagent.map_or(0, |_| SUBAGENT_BAR.chars().count())
}

fn mark_subagent(entry: &Entry, lines: &mut [Line<'static>]) {
    if entry.subagent.is_some() {
        for line in lines {
            let bar = decoration(SUBAGENT_BAR.fg(theme::NEXT));
            line.spans.insert(0, bar);
        }
    }
}

fn message(app: &App, entry: &Entry, width: usize) -> Vec<Line<'static>> {
    let What::Message { text } = &entry.what else {
        return Vec::new();
    };
    let room = width.saturating_sub(indent(entry) + 2);
    let mut lines = app.markdown.format(text, room).to_vec();
    for (index, line) in lines.iter_mut().enumerate() {
        let start = if index == 0 { MARK } else { " " };
        let start = format!("{start} ").fg(theme::TEXT);
        line.spans.insert(0, decoration(start));
    }
    mark_subagent(entry, &mut lines);
    lines
}

/// The lines of a block, and which of them open and close it.
#[derive(Default)]
struct Parts {
    lines: Vec<Line<'static>>,
    switches: Vec<usize>,
    /// The same as in [`Block`].
    code: Vec<(usize, usize)>,
}

impl Parts {
    fn plain(text: &str, color: Color, width: usize) -> Self {
        Self {
            lines: wrap_lines(text, width, Style::new().fg(color)),
            ..Self::default()
        }
    }
}

/// The first line of a block: the state, what was done and with what.
struct Title<'a> {
    state: CallState,
    name: String,
    target: &'a str,
    /// The columns at the right that stay free for the time.
    reserved: usize,
    /// Whether a closed block has only the title.
    is_alone: bool,
}

fn format_command(
    command: &str,
    state: CallState,
    output: &Output,
    width: usize,
    reserved: usize,
    is_open: bool,
) -> Parts {
    let title = Title {
        state,
        name: "$".into(),
        target: command,
        reserved,
        is_alone: false,
    };
    format(
        &title,
        &texts(output, state),
        limits(state, RESULT),
        width,
        is_open,
    )
}

fn format_call(call: &Call, project: &Path, width: usize, reserved: usize, is_open: bool) -> Parts {
    let target = relative(&call.target, project);
    let done = call
        .steps
        .iter()
        .filter(|step| step.state == StepState::Done);
    let progress = format!("{} of {} done", done.count(), call.steps.len());
    let mut title = Title {
        state: call.state,
        name: match call.name.as_str() {
            "report_finding" => texts::output::FINDING.into(),
            name => name.to_owned(),
        },
        target: &target,
        reserved,
        is_alone: false,
    };
    if !call.steps.is_empty() {
        title.target = &progress;
        title.name = match call.name.as_str() {
            "report_progress" => texts::output::PROGRESS.into(),
            _ => texts::output::STEPS.into(),
        };
    }
    let mut body: Vec<Body<'_>> = Vec::new();
    for step in &call.steps {
        body.push(Body::Step(&step.text, step.state));
    }
    if call.maybe_others && !call.changes.is_empty() {
        let text = texts::output::MAYBE_OTHERS;
        body.push(Body::Text(text, theme::QUIET));
    }
    let mut index = 0;
    for change in &call.changes {
        let path = relative(&change.path, project);
        // The title has the name already, if this is the only file.
        let name = (path != target).then_some(path);
        body.push(Body::File(change, name));
        let columns = change.lines.iter().filter_map(number).max();
        let columns = columns.map_or(0, |last| last.to_string().len());
        index += Changes::HEAD;
        let lines = (index..).zip(&change.lines);
        body.extend(lines.map(|(index, line)| Body::Diff(line, columns, index)));
        index += change.lines.len();
    }
    if call.more_changes > 0 {
        body.push(Body::MoreFiles(call.more_changes));
    }
    let has_changes = !body.is_empty() && call.steps.is_empty();
    body.extend(texts(&call.output, call.state));
    let limit = match () {
        () if !call.steps.is_empty() => STEPS,
        () if has_changes => CHANGES,
        () => RESULT,
    };
    if let Some(summary) = call.summary.as_ref() {
        title.name.clone_from(summary);
        title.is_alone = true;

        if !is_open {
            return one_line(&title, !body.is_empty(), width);
        }
    }
    let mut limits = limits(call.state, limit);
    if has_changes {
        limits = fold_changes(&mut body, limits, width, is_open);
    }
    format(&title, &body, limits, width, is_open)
}

/// Chooses what a closed block shows of changed files, if there is no room for everything: the
/// names of all files, or the diff of a single one, and the end of the output.
fn fold_changes(
    body: &mut [Body<'_>],
    [start, end]: [usize; 2],
    width: usize,
    is_open: bool,
) -> [usize; 2] {
    let room = width.saturating_sub(indent_of(width)).max(1);
    let rows = |is_counted: fn(&Body<'_>) -> bool| -> usize {
        let counted = body.iter().filter(|part| is_counted(part));
        counted.map(|part| part.rows(room).len()).sum()
    };
    // The note about other commands comes before the files, and the output after them.
    let is_file = |part: &Body<'_>| matches!(part, Body::File(..));
    let first = body.iter().position(is_file).unwrap_or(0);
    let last = body
        .iter()
        .rposition(|part| matches!(part, Body::File(..) | Body::Diff(..) | Body::MoreFiles(_)));
    let output = body[last.map_or(0, |last| last + 1)..].iter();
    let output: usize = output.map(|part| part.rows(room).len()).sum();
    if rows(|_| true) <= start + end + 1 {
        return [start, end];
    }
    let end = end.max(RESULT).min(output);
    if body.iter().filter(|part| is_file(part)).count() < 2 {
        return [start, end];
    }
    let names = rows(|part| matches!(part, Body::File(..) | Body::MoreFiles(_)));
    let above: usize = body[..first].iter().map(|part| part.rows(room).len()).sum();
    if !is_open {
        let is_name = |part: &Body<'_>| matches!(part, Body::File(..) | Body::MoreFiles(_));
        // Only the order between names and the rest changes.
        body[first..].sort_by_key(|part| !is_name(part));
    }
    [above + names, end]
}

/// The columns before a result.
fn indent_of(width: usize) -> usize {
    if width >= 30 { 4 } else { 2 }
}

/// A call whose result is not worth more than its title.
fn one_line(title: &Title<'_>, has_more: bool, width: usize) -> Parts {
    let button = if has_more {
        vec![
            decoration(" "),
            switch(&format!(" + {} ", texts::output::SHOW_BUTTON)),
        ]
    } else {
        Vec::new()
    };
    let room = width.saturating_sub(style::width(&button).into());
    let (mut lines, _) = heading(title, room, 1);
    if let Some(line) = lines.first_mut() {
        line.spans.extend(button);
    }
    Parts {
        lines,
        switches: if has_more { vec![0] } else { Vec::new() },
        code: Vec::new(),
    }
}

/// The rows of a closed block at the start and at the end of a result.
fn limits(state: CallState, limit: usize) -> [usize; 2] {
    match state {
        // Many programs say at last why they failed.
        CallState::Failed => ERROR,
        _ => [limit, 0],
    }
}

fn switch(text: &str) -> Span<'static> {
    let style = Style::new().fg(theme::KEY).bg(theme::BUTTON);
    decoration(Span::styled(text.to_owned(), style))
}

/// A row that has only a switch.
fn switch_row(text: &str) -> Line<'static> {
    vec![left_out(), switch(text)].into()
}

/// The title in at most so many rows, and how many lines of the target are not completely there.
fn heading(title: &Title<'_>, width: usize, rows: usize) -> (Vec<Line<'static>>, usize) {
    let (mark, color) = match title.state {
        CallState::Running => (MARK, theme::WORKING),
        CallState::Worked => (MARK, theme::DONE),
        CallState::Failed => (FAILED, theme::FAILED),
        CallState::Unfinished => (UNFINISHED, theme::WARNING),
    };
    let start = Span::raw(&title.name).width() + 1;
    let room = width.saturating_sub(title.reserved + 2);
    // The name takes the place of these characters in the first row.
    let room = room.max(1);
    let is_wide = start + 8 > room;
    let filler = if is_wide {
        String::new()
    } else {
        "x".repeat(start - 1) + " "
    };
    let mut texts = Vec::new();
    let mut hidden = 0;
    for (index, line) in title.target.lines().enumerate() {
        let line = if index == 0 {
            format!("{filler}{line}")
        } else {
            line.to_owned()
        };
        let mut wrapped = wrap_marked(&line, room);
        if wrapped.is_empty() {
            wrapped.push((String::new(), false));
        }
        let free = rows.saturating_sub(texts.len());
        if wrapped.len() > free {
            hidden += 1;
            wrapped.truncate(free);
        }
        texts.extend(wrapped);
    }
    if hidden > 0
        && let Some((last, goes_on)) = texts.last_mut()
    {
        let is_full = last_width(last) >= room;
        let end = if is_full {
            "\u{2026}\u{2026}"
        } else {
            "\u{2026}"
        };
        // `cut` makes room for the mark in a full row.
        *last = cut(&format!("{last}{end}"), room);
        *goes_on = false;
    }
    let mut lines = vec![Line::from(vec![
        decoration(mark.fg(color).bold()),
        decoration(" "),
        cut(&title.name, room).bold(),
    ])];
    let mut texts = texts.into_iter();
    if is_wide {
        // The target stands below only because there is no room.
        lines[0]
            .spans
            .extend((texts.len() > 0).then(|| line_break(true)));
    } else if let Some((first, goes_on)) = texts.next() {
        let text = first.get(filler.len()..).unwrap_or_default().to_owned();
        let is_empty = text.is_empty();
        if !is_empty {
            lines[0].push_span(" ");
            lines[0].push_span(text);
        }
        lines[0].spans.extend(goes_on.then(|| line_break(is_empty)));
    }
    lines.extend(texts.map(|(text, goes_on)| {
        let mut line = Line::from(vec![decoration("  "), text.into()]);
        line.spans.extend(goes_on.then(|| line_break(false)));
        line
    }));
    (lines, hidden)
}

fn last_width(text: &str) -> usize {
    Span::raw(text).width()
}

/// A part of a result. One of them can need several rows.
enum Body<'a> {
    Text(&'a str, Color),
    LeftOut(usize),
    File(&'a FileChange, Option<String>),
    /// A line, the columns for the numbers of the file, and the index in [`Changes`].
    Diff(&'a DiffLine, usize, usize),
    MoreFiles(usize),
    Step(&'a str, StepState),
}

fn texts(output: &Output, state: CallState) -> Vec<Body<'_>> {
    let color = match state {
        CallState::Failed => theme::FAILED,
        _ => theme::SECONDARY,
    };
    let text = |line| Body::Text(line, color);
    let mut body: Vec<_> = output.start.iter().map(|line| text(line)).collect();
    if output.left_out > 0 {
        body.push(Body::LeftOut(output.left_out));
    }
    body.extend(output.end.iter().map(|line| text(line)));
    if state == CallState::Unfinished {
        body.push(Body::Text(texts::output::UNFINISHED_CALL, theme::WARNING));
    }
    body
}

fn format(
    title: &Title<'_>,
    body: &[Body<'_>],
    [start, end]: [usize; 2],
    width: usize,
    is_open: bool,
) -> Parts {
    let most = if is_open { usize::MAX } else { TARGET };
    let (mut lines, mut hidden) = heading(title, width, most);
    let indent = indent_of(width);
    let room = width.saturating_sub(indent).max(1);
    // Each row with the index of its code.
    let rows = |body: &Body<'_>| -> Vec<(Line<'static>, Option<usize>)> {
        let index = match body {
            Body::Diff(_, _, index) => Some(*index),
            _ => None,
        };
        let rows = body.rows(room).into_iter();
        rows.map(|row| (row, index)).collect()
    };
    let mut result: Vec<(Line<'static>, Option<usize>)> = Vec::new();
    let mut fold = None;
    if is_open {
        result.extend(body.iter().flat_map(rows));
    } else {
        // One row more is shorter than a switch for it.
        let limit = start + end + 1;
        let mut first = 0;
        for part in body {
            let next = rows(part);
            if result.len() + next.len() > limit {
                break;
            }
            result.extend(next);
            first += 1;
        }
        if first < body.len() {
            let mut counted = 0;
            result.clear();
            for part in body {
                let next = rows(part);
                let free = start - result.len();
                let fits = next.len() <= free;
                result.extend(next.into_iter().take(free));
                if !fits {
                    break;
                }
                counted += 1;
            }
            let mut last = Vec::new();
            for part in body[counted..].iter().rev() {
                let next = rows(part);
                if last.len() + next.len() > end {
                    break;
                }
                last.extend(next.into_iter().rev());
                counted += 1;
            }
            let left_out = body.iter().map(|part| match part {
                Body::LeftOut(lines) | Body::Diff(DiffLine::LeftOut(lines), ..) => lines - 1,
                _ => 0,
            });
            hidden += body.len() - counted + left_out.sum::<usize>();
            fold = Some(result.len());
            result.push((Line::default(), None));
            result.extend(last.into_iter().rev());
        }
        if hidden > 0 {
            let plural = if hidden == 1 { "" } else { "s" };
            let button = switch_row(&format!(" + {hidden} line{plural} "));
            match fold {
                Some(row) => result[row] = (button, None),
                None => {
                    fold = Some(result.len());
                    result.push((button, None));
                }
            }
        }
    }
    // Only what was closed before can be closed again.
    let is_longer = || {
        !format(title, body, [start, end], width, false)
            .switches
            .is_empty()
    };

    if is_open && (title.is_alone && !body.is_empty() || is_longer()) {
        fold = Some(result.len());
        result.push((
            switch_row(&format!(" \u{2212} {} ", texts::output::SHOW_LESS_BUTTON)),
            None,
        ));
    }
    let count = lines.len();
    let mut code = Vec::new();
    for (index, (mut line, code_index)) in result.into_iter().enumerate() {
        let space = match (index, indent) {
            (0, 4) => format!("  {RESULT_MARK}"),
            _ => " ".repeat(indent),
        };
        line.spans.insert(0, decoration(space.fg(theme::QUIET)));
        code.extend(code_index.map(|code_index| (lines.len(), code_index)));
        lines.push(line);
    }
    let switches = fold.map(|row| vec![0, count + row]);
    Parts {
        lines,
        switches: switches.unwrap_or_default(),
        code,
    }
}

/// The number of a line, if the agent reported it.
fn number(line: &DiffLine) -> Option<u32> {
    match line {
        DiffLine::Added(number, _) | DiffLine::Removed(number, _) | DiffLine::Same(number, _) => {
            *number
        }
        DiffLine::Gap | DiffLine::LeftOut(_) => None,
    }
}

impl Body<'_> {
    fn rows(&self, width: usize) -> Vec<Line<'static>> {
        let plain = |text: &str, color: Color| {
            let mut lines = wrap_lines(text, width, Style::new().fg(color));
            if lines.is_empty() {
                lines.push(Line::default());
            }
            lines
        };
        let missing = |lines: usize| {
            let text = format!("\u{2026} {lines} lines are only in the files of the run");
            plain(&text, theme::QUIET)
        };
        match self {
            Self::Text(text, color) => plain(text, *color),
            Self::LeftOut(lines) | Self::Diff(DiffLine::LeftOut(lines), ..) => missing(*lines),
            Self::MoreFiles(1) => plain("1 more file changed", theme::SECONDARY),
            Self::MoreFiles(files) => {
                plain(&format!("{files} more files changed"), theme::SECONDARY)
            }
            Self::File(change, name) => plain(&summary(change, name.as_deref()), theme::SECONDARY),
            Self::Diff(line, columns, _) => diff_rows(line, *columns, width),
            Self::Step(text, state) => {
                let (mark, color, text_color) = match state {
                    StepState::Done => ("\u{2713}", theme::DONE, theme::SECONDARY),
                    StepState::Current => (style::CURRENT, theme::WORKING, theme::TEXT),
                    StepState::Open => ("\u{25cb}", theme::WAITING, theme::SECONDARY),
                };
                let mut mark = mark;
                let style = Style::new().fg(text_color);
                let lines = wrap_lines(text, width.saturating_sub(2), style).into_iter();
                let lines = lines.map(|mut line| {
                    let mark = std::mem::replace(&mut mark, " ");
                    let mark = decoration(mark.fg(color).bold());
                    line.spans.splice(0..0, [mark, decoration(" ")]);
                    line
                });
                lines.collect()
            }
        }
    }
}

/// What happened to a file, such as "Added 3 lines, removed 1 line".
fn summary(change: &FileChange, name: Option<&str>) -> String {
    let count = |lines: usize| match lines {
        1 => "1 line".to_owned(),
        _ => format!("{lines} lines"),
    };
    let what = match (change.kind, change.added, change.removed) {
        (ChangeKind::Added, 0, _) => "New file".into(),
        (ChangeKind::Added, added, _) => format!("New file with {}", count(added)),
        (ChangeKind::Deleted, _, 0) => "Deleted".into(),
        (ChangeKind::Deleted, _, removed) => format!("Deleted with {}", count(removed)),
        (ChangeKind::Changed, 0, 0) => "Changed".into(),
        (ChangeKind::Changed, added, 0) => format!("Added {}", count(added)),
        (ChangeKind::Changed, 0, removed) => format!("Removed {}", count(removed)),
        (ChangeKind::Changed, added, removed) => {
            format!("Added {}, removed {}", count(added), count(removed))
        }
    };
    match name {
        Some(name) => format!("{name}: {what}"),
        None => what,
    }
}

/// A line of a changed file. Its background reaches to the end of the row.
fn diff_rows(line: &DiffLine, columns: usize, width: usize) -> Vec<Line<'static>> {
    let (sign, text, color, background) = match line {
        DiffLine::Added(_, text) => ("+", text, theme::ADDED, Some(theme::ADDED_LINE)),
        DiffLine::Removed(_, text) => ("-", text, theme::REMOVED, Some(theme::REMOVED_LINE)),
        DiffLine::Same(_, text) => (" ", text, theme::SECONDARY, None),
        DiffLine::Gap | DiffLine::LeftOut(_) => {
            let space = " ".repeat(columns.saturating_sub(1));
            let mark = format!("{space}\u{22ee}").fg(theme::QUIET);
            return vec![vec![left_out(), decoration(mark)].into()];
        }
    };
    // Without any numbers, there is no column for them.
    let gap = usize::from(columns > 0);
    let room = width.saturating_sub(columns + gap + 2).max(1);
    let mut start = match number(line) {
        Some(number) => format!("{number:>columns$}"),
        None => " ".repeat(columns),
    };
    let mut sign = sign;
    let mut texts = wrap_marked(text, room);
    if texts.is_empty() {
        texts.push((String::new(), false));
    }
    let rows = texts.into_iter().map(|(text, goes_on)| {
        let start = std::mem::replace(&mut start, " ".repeat(columns));
        let sign = std::mem::replace(&mut sign, " ");
        // The space after the last word can be outside of the row.
        let free = room.saturating_sub(last_width(&text));
        let style = match background {
            Some(background) => Style::new().bg(background),
            None => Style::new(),
        };
        let number = format!("{start}{}", " ".repeat(gap));
        let mut line = Line::from(vec![
            decoration(Span::styled(number, style.fg(theme::SECONDARY))),
            decoration(Span::styled(format!("{sign} "), style.fg(color))),
            Span::styled(text, style.fg(theme::TEXT)),
            decoration(Span::styled(" ".repeat(free), style)),
        ]);
        line.spans.extend(goes_on.then(|| line_break(false)));
        line
    });
    rows.collect()
}

#[cfg(test)]
mod tests;
