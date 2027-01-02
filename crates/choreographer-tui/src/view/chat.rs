//! A conversation, with the planner or about an idea.
//!
//! Each message is a bubble, with those of the user at the right. What follows each other is a
//! group with one name and one time. Everything that is not a part of a message is decoration, so
//! that it is never copied.

use super::choice::option_lines;
use super::output::status_line;
use super::seen::Strip;
use super::{
    cut, draw_message, draw_rows, draw_text, form_height, from_edge, mark, message_form, paused,
    preview, sentence, style, who, wrap,
};
use crate::app::place::Place;
use crate::app::scrollbars::Scrolled;
use crate::app::sent::Sent;
use crate::app::{App, WRITING, architect};
use crate::mouse::Target;
use crate::panes::Columns;
use crate::previews::LARGEST_SEEN;
use crate::selection::{Region, decoration, left_out};
use crate::theme::{self, Color};
use choreographer_core::doing::doing;
use choreographer_core::fresh::WAITS;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::{QuestionId, title};
use choreographer_core::report::{self, Outcome, outcome};
use choreographer_core::text::is_unsafe;
use choreographer_core::{search, topic};
use choreographer_texts::tui as texts;
use jiff::civil::Date;
use jiff::{Timestamp, Zoned};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::{Deref, Range};
use std::rc::Rc;

/// Messages belong together if there is less time between them, in milliseconds.
const GROUP: i64 = 5 * 60 * 1000;
/// From this width on, a bubble leaves so much free that everybody sees its side.
const WIDE: usize = 50;
const PERCENT: usize = 85;
/// What is free next to a bubble in a pane that is narrower.
const INDENT: usize = 2;
/// The columns of a bubble that are not for its text: the bar, and a space on both sides.
const FRAME: usize = 3;
/// The free column at the left of the pane.
const MARGIN: usize = 1;

/// Something in the conversation, with the lines that it needs.
struct Entry<'a> {
    id: i64,
    speaker: Speaker,
    at: i64,
    body: Body<'a>,
    /// It is the first one of a day, or of a group.
    starts_day: bool,
    starts_group: bool,
    /// The lines of its text.
    text: usize,
    /// What the planner opened after it.
    seen: Option<Strip>,
}

#[derive(Clone, Copy)]
enum Body<'a> {
    /// The index of a message.
    Message(usize),
    Sent(&'a Sent),
    /// What the agent writes now.
    Writing(&'a [Line<'static>]),
    /// What the agent does while it writes nothing, or why it does nothing.
    Status(&'a Status),
}

#[derive(Default)]
struct Status {
    lines: Vec<Line<'static>>,
    /// The button that stops the architect: its line, and its columns.
    stop: Option<(usize, Range<usize>)>,
}

impl Entry<'_> {
    fn is_bubble(&self) -> bool {
        self.speaker != Speaker::Event && !matches!(self.body, Body::Status(_))
    }

    /// The lines above its text.
    fn head(&self) -> usize {
        usize::from(self.starts_day) + usize::from(self.starts_group)
    }

    /// The lines below its text.
    fn foot(&self) -> usize {
        match self.body {
            Body::Sent(Sent {
                problem: Some(_), ..
            }) => 2,
            _ => usize::from(self.is_bubble()),
        }
    }

    fn height(&self) -> usize {
        self.head() + self.text + self.below()
    }

    fn images(&self) -> usize {
        self.seen.as_ref().map_or(0, Strip::height)
    }

    /// Everything below its text.
    fn below(&self) -> usize {
        self.foot() + self.images()
    }
}

/// Lines that are only copied if they have to be.
enum Text<'a> {
    Shared(Rc<[Line<'static>]>),
    Borrowed(&'a [Line<'static>]),
    Own(Vec<Line<'static>>),
}

impl Deref for Text<'_> {
    type Target = [Line<'static>];

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Shared(lines) => lines,
            Self::Borrowed(lines) => lines,
            Self::Own(lines) => lines,
        }
    }
}

