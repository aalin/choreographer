//! Draws a list of [`crate::choice`]: the question, its options and the buttons. It knows nothing
//! about who asks.

use super::style::{self, CURRENT, Look};
use super::{UNSENT, cut, draw_rows, draw_scrollbar, wrap};
use crate::app::scrollbars::Scrolled;
use crate::choice::{Choice, Item, Spot, Topic, Writing};
use crate::markdown::Markdown;
use crate::mouse::{Area, Hits, Target};
use crate::selection::{Region, Selecting, decoration};
use crate::theme;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::cell::RefCell;

/// Marks what somebody recommends.
const RECOMMENDED: &str = "\u{2605}";
const CHOSEN: &str = "\u{2713}";
/// The bar on the left, and a free column on both sides of the text.
const EDGES: u16 = 3;
/// The question gets at least this share of a place that is too low for everything.
const SHARE: usize = 3;
/// With this many lines, a line divides the question from the options if both cannot be complete.
const LINE: usize = 6;

/// What the list needs to know about its surroundings.
pub struct Setting<'a> {
    pub markdown: &'a Markdown,
    pub hits: &'a RefCell<Hits>,
    /// The mouse can select the question. The options are buttons.
    pub selecting: &'a RefCell<Selecting>,
    pub title: String,
    /// Why nothing can be sent any more.
    pub over: Option<&'a str>,
    /// Texts that were left without finishing them.
    pub unfinished: Vec<(usize, Writing)>,
    /// The user writes in a box, which gets the keys.
    pub is_writing: bool,
    /// The answers approve something with them.
    pub approves: bool,
}

