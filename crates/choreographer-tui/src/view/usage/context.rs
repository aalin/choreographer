//! What fills the context of an agent: a bar for each kind of content, and the largest items.

use super::{LYING, Rows, draw_button, draw_notes, draw_text, filling, name, purpose, start_of};
use crate::app::App;
use crate::app::scrollbars::Scrolled;
use crate::mouse::Target;
use crate::theme::{self, Color};
use crate::usage::context::Context;
use crate::usage::{Of, bar, percents, short};
use crate::view::{cut, draw_scrollbar, model, style};
use choreographer_core::usage::{ContextItem, ContextKind, SessionContext};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// The names of the kinds, and the size of what is in front of the bars.
const NAMES: usize = 20;

pub fn draw(frame: &mut Frame<'_>, app: &App, of: &Of, context: &Context, area: Rect) {
    let grown = app.spent.grown(&app.animations);
    let mut rows = Rows { area };
    let space = u16::from(area.height >= 16);
    rows.next(space);
    let line = rows.next(1);
    let title = name(app, of, line.width.into(), Style::new().bold());
    frame.render_widget(Line::from(title), line);
    draw_session(frame, app, context, rows.next(1));
    let Some(session) = &context.session else {
        let text = match &context.problem {
            Some(problem) => format!("The context cannot be read: {problem}"),
            None if context.is_empty => "No agent has worked on this yet.".into(),
            None => "Reading what the agent did\u{2026}".into(),
        };
        rows.next(space);
        draw_text(frame, &text, rows.area);
        return;
    };
    frame.render_widget(size(session), rows.next(1));
    draw_notes(frame, notes(session), &mut rows);
    let mut explained = "~ estimated from the length of the text".to_owned();
    if session
        .parts
        .iter()
        .any(|(kind, _)| *kind == ContextKind::NotVisible)
    {
        explained += ". Not visible are thoughts, and later messages to the agent";
    }
    let line = rows.next(1);
    let explained = cut(&explained, line.width.into());
    frame.render_widget(explained.fg(theme::SECONDARY), line);
    rows.next(space);

    let area = rows.area;
    let lines = lines(session, area.width.into(), grown);
    let (count, visible) = (lines.len(), usize::from(area.height));
    let first = context.top.get().min(count.saturating_sub(visible));
    context.top.set(first);
    for (text, line) in lines.into_iter().skip(first).zip(area.rows()) {
        frame.render_widget(text, line);
    }
    let lines = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::UsedRuns, area, lines);
}

/// Which session it is, and the buttons for the others.
fn draw_session(frame: &mut Frame<'_>, app: &App, context: &Context, line: Rect) {
    let mut end = line.right();
    let (has_earlier, has_later) = context.others();
    let buttons = [(has_later, ']', "Later"), (has_earlier, '[', "Earlier")];
    for (_, key, text) in buttons.into_iter().filter(|(exists, ..)| *exists) {
        let button = style::action(&key.to_string(), text);
        let start = end.saturating_sub(style::width(&button)).max(line.x);
        let target = Target::Key(KeyCode::Char(key).into());
        draw_button(frame, app, (start, line), button, target);
        end = start.saturating_sub(1);
    }
    let Some(session) = &context.session else {
        return;
    };
    let start = start_of(app, session.started_at);
    let place = format!("{} of {}", session.index + 1, session.count);
    let mut text = format!("{}, {start}, {place}", purpose(session.purpose));
    if let Some(model) = session.model.as_deref().and_then(model::name) {
        text += &format!(", {model}");
    }
    let width = end.saturating_sub(line.x);
    let text = cut(&text, width.into());
    frame.render_widget(text, Rect { width, ..line });
}

/// The measured size of the whole context.
fn size(session: &SessionContext) -> Line<'static> {
    let when = match session.is_running {
        true => "so far",
        false => "at the end",
    };
    Line::from(match session.measured {
        Some(size) => vec![
            short(size).bold(),
            format!(" tokens {when}, measured").fg(theme::SECONDARY),
        ],
        None => vec![
            "The agent did not report the size. These are only the parts that are visible."
                .fg(theme::SECONDARY),
        ],
    })
}

fn notes(session: &SessionContext) -> Vec<String> {
    let mut notes = Vec::new();
    match session.compactions {
        0 => {}
        1 => notes.push("Compacted once. This is what is there since then".into()),
        times => notes.push(format!(
            "Compacted {times} times. This is what is there since the last time"
        )),
    }
    if session.is_incomplete {
        notes.push("Some of the output is missing, so parts can be missing or too small".into());
    }
    notes
}

fn kind_name(kind: ContextKind) -> &'static str {
    match kind {
        ContextKind::Instructions => "Instructions",
        ContextKind::Summary => "Summary",
        ContextKind::Files => "Files read",
        ContextKind::Commands => "Output of commands",
        ContextKind::Tools => "Other tools",
        ContextKind::Own => "Agent's own text",
        ContextKind::NotVisible => "Not visible",
    }
}