/// The conversation with the planner. With three panes, the box for messages is below it.
pub fn draw_planner(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let above = paused::height_above(app, area.width);
    let height = match message_form(app) {
        _ if app.panes.columns.get() != Columns::Three => 0,
        Some((form, has_focus)) => form_height(app, form, has_focus, area) + above,
        _ if area.height < 8 + above => 1,
        _ => 3 + above,
    };
    let [area, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
    if height > 0 {
        draw_message(frame, app, bottom);
    }
    if app.chat.messages.is_empty() && app.chat.sent.is_empty() {
        let hint = texts::conversation::EMPTY;
        draw_hint(frame, app, hint, area);
        return None;
    }
    draw_talk(frame, app, area)
}

/// Says why there is no conversation.
pub fn draw_hint(frame: &mut Frame<'_>, app: &App, hint: &str, area: Rect) {
    let now = app.animations.now().filter(|_| app.pulse.has_shades);
    app.talk().appearing.advance(std::iter::empty(), now);
    let style = Style::new().fg(theme::SECONDARY);
    let lines = sentence::lines(app, &wrap(hint, area.width.into()), style);
    sentence::add_buttons(app, &lines, area);
    draw_rows(frame, lines, area);
}

/// Draws the messages of the conversation that is on the screen.
pub fn draw_talk(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let width = area.width as usize;
    let now = app.animations.now().filter(|_| app.pulse.has_shades);
    let area = from_edge(area);
    let height = area.height as usize;
    let mut writing = app.talk().writing.borrow_mut();
    writing.format(room(width));
    let status = agent_status(app, width, !writing.lines().is_empty());
    let entries = entries(app, width, writing.lines(), &status);
    let sizes: Vec<_> = entries.iter().map(|one| (one.id, one.height())).collect();
    if let Some(place) = place(app)
        && let Some(entry) = entries.iter().find(|entry| entry.id == place.id)
        && place.arrive((app.clock)())
    {
        // The passage can be far down in a long message.
        let lines = entry_lines(app, entry, width, 0..usize::MAX);
        let line = place.line(&lines).unwrap_or(0);
        app.talk().follow.go_to(place.id, line);
    }
    let first = app.talk().follow.first(&sizes, height);
    let count: usize = sizes.iter().map(|(_, size)| size).sum();
    // The button must not come or go under the mouse while it selects text.
    let is_selecting = app.selecting.borrow().dragged() == Some(Region::Conversation);
    let has_button = match is_selecting {
        true => app.talk().has_newest_button.get(),
        false => first + height < count && height > 2,
    };
    app.talk().has_newest_button.set(has_button);
    let [area, button] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(u16::from(has_button)),
    ])
    .areas(area);
    // Only what is visible is built, because a conversation can have many thousand lines.
    let build = |needed: Range<usize>| {
        let mut lines = Vec::new();
        let mut start = 0;
        for entry in &entries {
            let line = |line: usize| line.saturating_sub(start).min(entry.height());
            let visible = line(needed.start)..line(needed.end);
            start += entry.height();
            if !visible.is_empty() {
                lines.extend(entry_lines(app, entry, width, visible));
            }
        }
        lines
    };
    let place = (Region::Conversation, Scrolled::Conversation);
    let behind = frame.buffer_mut().cell(area.as_position()).map(|c| c.bg);
    let hint = draw_text(frame, app, place, &sizes, first, area, build);
    let visible = first..first + area.height as usize;
    let mut start = 0;
    let messages = entries.iter().filter_map(|entry| {
        let lines = start..start + entry.height();
        start = lines.end;
        let is_visible = lines.start < visible.end && lines.end > visible.start;
        (!matches!(entry.body, Body::Status(_))).then_some((entry.id, is_visible))
    });
    app.talk().appearing.advance(messages, now);
    let mut start = 0;
    for entry in &entries {
        let lines = start..start + entry.height();
        start = lines.end;
        place_images(app, entry, &lines, room(width), &visible);
        if let Some(seen) = &entry.seen {
            seen.place(app, lines.end - seen.height(), &visible);
        }
        if lines.start >= visible.end {
            continue;
        }
        if let Body::Message(_) = entry.body {
            app.talk().seen.set(app.talk().seen.get().max(entry.id));
        }
        if lines.end > visible.start {
            if let Some(behind) = behind {
                let top = lines.start.max(visible.start) - visible.start;
                let bottom = lines.end.min(visible.end) - visible.start;
                let rows = Rect {
                    y: area.y + top as u16,
                    height: (bottom - top) as u16,
                    ..area
                };
                let buffer = frame.buffer_mut();
                (app.talk().appearing).draw(buffer, entry.id, rows, behind, &app.animations);
            }
            add_target(app, entry, lines, width, area, &visible);
        }
    }
    draw_newest_button(frame, app, button);
    hint
}

/// The columns that a bubble may have in a pane with `width` columns.
fn widest(width: usize) -> usize {
    let widest = match width {
        WIDE.. => width * PERCENT / 100,
        _ => width.saturating_sub(INDENT),
    };
    widest.max(FRAME + 1)
}

/// The columns for text in the widest bubble.
fn room(width: usize) -> usize {
    widest(width) - FRAME
}

