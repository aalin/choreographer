//! Draws a list of [`crate::choice`]: the question, its options and the buttons. It knows nothing
//! about who asks.

use super::style::{self, CURRENT, Look};
use super::{UNSENT, advice, cut, draw_rows, draw_scrollbar, handed_over, wrap};
use crate::app::handed_over::KEY;
use crate::app::scrollbars::Scrolled;
use crate::choice::{Choice, Spot, Writing};
use crate::markdown::Markdown;
use crate::mouse::{Area, Hits, Target};
use crate::selection::{Region, Selecting, decoration};
use crate::theme;
use choreographer_core::graph::HandedOverState;
use choreographer_core::topic::{Adviser, Item, Mark, Topic};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use std::cell::RefCell;

/// Marks what somebody recommends.
const RECOMMENDED: &str = "\u{2605}";
const CHOSEN: &str = "\u{2713}";
/// The bar on the left, and a free column on both sides of the text.
const EDGES: u16 = 3;
/// Where the questions begin in the overview, behind their numbers.
const INDENT: usize = 3;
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
    /// The user writes this in a box, which gets the keys.
    pub writing: Option<Writing>,
    /// The answers approve something with them.
    pub approves: bool,
    /// What came of it, if the user left the question to the architect.
    pub handed_over: Option<&'a HandedOverState>,
    /// Says that the architect decides.
    pub status: Option<(String, Style)>,
    /// The text of the button that leaves the question to the architect, or takes it back.
    pub architect: Option<&'static str>,
}