/// The filling of a kind, which says how its size is known, and its color.
fn look(kind: ContextKind) -> (usize, Color) {
    match kind {
        ContextKind::Instructions => (0, theme::ACCENT),
        ContextKind::NotVisible => (2, theme::SECONDARY),
        _ => (1, theme::ACCENT),
    }
}

/// A bar that lies, and always has `width` columns.
fn lying(kind: ContextKind, size: u64, scale: u64, width: usize, grown: f32) -> Vec<Span<'static>> {
    let (part, color) = look(kind);
    let mut parts = [0; 3];
    parts[part] = size;
    let cells = bar(parts, scale, width, grown);
    let free = width - cells.len();
    let cells = cells.into_iter();
    let cells = cells.map(|(part, eighths)| filling(part, eighths, &LYING).fg(color));
    cells.chain([" ".repeat(free).into()]).collect()
}

/// The kinds with their bars, and the largest items below.
fn lines(session: &SessionContext, width: usize, grown: f32) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let sizes = ContextKind::ALL.map(|kind| {
        let mut parts = session.parts.iter();
        parts
            .find(|(of, _)| *of == kind)
            .map_or(0, |(_, size)| *size)
    });
    let shares = percents(sizes);
    let scale = sizes.into_iter().max().unwrap_or(0);
    // The size, and the share of the whole if that is known.
    let bars = width.saturating_sub(NAMES + 9 + 5).min(60);
    for (index, kind) in ContextKind::ALL.into_iter().enumerate() {
        let size = sizes[index];
        if size == 0 {
            continue;
        }
        let mut spans = vec![format!("{:<NAMES$}", kind_name(kind)).into()];
        spans.extend(lying(kind, size, scale, bars, grown));
        let mark = if kind == ContextKind::Instructions {
            ""
        } else {
            "~"
        };
        spans.push(format!("{:>9}", format!("{mark}{}", short(size))).bold());
        if session.measured.is_some() {
            let share = match shares[index] {
                0 => "<1%".into(),
                share => format!("{share}%"),
            };
            spans.push(format!("{share:>5}").fg(theme::SECONDARY));
        }
        lines.push(Line::from(spans));
    }
    if session.items.is_empty() {
        return lines;
    }
    lines.push(Line::default());
    lines.push(Line::from("Largest items".fg(theme::HEADING).bold()));
    let scale = session.items.iter().map(|item| item.tokens).max();
    let times = if width >= 60 { 17 } else { 0 };
    let bars = (width / 5).min(24);
    let names = width.saturating_sub(times + bars + 9 + 1);
    for item in &session.items {
        let name = item_name(item, names);
        let free = (names + 1).saturating_sub(Span::raw(&name).width());
        let mut spans = vec![name.into(), " ".repeat(free).into()];
        spans.extend(lying(
            item.kind,
            item.tokens,
            scale.unwrap_or(0),
            bars,
            grown,
        ));
        spans.push(format!("{:>9}", format!("~{}", short(item.tokens))).bold());
        if times > 0 {
            spans.push(format!("{:>times$}", often(item)).fg(theme::SECONDARY));
        }
        lines.push(Line::from(spans));
    }
    lines
}

/// Such as "read 3 times".
fn often(item: &ContextItem) -> String {
    let what = match item.kind {
        ContextKind::Files => "read",
        ContextKind::Commands => "run",
        ContextKind::Tools => "called",
        ContextKind::Own => "written",
        ContextKind::Instructions | ContextKind::Summary | ContextKind::NotVisible => {
            return String::new();
        }
    };
    match item.times {
        1 => format!("{what} once"),
        times => format!("{what} {times} times"),
    }
}

/// The name in at most `width` columns. The name of a file stays visible.
fn item_name(item: &ContextItem, width: usize) -> String {
    let words = item.name.split(' ').count();
    match item.kind {
        ContextKind::Files => cut_before_end(&item.name, 0, width),
        // Such as "Edit" with a path.
        ContextKind::Own | ContextKind::Tools if words == 2 => {
            let start = item.name.find(' ').map_or(0, |space| space + 1);
            cut_before_end(&item.name, start, width)
        }
        _ => cut(&item.name, width),
    }
}

/// Leaves out what does not fit behind the first `start` bytes.
fn cut_before_end(text: &str, start: usize, width: usize) -> String {
    let columns = |text: &str| Span::raw(text).width();
    if columns(text) <= width {
        return text.to_owned();
    }
    let (start, rest) = text.split_at(start);
    let room = width.saturating_sub(columns(start) + 1);
    let mut ends = rest.char_indices().map(|(index, _)| &rest[index..]);
    let end = ends.find(|end| columns(end) <= room).unwrap_or_default();
    cut(&format!("{start}\u{2026}{end}"), width)
}

#[cfg(test)]
mod tests;