pub(super) fn zoned(app: &App, at: i64) -> Zoned {
    let at = Timestamp::from_millisecond(at).unwrap_or_default();
    at.to_zoned(app.zone.clone())
}

pub(super) fn time(app: &App, at: i64) -> String {
    zoned(app, at).strftime("%H:%M").to_string()
}

/// Such as "Today" or "Mon 28 December".
pub(super) fn day_name(day: Date, today: Date) -> String {
    if day == today {
        return texts::conversation::TODAY.into();
    }
    if day.tomorrow().is_ok_and(|next| next == today) {
        return texts::conversation::YESTERDAY.into();
    }
    let format = match day.year() == today.year() {
        true => "%a %-d %B",
        false => "%a %-d %B %Y",
    };
    day.strftime(format).to_string()
}

/// Everything in the conversation, without building its lines.
fn entries<'a>(
    app: &'a App,
    width: usize,
    writing: &'a [Line<'static>],
    status: &'a Status,
) -> Vec<Entry<'a>> {
    let room = room(width);
    let mut entries: Vec<Entry<'a>> = Vec::new();
    let mut last_day = None;
    // What a connected agent answers, or writes in an idea, has a title of its own, and so has a
    // question to the architect.
    let is_titled = |body: Body<'_>| match body {
        Body::Message(index) => {
            let message = &app.talk().messages[index];
            message.for_architect || title_of_agent(message).is_some()
        }
        Body::Sent(sent) => sent.is_for_architect(),
        _ => false,
    };
    let mut add = |id, speaker, at, body, text, seen| {
        let day = zoned(app, at).date();
        let starts_day = last_day.replace(day) != Some(day);
        let last = entries.last();
        let goes_on = last.is_some_and(|last| {
            let is_near = last.speaker == speaker && at - last.at < GROUP;
            is_near && !is_titled(last.body) && !is_titled(body)
        });
        entries.push(Entry {
            id,
            speaker,
            at,
            body,
            starts_day,
            starts_group: speaker != Speaker::Event && (starts_day || !goes_on),
            text,
            seen,
        });
    };
    for (index, message) in app.talk().messages.iter().enumerate() {
        let text = match message.speaker {
            Speaker::Event => event_text(app, message, width).len(),
            _ => match question_text(app, index, room) {
                Some(lines) => lines.len(),
                None => said_height(app, message, room),
            },
        };
        let text = text + usize::from(message.is_unfinished);
        let body = Body::Message(index);
        let seen = opened_after(app, index, width);
        add(message.id, message.speaker, message.at, body, text, seen);
    }
    for sent in &app.talk().sent {
        let text = said(app, sent.said(), sent_lines(sent, room), room).len();
        let body = Body::Sent(sent);
        add(sent.id, Speaker::User, sent.at, body, text, None);
    }
    if !writing.is_empty() {
        let (body, now) = (Body::Writing(writing), (app.clock)());
        add(WRITING, Speaker::Planner, now, body, writing.len(), None);
    }
    if !status.lines.is_empty() {
        entries.push(Entry {
            id: i64::MAX,
            speaker: Speaker::Planner,
            at: 0,
            body: Body::Status(status),
            starts_day: false,
            starts_group: false,
            text: status.lines.len(),
            seen: None,
        });
    }
    entries
}

/// The images that the planner opened after this message and before the next one.
fn opened_after(app: &App, index: usize, width: usize) -> Option<Strip> {
    let messages = &app.talk().messages;
    let id = messages[index].id;
    // Nobody knows where they belong if the messages around them are left out.
    if app.ideas.is_open() || app.talk().gap == Some(id) {
        return None;
    }
    let next = messages.get(index + 1).map(|next| next.id);
    let files = app.seen.after(id, index == 0, next);
    // They begin below the text of the planner.
    let indent = MARGIN + FRAME - 1;
    let strip = Strip::new(app, files, Some(LARGEST_SEEN), widest(width), indent);
    (!strip.is_empty()).then_some(strip)
}

/// The text of an entry, as wide as its place allows.
fn text_of<'a>(app: &App, entry: &Entry<'a>, width: usize) -> Text<'a> {
    let room = room(width);
    let index = match entry.body {
        Body::Message(index) => index,
        Body::Sent(sent) => return said(app, sent.said(), sent_lines(sent, room), room),
        Body::Writing(lines) => return Text::Borrowed(lines),
        Body::Status(status) => return Text::Borrowed(&status.lines),
    };
    let message = &app.talk().messages[index];
    if message.speaker == Speaker::Event {
        return Text::Own(event_lines(app, message, width));
    }
    let text = match question_text(app, index, room) {
        Some(lines) => Text::Own(lines),
        None => said(app, &message.text, image_lines(app, message, room), room),
    };
    if !message.is_unfinished {
        return text;
    }
    let mut lines = text.to_vec();
    lines.push(decoration("\u{25cb} Not finished".fg(theme::WARNING)).into());
    Text::Own(lines)
}