/// A button with its key.
type Button = (KeyCode, Vec<Span<'static>>);

/// All lines of the list at a width, before anything is left out.
pub struct Arranged {
    title: Vec<String>,
    /// All questions and the overview in one row. Empty for a single question.
    places: Vec<(Spot, Vec<Span<'static>>)>,
    question: Vec<Line<'static>>,
    rows: Vec<(Spot, Vec<Line<'static>>)>,
    /// A free line divides the rows if there is room.
    is_apart: bool,
    /// The comment, and what is wrong.
    notes: Vec<Line<'static>>,
    buttons: Vec<Vec<Button>>,
    /// The text box is directly below.
    has_box: bool,
    /// Where the buttons begin: at the text of the options.
    column: usize,
}

impl Arranged {
    fn fixed(&self) -> usize {
        let places = usize::from(!self.places.is_empty());
        self.title.len() + places + self.notes.len() + self.buttons.len()
    }

    fn options(&self) -> usize {
        self.rows.iter().map(|(_, lines)| lines.len()).sum()
    }

    /// The free lines between the rows.
    fn between(&self) -> usize {
        match self.is_apart {
            true => self.rows.len().saturating_sub(1),
            false => 0,
        }
    }

    /// The lines that it takes with free lines between its parts, but not between the rows.
    pub fn close(&self) -> usize {
        self.fixed() + self.question.len() + self.options() + self.gaps()
    }

    /// The lines that it takes in a place of this height. The free lines between the rows are the
    /// first to go.
    pub fn height_in(&self, height: usize) -> usize {
        let all = self.close() + self.between();
        if all <= height {
            all
        } else {
            self.close().min(height)
        }
    }

    /// Moves the buttons to the left if they need fewer rows there.
    fn pack_buttons(&mut self, width: usize) {
        let all: Vec<_> = self.buttons.iter().flatten().cloned().collect();
        let least = divide(all.clone(), width).len();
        let mut columns = (0..=self.column).rev();
        let fits = |column: &usize| divide(all.clone(), width - column).len() == least;
        self.column = columns.find(fits).unwrap_or_default();
        self.buttons = divide(all, width - self.column);
    }

    fn gaps(&self) -> usize {
        // One is always below the question.
        let gaps = [
            !self.places.is_empty(),
            !self.rows.is_empty(),
            self.has_gap_below_notes(),
        ];
        1 + gaps.into_iter().filter(|gap| *gap).count()
    }

    /// Without notes, a single free line is above the buttons.
    fn has_gap_below_notes(&self) -> bool {
        !self.notes.is_empty() && (!self.buttons.is_empty() || self.has_box)
    }
}

pub fn arrange(setting: &Setting<'_>, choice: &Choice, width: u16) -> Arranged {
    let width = usize::from(width.saturating_sub(EDGES));
    let mut title = wrap(&setting.title, width);
    super::decision::shorten(&mut title, 2, width);
    let (question, rows) = match choice.topic() {
        Some(topic) => (
            question(setting, topic, width),
            rows(setting, choice, topic, width),
        ),
        None => (
            vec![
                style::section(texts::answering::CHECK_TITLE),
                Line::from(
                    match setting.approves {
                        true => texts::answering::CHECK_AND_APPROVE,
                        false => texts::answering::CHECK_AND_SEND,
                    }
                    .fg(theme::SECONDARY),
                ),
            ],
            overview(setting, choice, width),
        ),
    };
    let (is_apart, column) = match choice.topic() {
        Some(topic) => {
            let says_more = |option: &Item| {
                let is_recommended = !option.marks.is_empty() || !option.advice.is_empty();
                option.explanation.is_some() || is_recommended
            };
            let column = match topic.options.is_empty() {
                true => 0,
                false => usize::from(style::width(&lead(choice, topic, 0))),
            };
            (topic.options.iter().any(says_more), column)
        }
        None => (true, INDENT),
    };
    let buttons = match setting.writing {
        Some(_) => Vec::new(),
        None => buttons(setting, choice, width),
    };
    // No button may be cut off.
    let widest = buttons.iter().map(|(_, button)| style::width(button));
    let widest = usize::from(widest.max().unwrap_or_default());
    let column = column.min(width.saturating_sub(widest));
    let mut notes = Vec::new();
    if let Some(position) = choice.position() {
        let comment = choice.text(position, Writing::Comment);
        if setting.unfinished.contains(&(position, Writing::Comment)) {
            let text = format!("{UNSENT} {}", texts::answering::UNFINISHED_COMMENT);
            notes.push(cut(&text, width).fg(theme::NEEDS_YOU).into());
        } else if !comment.is_empty() {
            notes.push(cut(&format!("Your comment: {comment}"), width).into());
        }
    }
    if let Some((text, style)) = &setting.status {
        notes.push(Line::styled(cut(text, width), *style));
    }
    if let Some(over) = setting.over {
        let lines = wrap(over, width).into_iter();
        notes.extend(lines.map(|line| Line::from(line.fg(theme::FAILED).bold())));
    }
    Arranged {
        title,
        places: places(choice, width),
        question,
        rows,
        is_apart,
        notes,
        buttons: divide(buttons, width - column),
        has_box: setting.writing.is_some() && has_box_below(choice),
        column,
    }
}

/// Whether the box for a text belongs directly below the question, because nothing can be chosen.
pub fn has_box_below(choice: &Choice) -> bool {
    choice.topic().is_some_and(|topic| topic.options.is_empty())
}

/// All questions as switches: which have an answer, which is the current one, and the overview at
/// the end. Only the current one if there is no room for all.
fn places(choice: &Choice, width: usize) -> Vec<(Spot, Vec<Span<'static>>)> {
    let count = choice.topics().len();
    if count == 1 {
        return Vec::new();
    }
    let current = choice.position().unwrap_or(count);
    let places = (0..=count).map(|place| {
        let mut name = match place {
            _ if place == count => texts::answering::CHECK_TAB.into(),
            _ if place == current => format!("Question {} of {count}", place + 1),
            _ => (place + 1).to_string(),
        };
        if choice.chosen(place).is_some() {
            name += &format!(" {CHOSEN}");
        }
        let button = style::switch(None, &name, place == current);
        (Spot::Place(place), button)
    });
    let mut places: Vec<_> = places.collect();
    let widths = places.iter().map(|(_, button)| style::width(button));
    if usize::from(widths.sum::<u16>()) + count > width {
        places = vec![places.swap_remove(current)];
    }
    places
}

fn question(setting: &Setting<'_>, topic: &Topic, width: usize) -> Vec<Line<'static>> {
    let mut lines = setting.markdown.format(&topic.question, width).to_vec();
    if topic.multiple {
        lines.extend(
            wrap(texts::answering::CAN_CHOOSE_SEVERAL, width)
                .into_iter()
                .map(|line| Line::from(line.fg(theme::SECONDARY))),
        );
    }
    if let Some(note) = &topic.note {
        lines.extend(recommendation(setting.markdown, note, width));
    }
    for one in &topic.advice {
        lines.extend(advice::lines(setting.markdown, one, width));
    }
    let outcome = handed_over::outcome(setting.markdown, setting.handed_over, width);
    lines.extend(outcome);
    lines
}

/// What comes before the title of an option.
fn lead(choice: &Choice, topic: &Topic, row: usize) -> Vec<Span<'static>> {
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
}

fn rows(
    setting: &Setting<'_>,
    choice: &Choice,
    topic: &Topic,
    width: usize,
) -> Vec<(Spot, Vec<Line<'static>>)> {
    if topic.options.is_empty() {
        return match setting.writing {
            Some(Writing::Own) => Vec::new(),
            _ => vec![(Spot::Row(0), answer(setting, choice, width))],
        };
    }
    let lead = |row| lead(choice, topic, row);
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
    let mut text = match own {
        "" => texts::answering::OWN_ANSWER.into(),
        own => format!("My own answer: {own}"),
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

/// The answer so far to a question without options.
fn answer(setting: &Setting<'_>, choice: &Choice, width: usize) -> Vec<Line<'static>> {
    let position = choice.position().unwrap_or_default();
    let (text, color) = match choice.text(position, Writing::Own) {
        _ if setting.unfinished.contains(&(position, Writing::Own)) => {
            let text = format!("{UNSENT} {}", texts::answering::UNFINISHED_ANSWER);
            (text, theme::NEEDS_YOU)
        }
        "" => (texts::answering::NOT_ANSWERED.into(), theme::SECONDARY),
        own => (format!("Your answer: {own}"), theme::TEXT),
    };
    let mut lines = wrap(&text, width);
    super::decision::shorten(&mut lines, 3, width);
    let lines = lines.into_iter();
    lines.map(|line| Line::from(line.fg(color))).collect()
}

/// The color of who recommends something, the same as elsewhere on the screen.
fn color(by: Adviser) -> Color {
    match by {
        Adviser::Planner | Adviser::Agent => theme::PLANNER,
        Adviser::Worker => theme::WORKING,
    }
}

/// Who recommends something, in a color of their own, and why.
pub fn recommendation(markdown: &Markdown, mark: &Mark, width: usize) -> Vec<Line<'static>> {
    let who = mark.by.recommends();
    let reason = mark.reason.as_deref();
    match reason {
        Some(_) => labelled(markdown, who, color(mark.by), reason, width),
        None => labelled(
            markdown,
            &format!("{who} this"),
            color(mark.by),
            None,
            width,
        ),
    }
}

/// A text with a label in a color of its own. The label has no Markdown.
pub fn labelled(
    markdown: &Markdown,
    label: &str,
    color: Color,
    text: Option<&str>,
    width: usize,
) -> Vec<Line<'static>> {
    let (label, text) = match text {
        // Something like a list has to start on a line of its own.
        Some(text) if text.contains('\n') => (format!("{label}:"), format!("\n\n{text}")),
        Some(text) => (format!("{label}:"), format!(" {text}")),
        None => (label.to_owned(), String::new()),
    };
    let text = format!("**{}**{text}", escaped(&label));
    let mut lines = markdown.format(&text, width).to_vec();
    // The label can be wrapped, which only changes its spaces.
    let mut left = label.chars().filter(|c| !c.is_whitespace()).count();
    for line in &mut lines {
        for mut span in std::mem::take(&mut line.spans) {
            let mut end = 0;
            for (at, c) in span.content.char_indices() {
                if left == 0 {
                    break;
                }
                left -= usize::from(!c.is_whitespace());
                end = at + c.len_utf8();
            }
            let rest = span.content[end..].to_owned();
            if end > 0 {
                let part = span.content[..end].to_owned();
                line.spans.push(Span::styled(part, span.style.fg(color)));
            }
            if !rest.is_empty() {
                span.content = rest.into();
                line.spans.push(span);
            }
        }
    }
    lines
}

/// A text that Markdown shows as it is, such as a name.
fn escaped(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            result.push('\\');
        }
        result.push(c);
    }
    result
}

/// An option with what follows from it and who recommends it. `lead` comes before its title.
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
    if let Some(explanation) = &option.explanation {
        lines.extend(markdown.format(explanation, room).iter().cloned());
    }
    for mark in &option.marks {
        let mut star = Some(format!("{RECOMMENDED} "));
        for mut line in recommendation(markdown, mark, room.saturating_sub(2).max(1)) {
            let star = star.take().unwrap_or_else(|| "  ".into());
            line.spans
                .insert(0, decoration(star.fg(color(mark.by)).bold()));
            lines.push(line);
        }
    }
    for one in &option.advice {
        lines.extend(advice::lines(markdown, one, room));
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
            None => add("!", texts::answering::NOT_ANSWERED, theme::WARNING),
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

/// The keys as buttons.
fn buttons(setting: &Setting<'_>, choice: &Choice, width: usize) -> Vec<Button> {
    let mut all = Vec::new();
    let mut add = |key: KeyCode, name: &str, text: &str, look| {
        all.push((key, style::answer(name, text, look, 0)));
    };
    if setting.over.is_some() {
        add(
            KeyCode::Esc,
            "esc",
            texts::answering::CLOSE_BUTTON,
            Look::Likely,
        );
    } else {
        let is_own = choice
            .topic()
            .is_some_and(|topic| choice.cursor() == topic.options.len());
        let is_multiple = choice.topic().is_some_and(|topic| topic.multiple);
        let is_chosen = choice
            .position()
            .is_some_and(|p| choice.chosen(p).is_some());
        let count = choice.topics().len();
        let next = match choice.next() {
            next if next < count => format!("Next: question {} of {count}", next + 1),
            _ => texts::answering::CHECK_BUTTON.into(),
        };
        let button = style::answer("enter", &next, Look::Likely, 0);
        let fits = usize::from(style::width(&button)) <= width;
        let enter = match choice.position() {
            None if choice.sends() && setting.approves => {
                texts::answering::APPROVE_WITH_ANSWERS_BUTTON
            }
            None if choice.sends() => texts::answering::SEND_ALL_BUTTON,
            None => texts::answering::GO_TO_MISSING_BUTTON,
            Some(_) if is_own && !(is_multiple && is_chosen) => texts::answering::WRITE_BUTTON,
            Some(_) if choice.sends() && setting.approves => {
                texts::answering::APPROVE_WITH_ANSWER_BUTTON
            }
            Some(_) if choice.sends() => texts::answering::SEND_BUTTON,
            Some(_) if fits => &next,
            Some(_) => texts::answering::NEXT_BUTTON,
        };
        add(KeyCode::Enter, "enter", enter, Look::Likely);
        if is_multiple {
            add(
                KeyCode::Char(' '),
                "space",
                texts::answering::SWITCH_BUTTON,
                Look::Plain,
            );
        }
        if let Some(position) = choice.position() {
            let text = match choice.text(position, Writing::Comment) {
                "" => texts::answering::COMMENT_BUTTON,
                _ => texts::answering::EDIT_COMMENT_BUTTON,
            };
            add(KeyCode::Char('c'), "c", text, Look::Plain);
        }
        if choice.position() != Some(0) {
            add(
                KeyCode::Left,
                "\u{2190}",
                texts::answering::BACK_BUTTON,
                Look::Plain,
            );
        }
        if let Some(text) = setting.architect {
            add(KEY, "J", text, Look::Plain);
        }
        add(
            KeyCode::Esc,
            "esc",
            texts::answering::LEAVE_BUTTON,
            Look::Plain,
        );
    }
    all
}

/// Puts the buttons into as many rows as they need.
fn divide(all: Vec<Button>, width: usize) -> Vec<Vec<Button>> {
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
    // A short question without options can be complete in fewer lines.
    let has_all = arranged.close() <= height;
    if !has_all && arranged.fixed() + 4 > height {
        arranged.pack_buttons(inside(area).width.into());
    }
    // The options matter more than anything around them.
    if !has_all && arranged.fixed() + 4 > height {
        arranged.title.truncate(1);
        arranged.buttons.truncate(1);
        if arranged.fixed() + 3 > height {
            arranged.title.clear();
            let is_needed = setting.over.is_some();
            arranged.notes.truncate(usize::from(is_needed));
            if arranged.fixed() + 3 > height {
                arranged.places.clear();
            }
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
    arranged.is_apart &= arranged.close() + arranged.between() <= height;
    let has_gaps = arranged.close() <= height;
    let gap = usize::from(has_gaps);
    let gaps = if has_gaps { arranged.gaps() } else { 0 };
    let mut room = height.saturating_sub(arranged.fixed() + gaps);
    let rows = arranged.options() + arranged.between();
    // Without a line, the rest of an option would look like the end of the question.
    let has_line = rows > 0 && arranged.question.len() + rows > room && room >= LINE;
    room -= usize::from(has_line);
    let (question, options) = share(arranged.question.len(), rows, room);
    let start = area.y + arranged.title.len() as u16;

    if !arranged.places.is_empty() {
        draw_places(frame, setting, choice, &arranged.places, inside(take(1)));
        take(gap);
    }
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
    if rows > 0 {
        take(gap);
    }
    for note in &arranged.notes {
        frame.render_widget(note.clone(), inside(take(1)));
    }
    if arranged.has_gap_below_notes() {
        take(gap);
    }
    for buttons in &arranged.buttons {
        let row = inside(take(1));
        let mut x = row.x + arranged.column as u16;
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

fn draw_places(
    frame: &mut Frame<'_>,
    setting: &Setting<'_>,
    choice: &Choice,
    places: &[(Spot, Vec<Span<'static>>)],
    row: Rect,
) {
    let mut hits = setting.hits.borrow_mut();
    hits.add_area(row, Area::Question);
    let mut x = row.x;
    for (spot, button) in places {
        let width = style::width(button);
        let place = Rect::new(x, row.y, width, 1).intersection(row);
        x += width + 1;
        frame.render_widget(Line::from(button.clone()), place);
        if setting.over.is_none() {
            hits.add_decision(place, Target::Choice(*spot), &about(choice));
        }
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
    let gap = usize::from(arranged.is_apart);
    let all = arranged.options() + arranged.between();
    let mut start = 0;
    let (mut from, mut size) = (0, all);
    let mut option_lines = Vec::with_capacity(arranged.rows.len());
    for (spot, lines) in &arranged.rows {
        if Some(*spot) == current {
            (from, size) = (start, lines.len());
        }
        option_lines.push(start..start + lines.len());
        start += lines.len() + gap;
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
        let last = all.saturating_sub(height);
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
        start += lines.len() + gap;
    }
    let lines = [first, height, all];
    draw_scrollbar(frame, setting.hits, Scrolled::Options, inner, lines);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::choosing::{Asked, topics};
    use choreographer_core::idea::IdeaId;
    use choreographer_core::question::QuestionId;

    #[test]
    fn the_agent_of_an_idea_has_the_color_of_the_planner() {
        let mut question = crate::app::tests::question(8, "Which one?", &["left"]);
        question.parts[0].options[0].recommendation = Some("It is short.".into());
        let topics = topics(Asked::Idea(IdeaId(1), QuestionId(8)), &question);
        let mark = &topics[0].options[0].marks[0];
        let line = &recommendation(&Markdown::default(), mark, 60)[0];
        assert_eq!(line.to_string(), "The agent recommends: It is short.");
        assert_eq!(line.spans[0].style.fg, Some(theme::PLANNER));
    }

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