/// All lines of the list at a width, before anything is left out.
pub struct Arranged {
    title: Vec<String>,
    question: Vec<Line<'static>>,
    rows: Vec<(Spot, Vec<Line<'static>>)>,
    /// The comment, and what is wrong.
    notes: Vec<Line<'static>>,
    buttons: Vec<Vec<(KeyCode, Vec<Span<'static>>)>>,
}

impl Arranged {
    fn fixed(&self) -> usize {
        self.title.len() + self.notes.len() + self.buttons.len()
    }

    fn options(&self) -> usize {
        self.rows.iter().map(|(_, lines)| lines.len()).sum()
    }

    /// The lines that it takes with free lines between its parts.
    pub fn height(&self) -> usize {
        self.fixed() + self.question.len() + self.options() + self.gaps()
    }

    fn gaps(&self) -> usize {
        2 + usize::from(!self.buttons.is_empty())
    }
}

pub fn arrange(setting: &Setting<'_>, choice: &Choice, width: u16) -> Arranged {
    let width = usize::from(width.saturating_sub(EDGES));
    let mut title = wrap(&setting.title, width);
    super::decision::shorten(&mut title, 2, width);
    let (question, rows) = match choice.topic() {
        Some(topic) => (
            question(setting, choice, topic, width),
            rows(setting, choice, topic, width),
        ),
        None => (
            vec![
                Line::from("Your answers".fg(theme::HEADING).bold()),
                Line::from(
                    match setting.approves {
                        true => "Check them, then approve with them.",
                        false => "Check them, then send them together.",
                    }
                    .fg(theme::SECONDARY),
                ),
            ],
            overview(setting, choice, width),
        ),
    };
    let mut notes = Vec::new();
    if let Some(position) = choice.position() {
        let comment = choice.text(position, Writing::Comment);
        if setting.unfinished.contains(&(position, Writing::Comment)) {
            let text = format!("{UNSENT} You have not finished your comment.");
            notes.push(cut(&text, width).fg(theme::NEEDS_YOU).into());
        } else if !comment.is_empty() {
            notes.push(cut(&format!("Your comment: {comment}"), width).into());
        }
    }
    if let Some(over) = setting.over {
        let lines = wrap(over, width).into_iter();
        notes.extend(lines.map(|line| Line::from(line.fg(theme::FAILED).bold())));
    }
    Arranged {
        title,
        question,
        rows,
        notes,
        buttons: match setting.is_writing {
            true => Vec::new(),
            false => buttons(setting, choice, width),
        },
    }
}

fn question(
    setting: &Setting<'_>,
    choice: &Choice,
    topic: &Topic,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(position) = choice.position().filter(|_| choice.topics().len() > 1) {
        let text = format!("Question {} of {}", position + 1, choice.topics().len());
        lines.push(Line::from(cut(&text, width).fg(theme::HEADING).bold()));
    }
    lines.extend(setting.markdown.format(&topic.question, width).to_vec());
    if topic.multiple {
        lines.extend(
            wrap("You can choose several.", width)
                .into_iter()
                .map(|line| Line::from(line.fg(theme::SECONDARY))),
        );
    }
    if let Some(note) = &topic.note {
        lines.extend(setting.markdown.format(note, width).to_vec());
    }
    lines
}

fn rows(
    setting: &Setting<'_>,
    choice: &Choice,
    topic: &Topic,
    width: usize,
) -> Vec<(Spot, Vec<Line<'static>>)> {
    let lead = |row: usize| {
        let marker = if row == choice.cursor() { CURRENT } else { " " };
        let check = match (topic.multiple, choice.is_chosen(row)) {
            (true, true) => "[x] ",
            (true, false) => "[ ] ",
            (false, true) => "\u{2713} ",
            (false, false) => "  ",
        };
        let number = match row {
            0..9 => (row + 1).to_string(),
            _ => " ".into(),
        };
        vec![
            marker.fg(theme::NEEDS_YOU).bold(),
            style::key(&number),
            check.fg(theme::DONE).bold(),
        ]
    };
    let options = topic.options.iter().enumerate();
    let mut rows: Vec<_> = options
        .map(|(row, option)| {
            let lines = option_lines(setting.markdown, lead(row), option, width);
            (Spot::Row(row), lines)
        })
        .collect();
    let row = topic.options.len();
    let position = choice.position().unwrap_or_default();
    let own = choice.text(position, Writing::Own);
    let mut text = match (own.is_empty(), row) {
        (false, _) => format!("My own answer: {own}"),
        (true, 0) => "Write my answer".into(),
        (true, _) => "Write my own answer".into(),
    };
    if setting.unfinished.contains(&(position, Writing::Own)) {
        text += &format!(" {UNSENT} not finished");
    }
    let mut lead = lead(row);
    let indent = usize::from(style::width(&lead));
    let room = width.saturating_sub(indent).max(1);
    let mut lines = wrap(&text, room);
    super::decision::shorten(&mut lines, 3, room);
    let lines = lines.into_iter().map(|line| {
        let mut spans = std::mem::replace(&mut lead, vec![" ".repeat(indent).into()]);
        spans.push(line.into());
        Line::from(spans)
    });
    rows.push((Spot::Row(row), lines.collect()));
    rows
}

/// An option with who recommends it and what follows from it. `lead` comes before its title.
pub fn option_lines(
    markdown: &Markdown,
    mut lead: Vec<Span<'static>>,
    option: &Item,
    width: usize,
) -> Vec<Line<'static>> {
    let indent = usize::from(style::width(&lead));
    let room = width.saturating_sub(indent).max(1);
    let mut lines = markdown.format(&option.title, room).to_vec();
    if lines.is_empty() {
        // An empty option still has its number.
        lines.push(Line::default());
    }
    for line in &mut lines {
        for span in &mut line.spans {
            span.style = span.style.bold();
            if span.style.fg.is_none() && !option.marks.is_empty() {
                span.style = span.style.fg(theme::DONE);
            }
        }
    }
    for mark in &option.marks {
        let mut star = Some(format!("{RECOMMENDED} "));
        let text = markdown.format(&mark.text, room.saturating_sub(2).max(1));
        for mut line in text.iter().cloned() {
            let star = star.take().unwrap_or_else(|| "  ".into());
            line.spans
                .insert(0, decoration(star.fg(theme::DONE).bold()));
            lines.push(line);
        }
    }
    if let Some(explanation) = &option.explanation {
        lines.extend(markdown.format(explanation, room).iter().cloned());
    }
    for line in &mut lines {
        let before = std::mem::replace(&mut lead, vec![" ".repeat(indent).into()]);
        line.spans.splice(0..0, before.into_iter().map(decoration));
    }
    lines
}

/// Every question with its answer.
fn overview(
    setting: &Setting<'_>,
    choice: &Choice,
    width: usize,
) -> Vec<(Spot, Vec<Line<'static>>)> {
    const INDENT: usize = 3;
    let room = width.saturating_sub(INDENT).max(1);
    let topics = choice.topics().iter().enumerate();
    let rows = topics.map(|(index, topic)| {
        let mut asked = topic.question.lines().map(str::trim);
        let asked = asked.find(|line| !line.is_empty()).unwrap_or_default();
        let mut texts = setting.markdown.format(asked, room).to_vec();
        let mut add = |mark: &str, text: &str, color| {
            let mut mark = Some(format!("{mark} "));
            let formatted = setting.markdown.format(text, room.saturating_sub(2).max(1));
            for mut line in formatted.iter().cloned() {
                let mark = mark.take().unwrap_or_else(|| "  ".into());
                line.spans.insert(0, mark.fg(color).bold());
                texts.push(line);
            }
        };
        match choice.chosen(index) {
            None => add("!", "Not answered yet", theme::WARNING),
            Some(chosen) => {
                let options = chosen.options.iter();
                let options = options.filter_map(|option| topic.options.get(*option));
                for option in options {
                    add(CHOSEN, &option.title, theme::DONE);
                }
                if let Some(own) = &chosen.own {
                    add(CHOSEN, own, theme::DONE);
                }
                if !chosen.comment.is_empty() {
                    let comment = format!("Your comment: {}", chosen.comment);
                    add(" ", &comment, theme::SECONDARY);
                }
            }
        }
        let mut number = style::key(&(index + 1).to_string());
        for line in &mut texts {
            let empty = Span::raw(" ".repeat(INDENT));
            line.spans.insert(0, std::mem::replace(&mut number, empty));
        }
        (Spot::Topic(index), texts)
    });
    rows.collect()
}

/// The keys as buttons, in as many rows as they need.
fn buttons(
    setting: &Setting<'_>,
    choice: &Choice,
    width: usize,
) -> Vec<Vec<(KeyCode, Vec<Span<'static>>)>> {
    let mut all = Vec::new();
    let mut add = |key: KeyCode, name: &str, text: &str, look| {
        all.push((key, style::answer(name, text, look, 0)));
    };
    if setting.over.is_some() {
        add(KeyCode::Esc, "esc", "Close", Look::Likely);
    } else {
        let is_own = choice
            .topic()
            .is_some_and(|topic| choice.cursor() == topic.options.len());
        let is_multiple = choice.topic().is_some_and(|topic| topic.multiple);
        let is_chosen = choice
            .position()
            .is_some_and(|p| choice.chosen(p).is_some());
        let enter = match choice.position() {
            None if choice.sends() && setting.approves => "Approve with these answers",
            None if choice.sends() => "Send all answers",
            None => "Go to what is missing",
            Some(_) if is_own && !(is_multiple && is_chosen) => "Write",
            Some(_) if choice.sends() && setting.approves => "Approve with this answer",
            Some(_) if choice.sends() => "Send",
            Some(_) => "Next",
        };
        add(KeyCode::Enter, "enter", enter, Look::Likely);
        if is_multiple {
            add(KeyCode::Char(' '), "space", "On or off", Look::Plain);
        }
        if let Some(position) = choice.position() {
            let text = match choice.text(position, Writing::Comment) {
                "" => "Comment",
                _ => "Edit comment",
            };
            add(KeyCode::Char('c'), "c", text, Look::Plain);
        }
        if choice.position() != Some(0) {
            add(KeyCode::Left, "\u{2190}", "Back", Look::Plain);
        }
        add(KeyCode::Esc, "esc", "Leave", Look::Plain);
    }
    let mut rows: Vec<Vec<_>> = Vec::new();
    let mut used = 0;
    for button in all {
        let size = usize::from(style::width(&button.1));
        match rows.last_mut() {
            Some(row) if used + 1 + size <= width => {
                used += 1 + size;
                row.push(button);
            }
            _ => {
                used = size;
                rows.push(vec![button]);
            }
        }
    }
    rows
}

/// Draws the list into all of `area`, which goes from the edge of the pane to its other edge. If
/// the area is too low, the question and the options scroll on their own.
pub fn draw(
    frame: &mut Frame<'_>,
    setting: &Setting<'_>,
    choice: &Choice,
    mut arranged: Arranged,
    area: Rect,
) {
    let height = usize::from(area.height);
    // The options matter more than anything around them.
    if arranged.fixed() + 4 > height {
        arranged.title.truncate(1);
        arranged.buttons.truncate(1);
        if arranged.fixed() + 3 > height {
            arranged.title.clear();
            let is_needed = setting.over.is_some();
            arranged.notes.truncate(usize::from(is_needed));
        }
    }
    let style = Style::new().bg(theme::RAISED).fg(theme::TEXT);
    frame.buffer_mut().set_style(area, style);
    let mut y = area.y;
    let mut take = |height: usize| {
        let row = Rect::new(area.x, y, area.width, height as u16).intersection(area);
        y = row.bottom().max(y);
        row
    };
    for title in &arranged.title {
        let row = take(1);
        let style = style::title(theme::NEEDS_YOU);
        frame.buffer_mut().set_style(row, style);
        frame.render_widget(Line::styled(format!(" {title}"), style), row);
    }
    let has_gaps = arranged.height() <= height;
    let gap = usize::from(has_gaps);
    let gaps = if has_gaps { arranged.gaps() } else { 0 };
    let mut room = height.saturating_sub(arranged.fixed() + gaps);
    // Without a line, the rest of an option would look like the end of the question.
    let has_line = arranged.question.len() + arranged.options() > room && room >= LINE;
    room -= usize::from(has_line);
    let (question, options) = share(arranged.question.len(), arranged.options(), room);
    let start = area.y + arranged.title.len() as u16;

    let place = inside(take(question));
    let hidden = arranged.question.len() - question;
    let first = choice.question_scroll.get().min(hidden);
    choice.question_scroll.set(first);
    choice.question_hidden.set(hidden);
    choice.question_room.set(question);
    let count = arranged.question.len();
    let entry = choice.position().unwrap_or(choice.topics().len()) as i64;
    let lines = std::mem::take(&mut arranged.question).into_iter();
    let lines: Vec<_> = (0..).map(|line| (entry, line)).zip(lines).collect();
    let visible = lines.iter().skip(first).take(question);
    draw_rows(
        frame,
        visible.map(|(_, line)| line.clone()).collect(),
        place,
    );
    let mut selecting = setting.selecting.borrow_mut();
    selecting.record(frame.buffer_mut(), Region::Question, place, &lines, first);
    drop(selecting);
    let lines = [first, question, count];
    draw_scrollbar(frame, setting.hits, Scrolled::Question, place, lines);
    setting.hits.borrow_mut().add_area(place, Area::Question);

    take(gap);
    if has_line {
        let row = inside(take(1));
        let line = "\u{2500}".repeat(usize::from(row.width));
        frame.render_widget(line.fg(theme::LINE), row);
    }
    let place = take(options);
    draw_options(frame, setting, choice, &arranged, place);
    take(gap);
    for note in &arranged.notes {
        frame.render_widget(note.clone(), inside(take(1)));
    }
    if gaps == 3 {
        take(1);
    }
    for buttons in &arranged.buttons {
        let row = inside(take(1));
        let mut x = row.x;
        for (key, button) in buttons {
            let width = style::width(button);
            let place = Rect::new(x, row.y, width, 1).intersection(row);
            x += width + 1;
            if place.is_empty() {
                continue;
            }
            frame.render_widget(Line::from(button.clone()), place);
            let target = Target::Key((*key).into());
            let mut hits = setting.hits.borrow_mut();
            hits.add_decision(place, target, &about(choice));
        }
    }
    for y in start..area.bottom() {
        let bar = Rect::new(area.x, y, 1, 1);
        frame.render_widget("\u{258c}".fg(theme::NEEDS_YOU), bar);
    }
}

/// Which list this is, so that no click for something else hits it.
fn about(choice: &Choice) -> String {
    let question = choice.topic().map_or("", |topic| &topic.question);
    format!("{:?} {question}", choice.position())
}

fn inside(row: Rect) -> Rect {
    Rect::new(
        row.x + 1.min(row.width),
        row.y,
        row.width.saturating_sub(EDGES),
        row.height,
    )
}

/// Divides the lines between the question and the options if there is not enough room.
fn share(question: usize, options: usize, room: usize) -> (usize, usize) {
    if question + options <= room {
        return (question, options);
    }
    let least = question
        .min(room.div_ceil(SHARE))
        .min(room.saturating_sub(1));
    let question = question.min(room.saturating_sub(options).max(least));
    (question, options.min(room - question))
}

/// Draws the options so that the current one is visible.
fn draw_options(
    frame: &mut Frame<'_>,
    setting: &Setting<'_>,
    choice: &Choice,
    arranged: &Arranged,
    area: Rect,
) {
    let height = usize::from(area.height);
    let current = choice.position().map(|_| Spot::Row(choice.cursor()));
    let mut start = 0;
    let (mut from, mut size) = (0, arranged.options());
    let mut option_lines = Vec::with_capacity(arranged.rows.len());
    for (spot, lines) in &arranged.rows {
        if Some(*spot) == current {
            (from, size) = (start, lines.len());
        }
        option_lines.push(start..start + lines.len());
        start += lines.len();
    }
    choice.option_lines.replace(option_lines);
    let hidden = size.saturating_sub(height);
    choice.option_hidden.set(hidden);
    choice.option_room.set(height);
    let scroll = choice.option_scroll.get().min(hidden);
    choice.option_scroll.set(scroll);
    let first = if hidden > 0 {
        from + scroll
    } else {
        let end = (from + size).saturating_sub(height);
        let last = arranged.options().saturating_sub(height);
        let top = if current.is_some() {
            choice.top.get()
        } else {
            0
        };
        top.clamp(end, from).min(last)
    };
    choice.top.set(first);

    let inner = inside(area);
    setting.hits.borrow_mut().add_area(area, Area::Options);
    let mut start = 0;
    for (index, (spot, lines)) in arranged.rows.iter().enumerate() {
        let (top, end) = (start.max(first), (start + lines.len()).min(first + height));
        if top < end {
            let y = area.y + (top - first) as u16;
            let place = Rect::new(area.x, y, area.width, (end - top) as u16);
            if Some(*spot) == current {
                let style = Style::new().bg(theme::SELECTED);
                frame.buffer_mut().set_style(place, style);
            }
            let text = Rect::new(inner.x, y, inner.width, place.height);
            draw_rows(frame, lines[top - start..end - start].to_vec(), text);
            if setting.over.is_none() {
                let mut hits = setting.hits.borrow_mut();
                let about = format!("{} {index}", about(choice));
                hits.add_decision(place, Target::Choice(*spot), &about);
            }
        }
        start += lines.len();
    }
    let lines = [first, height, start];
    draw_scrollbar(frame, setting.hits, Scrolled::Options, inner, lines);
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn both_parts_have_room_in_a_low_place() {
        assert_eq!(share(3, 5, 10), (3, 5));
        assert_eq!(share(20, 5, 15), (10, 5));
        assert_eq!(share(20, 20, 15), (5, 10));
        assert_eq!(share(2, 20, 15), (2, 13));
        assert_eq!(share(9, 9, 1), (0, 1));
        assert_eq!(share(9, 9, 0), (0, 0));
    }
}