/// The images of a message, each with its name below.
fn image_lines(app: &App, message: &ChatMessage, room: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for image in &message.images {
        lines.extend(preview::rows(app, image, room));
        lines.push(preview::name(app, image, room).into());
    }
    lines
}

/// They get their numbers from the daemon, and can only be opened when it has them.
fn sent_lines(sent: &Sent, room: usize) -> Vec<Line<'static>> {
    let names = sent.images.iter();
    let names = names.map(|i| cut(&format!("[image: {}]", i.name()), room));
    names.map(|name| name.fg(theme::SECONDARY).into()).collect()
}

/// Loads the images of a message, whose lines in the conversation these are, if they are near.
fn place_images(
    app: &App,
    entry: &Entry<'_>,
    lines: &Range<usize>,
    room: usize,
    visible: &Range<usize>,
) {
    let Body::Message(index) = entry.body else {
        return;
    };
    let message = &app.talk().messages[index];
    if message.images.is_empty() || question_text(app, index, room).is_some() {
        return;
    }
    // They are the last lines of the text.
    let mut end = lines.end - entry.below() - usize::from(message.is_unfinished);
    for image in message.images.iter().rev() {
        let start = end - preview::height(app, image, room);
        preview::place(app, image, room, &(start..end), visible);
        end = start;
    }
}

/// How many lines [`said`] returns, without building those of the images. All messages need this
/// for each drawing.
fn said_height(app: &App, message: &ChatMessage, room: usize) -> usize {
    let images = message.images.iter();
    let images: usize = images.map(|image| preview::height(app, image, room)).sum();
    match message.text.is_empty() && images > 0 {
        true => images,
        false => app.markdown.format(&message.text, room).len() + images,
    }
}

