//! Messages to a worker, in its output and in the review of its work, and what the box says in
//! which the user writes one.

use super::{chat, with_bar, wrap};
use crate::app::App;
use crate::form::{Form, Purpose};
use crate::theme;
use choreographer_core::activity::{Entry, EntryId, What};
use choreographer_core::assignment::WorkMessage;
use choreographer_core::graph::Author;
use choreographer_core::protocol::Speaker;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use std::collections::HashMap;

/// A whole message with who wrote it, when, and whether the worker has read it.
pub fn message(app: &App, message: &WorkMessage, width: usize) -> Vec<Line<'static>> {
    let (name, color, _) = chat::look(match message.by {
        Author::User => Speaker::User,
        Author::Planner => Speaker::Planner,
        Author::Mcp => Speaker::Mcp,
    });
    let day = |at| chat::zoned(app, at).date();
    let mut time = chat::time(app, message.sent_at);
    let (sent, today) = (day(message.sent_at), day((app.clock)()));
    if sent != today {
        time = format!("{}, {time}", chat::day_name(sent, today));
    }
    let (state, state_color) = match message.delivered_at {
        Some(_) => ("\u{2713}\u{2713} Read by the worker", theme::QUIET),
        None => ("\u{25cb} Not read yet", theme::WARNING),
    };
    let head = Line::from(vec![
        name.fg(color).bold(),
        format!("  {time}  ").fg(theme::QUIET),
        state.fg(state_color),
    ]);
    let width = width.saturating_sub(2);
    let mut lines = match head.width() <= width {
        true => vec![head],
        false => {
            let [name, time, state] = head.spans.try_into().expect("it has three parts");
            vec![vec![name, time].into(), state.into()]
        }
    };
    lines.extend(app.markdown.format(&message.text, width).iter().cloned());
    with_bar(lines, color)
}

/// Where the messages are in the output.
pub struct Arranged<'a> {
    /// The worker read them before everything that is still in the output.
    pub earlier: Vec<&'a WorkMessage>,
    /// The notes of the daemon about messages, at the start of the turns that got them. The
    /// message takes the place of its last note, and the others are left out.
    pub noted: HashMap<EntryId, Option<&'a WorkMessage>>,
    pub unread: Vec<&'a WorkMessage>,
}

/// Entries have no time, but the daemon notes each message where a turn begins with it.
pub fn arrange<'a>(messages: &'a [WorkMessage], entries: &[Entry]) -> Arranged<'a> {
    let mut arranged = Arranged {
        earlier: Vec::new(),
        noted: HashMap::new(),
        unread: Vec::new(),
    };
    if messages.is_empty() {
        return arranged;
    }
    let notes = entries.iter().filter_map(|entry| match &entry.what {
        What::Note { text } if messages.iter().any(|message| is_about(text, message)) => {
            Some((entry.id, text))
        }
        _ => None,
    });
    let notes: Vec<_> = notes.collect();
    arranged.noted = notes.iter().map(|(id, _)| (*id, None)).collect();
    // From the end, because a turn that failed early is noted before the one that got it.
    let mut taken = Vec::new();
    for message in messages.iter().rev() {
        let mut free = notes.iter().rev().filter(|(id, _)| !taken.contains(id));
        let note = free.find(|(_, text)| is_about(text, message));
        taken.extend(note.map(|(id, _)| *id));
        match (message.delivered_at, note) {
            (None, _) => arranged.unread.push(message),
            (Some(_), Some((id, _))) => drop(arranged.noted.insert(*id, Some(message))),
            (Some(_), None) => arranged.earlier.push(message),
        }
    }
    arranged.earlier.reverse();
    arranged.unread.reverse();
    arranged
}

/// Whether this is what `line` in the daemon's `steer.rs` says about the message. It leaves out
/// the middle of a long one.
fn is_about(note: &str, message: &WorkMessage) -> bool {
    let who = match message.by {
        Author::User => "You",
        Author::Planner => "The planner",
        Author::Mcp => "A connected agent",
    };
    let note = note.strip_prefix(who);
    let Some(note) = note.and_then(|note| note.strip_prefix(" wrote to the worker: ")) else {
        return false;
    };
    let words: Vec<_> = message.text.split_whitespace().collect();
    let words = words.join(" ");
    let is_cut = || {
        let (start, rest) = note.split_once(" \u{2026} ")?;
        let (_, end) = rest.split_once(" characters left out \u{2026} ")?;
        Some(words.starts_with(start) && words.ends_with(end))
    };
    note == words || is_cut().unwrap_or(false)
}

/// What happens with the message in this box, or why it cannot be sent now.
pub fn outlook(app: &App, form: &Form, width: u16) -> Vec<Line<'static>> {
    let Purpose::Worker { assignment } = form.purpose else {
        return Vec::new();
    };
    let (text, color) = match app.message_outlook(assignment) {
        Ok(text) => (text.to_owned(), theme::SECONDARY),
        Err(why) => (format!("Not possible now: {why}."), theme::FAILED),
    };
    let lines = wrap(&text, width.into()).into_iter();
    lines.map(|line| line.fg(color).into()).collect()
}

/// Draws that above the text, and returns what is left for the text.
pub fn draw_outlook(frame: &mut Frame<'_>, app: &App, form: &Form, area: Rect) -> Rect {
    let lines = outlook(app, form, area.width);
    // The user has to see the text, too.
    let height = (lines.len() as u16).min(area.height.saturating_sub(1));
    let [top, rest] =
        Layout::vertical([Constraint::Length(height), Constraint::Fill(1)]).areas(area);
    frame.render_widget(Paragraph::new(lines), top);
    rest
}