/// The text of a message with the lines of its images below.
fn said(app: &App, text: &str, images: Vec<Line<'static>>, room: usize) -> Text<'static> {
    let formatted = app.markdown.format(text, room);
    if images.is_empty() {
        return Text::Shared(formatted);
    }
    let mut lines = match text.is_empty() {
        true => Vec::new(),
        false => formatted.to_vec(),
    };
    lines.extend(images);
    Text::Own(lines)
}

/// Where a bubble is, and how it looks.
struct Bubble {
    left: usize,
    width: usize,
    color: Color,
    background: Color,
}

impl Bubble {
    /// A bubble is only as wide as its text.
    fn new(speaker: Speaker, text: &[Line<'_>], width: usize) -> Self {
        let text = text.iter().map(Line::width).max().unwrap_or(0);
        let bubble = (text + FRAME).min(widest(width));
        let (_, color, background) = look(speaker);
        let left = match speaker {
            Speaker::User => (MARGIN + width).saturating_sub(bubble),
            _ => MARGIN,
        };
        Self {
            left,
            width: bubble,
            color,
            background,
        }
    }

    fn line(&self, text: &Line<'static>) -> Line<'static> {
        let background = Style::new().bg(self.background);
        let mut spans = vec![
            decoration(" ".repeat(self.left)),
            decoration(Span::styled("\u{258e}", background.fg(self.color))),
            decoration(Span::styled(" ", background)),
        ];
        // Something in the text can have a background of its own, such as a button.
        // The band of a section title fills the row.
        let row = background.patch(text.style);
        let text_spans = text.spans.iter().cloned();
        spans.extend(text_spans.map(|mut span| {
            span.style = row.patch(span.style);
            span
        }));
        let free = self.width.saturating_sub(2 + text.width());
        spans.push(decoration(Span::styled(" ".repeat(free), row)));
        spans.into()
    }

    /// The lower half of the last row is free, which separates it from the next bubble.
    fn edge(&self) -> Line<'static> {
        let edge = "\u{2580}".repeat(self.width).fg(self.background);
        Line::from(vec![decoration(" ".repeat(self.left)), decoration(edge)])
    }
}

/// The name and the colors of a speaker.
pub(super) fn look(speaker: Speaker) -> (&'static str, Color, Color) {
    match speaker {
        Speaker::User => (texts::conversation::YOU, theme::USER, theme::USER_MESSAGE),
        Speaker::Planner => (
            texts::conversation::PLANNER,
            theme::PLANNER,
            theme::PLANNER_MESSAGE,
        ),
        Speaker::Mcp => (
            texts::conversation::CONNECTED_AGENT,
            theme::AGENT,
            theme::AGENT_MESSAGE,
        ),
        Speaker::Architect => (
            texts::conversation::ARCHITECT,
            theme::ARCHITECT,
            theme::ARCHITECT_MESSAGE,
        ),
        Speaker::Event => ("", theme::QUIET, theme::SECTION),
    }
}

/// Puts something that is not copied at the right edge.
fn at_right(spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let used: usize = spans.iter().map(Span::width).sum();
    let mut line = vec![decoration(
        " ".repeat((MARGIN + width).saturating_sub(used)),
    )];
    line.extend(spans.into_iter().map(decoration));
    line.into()
}

fn day_line(app: &App, at: i64, width: usize) -> Line<'static> {
    let name = day_name(zoned(app, at).date(), zoned(app, (app.clock)()).date());
    let name = cut(&name, width.saturating_sub(2));
    let free = width.saturating_sub(Span::raw(&name).width() + 2);
    let rule = |length: usize| decoration("\u{2500}".repeat(length).fg(theme::LINE));
    Line::from(vec![
        left_out(),
        decoration(" ".repeat(MARGIN)),
        rule(free / 2),
        decoration(format!(" {name} ").fg(theme::SECONDARY)),
        rule(free - free / 2),
    ])
}

/// Says which connected agent answered a question or wrote in an idea, or that the architect
/// answered, if one did.
fn title_of_agent(message: &ChatMessage) -> Option<String> {
    if let Some(who) = who::connected_first(message.adviser().as_ref()) {
        return Some(match message.revision {
            Some(revision) => format!("{who}, on draft revision {revision}"),
            None => who,
        });
    }
    let is_answer =
        matches!(message.speaker, Speaker::Mcp | Speaker::Architect) && message.closes.is_some();
    let who = || who::answered(message.settled_by.as_ref());
    is_answer.then(|| who().unwrap_or("Answered by a connected agent".into()))
}

/// The title of a question of the user.
const TO_ARCHITECT: &str = texts::conversation::TO_ARCHITECT;

fn name_line(app: &App, entry: &Entry<'_>, width: usize) -> Line<'static> {
    let (name, color, _) = look(entry.speaker);
    let mut name = name.to_owned();
    if entry.speaker == Speaker::Planner && app.ideas.is_open() {
        name = texts::conversation::AGENT_OF_IDEA.into();
    }
    if let Body::Message(index) = entry.body {
        let message = &app.talk().messages[index];
        if message.for_architect && message.speaker == Speaker::User {
            name = TO_ARCHITECT.into();
        } else if message.for_architect {
            name += " asks the architect";
        } else if let Some(text) = title_of_agent(message) {
            name = text;
        }
    } else if let Body::Sent(sent) = entry.body
        && sent.is_for_architect()
    {
        name = TO_ARCHITECT.into();
    }
    let time = format!("  {}", time(app, entry.at));
    let name = cut(&name, width.saturating_sub(time.len()));
    let spans = vec![name.fg(color).bold(), time.fg(theme::QUIET)];
    let mut line = match entry.speaker {
        Speaker::User => at_right(spans, width),
        _ => {
            let spans = spans.into_iter().map(decoration);
            let margin = decoration(" ".repeat(MARGIN));
            std::iter::once(margin).chain(spans).collect()
        }
    };
    line.spans.push(left_out());
    line
}

/// What is below a bubble: how far a message of the user has come, or only its edge.
fn foot_lines(app: &App, entry: &Entry<'_>, bubble: &Bubble, width: usize) -> Vec<Line<'static>> {
    let state = match entry.body {
        Body::Sent(Sent {
            problem: Some(problem),
            ..
        }) => {
            let text = cut(&format!("\u{2717} Not sent: {problem}"), width);
            return vec![
                at_right(vec![text.fg(theme::FAILED)], width),
                at_right(write_again(), width),
            ];
        }
        Body::Sent(_) => "\u{25cb} Sending",
        Body::Message(index) if shows_state(app, index) => {
            match app.talk().messages[index].id <= app.talk().read {
                true => "\u{2713}\u{2713} Read",
                false => "\u{2713} Sent",
            }
        }
        _ => return vec![bubble.edge()],
    };
    vec![at_right(vec![state.fg(theme::QUIET)], width)]
}

fn write_again() -> Vec<Span<'static>> {
    style::action("m", texts::conversation::WRITE_AGAIN_BUTTON)
}

/// Whether the message says how far it has come. For the older ones it is clear.
fn shows_state(app: &App, index: usize) -> bool {
    let is_user = |message: &ChatMessage| message.speaker == Speaker::User;
    let message = &app.talk().messages[index];
    let later = &app.talk().messages[index + 1..];
    if message.for_architect {
        // The state is that of the agent, which gets it later. The line below says what happens.
        return false;
    }
    if app.ideas.is_open() {
        // Only the planner says what it has read. An answer says it as well.
        return is_user(message) && later.is_empty();
    }
    is_user(message)
        && (message.id > app.talk().read
            || app.talk().sent.is_empty() && !later.iter().any(is_user))
}

/// Builds only the visible lines of an entry.
fn entry_lines(
    app: &App,
    entry: &Entry<'_>,
    width: usize,
    visible: Range<usize>,
) -> Vec<Line<'static>> {
    let mut head = Vec::new();
    if entry.starts_day {
        head.push(day_line(app, entry.at, width));
    }
    if entry.starts_group {
        head.push(name_line(app, entry, width));
    }
    let place = place(app).filter(|place| place.id == entry.id && place.is_marked((app.clock)()));
    let is_marked = place.is_some();
    let text = text_of(app, entry, width);
    let bubble = entry.is_bubble().then(|| {
        let mut bubble = Bubble::new(entry.speaker, &text, width);
        if is_marked {
            bubble.background = theme::SELECTED;
        }
        bubble
    });
    let mut foot = bubble
        .as_ref()
        .map_or(Vec::new(), |bubble| foot_lines(app, entry, bubble, width));
    foot.extend(entry.seen.iter().flat_map(|seen| seen.lines(app)));
    // Only these lines of the text are visible.
    let line = |line: usize| line.saturating_sub(head.len()).min(text.len());
    let shown = &text[line(visible.start)..line(visible.end)];
    let shown = shown.iter().map(|line| match &bubble {
        Some(bubble) => bubble.line(line),
        None => {
            let mut line = line.clone();
            if is_marked {
                mark(&mut line);
            }
            line
        }
    });
    let end = head.len() + text.len();
    let is_visible = |index: usize| visible.contains(&index);
    let mut lines = Vec::new();
    let count = head.len();
    let top = head.into_iter().take(visible.end.min(count));
    lines.extend(top.skip(visible.start.min(count)));
    lines.extend(shown);
    let foot = foot.into_iter().enumerate();
    lines.extend(foot.filter_map(|(index, line)| is_visible(end + index).then_some(line)));
    lines
}

/// Makes what can be clicked in an entry a button: a question that waits, a message that was not
/// sent, or what stops the architect. `lines` are its lines in the conversation.
fn add_target(
    app: &App,
    entry: &Entry<'_>,
    lines: Range<usize>,
    width: usize,
    area: Rect,
    visible: &Range<usize>,
) {
    let (lines, left, columns, target) = match entry.body {
        Body::Message(index) if is_open(app, &app.talk().messages[index]) => {
            let bubble = Bubble::new(entry.speaker, &text_of(app, entry, width), width);
            let lines = lines.start + entry.head()..lines.end - entry.below();
            let question = QuestionId(entry.id);
            let idea = app.ideas.chosen_id().filter(|_| app.ideas.is_open());
            let target = idea.map_or(Target::Question(question), |idea| {
                Target::IdeaQuestion(idea, Some(question))
            });
            (lines, bubble.left, bubble.width, target)
        }
        Body::Sent(Sent {
            problem: Some(_), ..
        }) => {
            let columns = usize::from(style::width(&write_again()));
            let left = (MARGIN + width).saturating_sub(columns);
            let target = Target::Key(KeyCode::Char('m').into());
            (lines.end - 1..lines.end, left, columns, target)
        }
        Body::Status(Status {
            stop: Some((line, columns)),
            ..
        }) => {
            let line = lines.start + entry.head() + line;
            let target = Target::Key(architect::STOP.into());
            (line..line + 1, columns.start, columns.len(), target)
        }
        _ => return,
    };
    let shown = lines.start.max(visible.start)..lines.end.min(visible.end);
    if shown.is_empty() {
        return;
    }
    let place = Rect::new(
        area.x + left as u16,
        area.y + (shown.start - visible.start) as u16,
        columns as u16,
        shown.len() as u16,
    );
    let mut hits = app.hits.borrow_mut();
    hits.add(place.intersection(area), target);
}

/// Leads to what the user has not seen, below the text.
fn draw_newest_button(frame: &mut Frame<'_>, app: &App, area: Rect) {
    if area.is_empty() {
        return;
    }
    let count = app.talk().new_messages().count();
    let text = match count {
        0 => format!("\u{2193} {}", texts::conversation::TO_END_BUTTON),
        1 => "\u{2193} 1 new message".into(),
        _ => format!("\u{2193} {count} new messages"),
    };
    let mut button = style::action("G", &text);
    if count > 0 {
        button[1].style = style::title(theme::ACCENT);
    }
    if app.form.is_some() {
        // The text box gets the keys.
        button[0].content = " ".into();
        button[0].style = button[1].style;
    }
    let width = style::width(&button).min(area.width);
    let left = area.x + (area.width - width) / 2;
    let place = Rect::new(left, area.y, width, 1);
    app.hits.borrow_mut().add(place, Target::Newest);
    frame.render_widget(Line::from(button), place);
}

/// What the user has opened from the search in the conversation with the planner. The messages of an
/// idea can have the same numbers.
fn place(app: &App) -> Option<&Place> {
    let place = app.place.as_ref().filter(|_| !app.ideas.is_open());
    place.filter(|place| place.kind == search::Kind::Conversation)
}

/// What the agent does while it writes nothing, what the architect does, and what the agent will do
/// after its turn.
fn agent_status(app: &App, width: usize, writes: bool) -> Status {
    let mut lines = match writes {
        true => Vec::new(),
        false => doing_now(app, width),
    };
    let stop = add_architect(app, width, &mut lines);
    if let Some(limit) = app.limit_of_talk() {
        let text = format!("{}\u{25cb} {limit}", " ".repeat(MARGIN));
        lines.push(decoration(cut(&text, width).fg(theme::WAITING)).into());
    }
    if app.fresh_start_waits() && !app.ideas.is_open() {
        let text = format!("{}\u{25cb} {WAITS}", " ".repeat(MARGIN));
        lines.push(decoration(cut(&text, width).fg(theme::SECONDARY)).into());
    }
    Status { lines, stop }
}

/// Says that the architect is asked, and since when, with the button to stop it. Returns the line of
/// the button and its columns.
fn add_architect(
    app: &App,
    width: usize,
    lines: &mut Vec<Line<'static>>,
) -> Option<(usize, Range<usize>)> {
    /// The button stays where it is until the time is longer than this.
    const LONGEST_TIME: &str = ", 59m 59s";
    let since = app.architect_asked()?;
    let thinks = app.architect_thinks();
    let text = match thinks {
        true => texts::architect::THINKING,
        false => texts::architect::WAITING,
    };
    let mut line = status_line(app, text, Some(since), theme::ARCHITECT, width);
    if !thinks {
        line.spans[0].content = "\u{25cb}".into();
    }
    line.spans.insert(0, " ".repeat(MARGIN).into());
    let mut button = style::action("K", texts::conversation::STOP_BUTTON);
    if app.form.is_some() {
        // The text box gets the keys.
        button[0].content = " ".into();
    }
    let columns = usize::from(style::width(&button));
    let usual = MARGIN + 2 + text.len() + LONGEST_TIME.len() + 1;
    let beside = usual.max(line.width() + 1);
    let left = if beside + columns <= MARGIN + width {
        line.spans.push(" ".repeat(beside - line.width()).into());
        beside
    } else {
        lines.push(std::mem::take(&mut line));
        line.spans.push(" ".repeat(MARGIN + 2).into());
        MARGIN + 2
    };
    line.spans.extend(button);
    line.spans = line.spans.into_iter().map(decoration).collect();
    lines.push(line);
    Some((lines.len() - 1, left..left + columns))
}

/// What the agent does, and for how long, or why it has failed.
fn doing_now(app: &App, width: usize) -> Vec<Line<'static>> {
    let is_working = match app.ideas.is_open() {
        true => {
            let idea = app.ideas.chosen().filter(|idea| idea.is_open());
            let summary = idea.map(|idea| &idea.summary);
            if let Some(problem) = summary.and_then(|summary| summary.problem.as_ref()) {
                return problem_lines(problem, width);
            }
            summary.is_some_and(|summary| summary.is_working)
        }
        false => app.project.as_ref().is_some_and(|project| project.planning),
    };
    let (Some(project), Some(now), true) = (&app.project, &app.talk().now, is_working) else {
        return Vec::new();
    };
    let text = match &now.running {
        Some(line) => doing(line, &project.path),
        None => texts::conversation::THINKING.into(),
    };
    let color = theme::PLANNER;
    let mut line = status_line(app, &text, Some(now.since), color, width);
    line.spans.insert(0, decoration(" ".repeat(MARGIN)));
    vec![line]
}

fn problem_lines(problem: &str, width: usize) -> Vec<Line<'static>> {
    let problem = problem.trim().trim_end_matches('.');
    let room = width.saturating_sub(MARGIN + 2).max(1);
    let failed = wrap(&format!("The agent failed: {problem}."), room);
    let again = wrap(texts::conversation::AFTER_FAILURE, room);
    let failed = failed.into_iter().map(|line| line.fg(theme::FAILED).bold());
    let again = again.into_iter().map(|line| line.fg(theme::TEXT));
    let lines = failed.chain(again).enumerate().map(|(index, text)| {
        let start = if index == 0 { "\u{2717} " } else { "  " };
        let start = format!("{}{start}", " ".repeat(MARGIN));
        Line::from(vec![decoration(start.fg(theme::FAILED)), text])
    });
    lines.collect()
}

/// Whether the message asks something that still waits for the user.
fn is_open(app: &App, message: &ChatMessage) -> bool {
    let mut open = app.talk().questions.iter();
    !message.asks.is_empty() && open.any(|question| question.id.0 == message.id)
}

/// The text of a message that has to do with a question of the agent: the question with the
/// titles of its options, or an answer that does not follow its question directly.
fn question_text(app: &App, index: usize, width: usize) -> Option<Vec<Line<'static>>> {
    let message = &app.talk().messages[index];
    let mut lines = Vec::new();
    if let Some(question) = message.closes {
        let mut before = app.talk().messages[..index].iter().rev();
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
            lines.push(style::section(text));
        }
        lines.extend(app.markdown.format(&part.question, width).iter().cloned());
        for (number, option) in (1..).zip(&part.options) {
            let star = option.recommendation.as_ref().map_or("", |_| " \u{2605}");
            let short = topic::Item {
                title: format!("{}{star}", option.title),
                ..topic::Item::default()
            };
            let lead = vec![style::key(&number.to_string())];
            lines.extend(option_lines(&app.markdown, lead, &short, width));
        }
    }
    if is_open(app, message) {
        let button = style::decision(texts::conversation::ANSWER_BUTTON, theme::NEEDS_YOU, false);
        lines.push(decoration(button).into());
    }
    Some(lines)
}

/// The color of what a report says about a task.
fn outcome_color(outcome: &Outcome) -> Color {
    match outcome.symbol {
        "\u{2713}" => theme::DONE,
        "\u{2717}" => theme::FAILED,
        "?" => theme::NEEDS_YOU,
        _ => theme::SECONDARY,
    }
}

/// What is shown of an event. The work itself shows the whole report, unless the user looks for
/// something in this one. What the architect decided, and why, is nowhere else.
fn shown_event(app: &App, message: &ChatMessage) -> String {
    let is_sought = place(app).is_some_and(|place| place.id == message.id);
    if is_sought || message.text.starts_with("The architect ") {
        let text = message.text.replace("\r\n", "\n").replace('\t', "    ");
        return text.replace(|c| c != '\n' && is_unsafe(c), "");
    }
    report::short(&message.text, |text, width| {
        cut(&text.replace(is_unsafe, " "), width)
    })
}

/// The lines of an event without what is around them. The symbol and a space are before them.
fn event_text(app: &App, message: &ChatMessage, width: usize) -> Rc<[Line<'static>]> {
    let text = shown_event(app, message);
    let room = width.saturating_sub(INDENT).max(1);
    app.markdown.format_plain(&text, room, || {
        let plain = Style::new().fg(theme::QUIET);
        match outcome(&text) {
            Some(outcome) => {
                let color = outcome_color(&outcome);
                let words = outcome.words;
                vec![
                    (0..words.start, plain),
                    (words.clone(), Style::new().fg(color)),
                    (words.end..text.len(), plain),
                ]
            }
            None => vec![(0..text.len(), plain)],
        }
    })
}

fn event_lines(app: &App, message: &ChatMessage, width: usize) -> Vec<Line<'static>> {
    let (symbol, color) = match outcome(message.text.lines().next().unwrap_or_default()) {
        Some(outcome) => (outcome.symbol, outcome_color(&outcome)),
        None => ("\u{b7}", theme::QUIET),
    };
    let mut lines = event_text(app, message, width).to_vec();
    for (index, line) in lines.iter_mut().enumerate() {
        let start = match index {
            0 => symbol.fg(color).bold(),
            _ => " ".into(),
        };
        let start = [" ".repeat(MARGIN).into(), start, " ".into()];
        line.spans.splice(0..0, start.map(decoration));
    }
    // What stands for messages that are left out has no time.
    if let Some(last) = lines
        .last_mut()
        .filter(|_| app.talk().gap != Some(message.id))
    {
        let time = format!("  {}", time(app, message.at));
        if last.width() + time.len() <= MARGIN + width {
            last.spans.push(decoration(time.fg(theme::QUIET)));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
