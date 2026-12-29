//! Selects text with the mouse.
//!
//! Drawing records the lines of every text that can be selected, also some that are not visible.
//! A selection belongs to these lines and not to the screen, so it stays right when the text is
//! scrolled or grows. It ends when its lines change or break in other places.
//!
//! What is no text, such as a bar or a line number, is marked in the style of its span. The marks
//! remove attributes that nothing here ever sets, so they change nothing on the screen.

use crate::markdown::addresses;
use crate::theme;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::collections::BTreeMap;
use std::ops::Range;
use std::time::{Duration, Instant};
use unicode_segmentation::UnicodeSegmentation;

const DECORATION: Modifier = Modifier::HIDDEN;
/// The line goes on in the next one, without anything or with a space between them.
const BROKEN: Modifier = Modifier::SLOW_BLINK;
const BROKEN_AT_SPACE: Modifier = Modifier::SLOW_BLINK.union(Modifier::RAPID_BLINK);
/// The whole line is no text.
const LEFT_OUT: Modifier = Modifier::RAPID_BLINK;

/// A second click within this time belongs to the first one.
const AGAIN: Duration = Duration::from_millis(400);
/// How many lines are recorded above and below what is visible, for words that go on there.
const MARGIN: usize = 40;
/// How often a text moves while the mouse is beyond its edge.
pub const STEP: Duration = Duration::from_millis(50);

/// Marks a part of a line that is not copied.
pub fn decoration(span: impl Into<Span<'static>>) -> Span<'static> {
    let span = span.into();
    let style = span.style.remove_modifier(DECORATION);
    span.style(style)
}

pub fn is_decoration(span: &Span<'_>) -> bool {
    span.style.sub_modifier.contains(DECORATION)
}

fn mark(modifier: Modifier) -> Span<'static> {
    Span::styled("", Style::new().remove_modifier(modifier))
}

/// Belongs into a line that was broken only because it was too long. It has no width.
pub fn line_break(at_space: bool) -> Span<'static> {
    mark(if at_space { BROKEN_AT_SPACE } else { BROKEN })
}

pub fn is_line_break(span: &Span<'_>) -> bool {
    span.content.is_empty() && span.style.sub_modifier.contains(BROKEN)
}

/// Belongs into a line that is not copied at all, not even as an empty line.
pub fn left_out() -> Span<'static> {
    mark(LEFT_OUT)
}

/// A text of its own. A selection never leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Conversation,
    Details,
    /// The progress of a worker, above its output.
    Progress,
    /// The question above the options to choose from.
    Question,
}

/// An entry of a text, whose number never changes, and a line in it.
pub type Key = (i64, usize);

/// A line and a column.
type Place = (Key, usize);

#[derive(Debug)]
struct TextLine {
    key: Key,
    /// The parts, and whether they are decoration.
    parts: Vec<(String, bool)>,
    /// What stands between this line and the next one.
    end: &'static str,
    is_left_out: bool,
}

/// What the user sees as one character.
struct Symbol<'a> {
    text: &'a str,
    x: usize,
    width: usize,
}

impl TextLine {
    fn new(key: Key, line: &Line<'_>) -> Self {
        let marks = line.spans.iter().filter(|span| span.content.is_empty());
        let marks: Vec<_> = marks.map(|span| span.style.sub_modifier).collect();
        let end = if marks.contains(&BROKEN_AT_SPACE) {
            " "
        } else if marks.contains(&BROKEN) {
            ""
        } else {
            "\n"
        };
        let parts = line.spans.iter().filter(|span| !span.content.is_empty());
        let parts = parts.map(|span| (span.content.to_string(), is_decoration(span)));
        Self {
            key,
            parts: parts.collect(),
            end,
            is_left_out: marks.contains(&LEFT_OUT),
        }
    }

    /// Everything that is no decoration.
    fn symbols(&self) -> impl Iterator<Item = Symbol<'_>> {
        let mut x = 0;
        let parts = self.parts.iter().filter(|_| !self.is_left_out);
        parts.flat_map(move |(text, is_decoration)| {
            let start = x;
            x += Span::raw(text).width();
            let mut x = start;
            let symbols = text.graphemes(true).map(move |text| {
                let width = Span::raw(text).width();
                x += width;
                Symbol {
                    text,
                    x: x - width,
                    width,
                }
            });
            symbols.filter(move |_| !is_decoration)
        })
    }

    /// Everything up to the end of the text, to find out if it has changed. What follows is only
    /// decoration, such as the edge of a bubble that gets wider, and moves nothing.
    fn whole(&self) -> String {
        let end = self
            .parts
            .iter()
            .rposition(|(_, is_decoration)| !is_decoration);
        let parts = &self.parts[..end.map_or(0, |end| end + 1)];
        parts.iter().map(|(text, _)| text.as_str()).collect()
    }

    /// The columns between two places that belong to this line.
    fn columns(&self, (start, end): (Place, Place)) -> Option<(usize, usize)> {
        let is_inside = start.0 <= self.key && self.key <= end.0;
        let first = if self.key == start.0 { start.1 } else { 0 };
        let last = if self.key == end.0 { end.1 } else { usize::MAX };
        (is_inside && !self.is_left_out).then_some((first, last))
    }
}

/// A text on the screen.
#[derive(Debug)]
struct Page {
    region: Region,
    area: Rect,
    lines: Vec<TextLine>,
    /// The first visible one of the lines.
    first: usize,
}

impl Page {
    /// The closest place to a position of the screen.
    fn place_at(&self, position: Position) -> Option<Place> {
        let x = usize::from(position.x.saturating_sub(self.area.x));
        if position.y < self.area.y {
            return Some((self.lines.get(self.first)?.key, 0));
        }
        let row = usize::from(position.y - self.area.y);
        let height = usize::from(self.area.height);
        let end = self.lines.len().min(self.first + height);
        match self.lines[..end].get(self.first + row) {
            Some(line) => Some((line.key, x)),
            None => Some((self.lines[..end].last()?.key, usize::MAX)),
        }
    }

    /// The lines around a place that are one line in the text.
    fn whole_line(&self, place: Place) -> Option<&[TextLine]> {
        let at = self.lines.iter().position(|line| line.key == place.0)?;
        let is_end = |line: &TextLine| line.end == "\n";
        let start = self.lines[..at].iter().rposition(is_end);
        let end = self.lines[at..].iter().position(is_end);
        let start = start.map_or(0, |before| before + 1);
        let end = end.map_or(self.lines.len(), |end| at + end + 1);
        Some(&self.lines[start..end])
    }

    fn line_at(&self, place: Place) -> Option<(Place, Place)> {
        let lines = self.whole_line(place)?;
        Some(((lines.first()?.key, 0), (lines.last()?.key, usize::MAX)))
    }

    /// The word at a place. Paths, options and addresses are one word.
    fn word_at(&self, place: Place) -> Option<(Place, Place)> {
        let mut text = String::new();
        // Where each symbol is in the text and on the screen.
        let mut symbols: Vec<(Range<usize>, Place, Place)> = Vec::new();
        for line in self.whole_line(place)? {
            for symbol in line.symbols().filter(|symbol| symbol.width > 0) {
                let start = text.len();
                text.push_str(symbol.text);
                let last = symbol.x + symbol.width - 1;
                let (first, last) = ((line.key, symbol.x), (line.key, last));
                symbols.push((start..text.len(), first, last));
            }
            text.push_str(line.end);
        }
        let clicked = symbols
            .iter()
            .find(|(_, first, last)| (*first..=*last).contains(&place))?
            .0
            .clone();
        let word = word(&text, clicked)?;
        let mut inside = symbols.iter().filter(|(range, _, _)| {
            word.start <= range.start && range.end <= word.end && !range.is_empty()
        });
        let first = inside.next()?;
        let last = inside.next_back().unwrap_or(first);
        Some((first.1, last.2))
    }

    fn text(&self, range: (Place, Place)) -> String {
        let mut text = String::new();
        let mut end = "";
        for line in &self.lines {
            let Some((first, last)) = line.columns(range) else {
                continue;
            };
            text.push_str(end);
            let symbols = line.symbols();
            let symbols = symbols.filter(|one| one.x + one.width > first && one.x <= last);
            text.extend(symbols.map(|symbol| symbol.text));
            end = line.end;
        }
        text
    }

    fn highlight(&self, buffer: &mut Buffer, range: (Place, Place)) {
        for (y, line) in self.area.rows().zip(&self.lines[self.first..]) {
            let Some((first, last)) = line.columns(range) else {
                continue;
            };
            let mut paint = |x: usize, width: usize| {
                let x = u16::try_from(x).unwrap_or(u16::MAX);
                let cells = Rect::new(y.x.saturating_add(x), y.y, width as u16, 1);
                buffer.set_style(cells.intersection(y), theme::selection());
            };
            let mut is_empty = true;
            for symbol in line.symbols() {
                is_empty = false;
                if symbol.x + symbol.width > first && symbol.x <= last {
                    paint(symbol.x, symbol.width);
                }
            }
            // The line break is selected.
            if is_empty && line.key != range.1.0 {
                let parts = line.parts.iter().map(|(text, _)| Span::raw(text).width());
                paint(parts.sum(), 1);
            }
        }
    }
}

/// The word around a character of a text. Nothing if there is only space.
fn word(text: &str, clicked: Range<usize>) -> Option<Range<usize>> {
    if text[clicked.clone()].trim().is_empty() {
        return None;
    }
    let mut addresses = addresses::find(text).into_iter();
    if let Some(address) = addresses.find(|address| address.contains(&clicked.start)) {
        return Some(address);
    }
    let ends = |c: char| {
        c.is_whitespace() || "\"'`()[]{}<>,;|\u{2502}\u{201c}\u{201d}\u{2018}\u{2019}".contains(c)
    };
    if text[clicked.clone()].contains(ends) {
        return Some(clicked);
    }
    let start = text[..clicked.start].char_indices().rev();
    let start = start.take_while(|(_, c)| !ends(*c)).last();
    let start = start.map_or(clicked.start, |(at, _)| at);
    let end = text[clicked.end..].find(ends);
    let end = end.map_or(text.len(), |end| clicked.end + end);
    // The end of a sentence is no part of its last word.
    let word = text[start..end].trim_end_matches(['.', ':', '!', '?']);
    Some(start..(start + word.len()).max(clicked.end))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Character,
    Word,
    Line,
}

#[derive(Debug)]
struct Selected {
    region: Region,
    unit: Unit,
    /// Where it began.
    anchor: Place,
    /// The first and the last cell. Nothing if there is no text.
    range: Option<(Place, Place)>,
    /// The width for which the lines were broken.
    width: u16,
    /// What some of its lines are, to notice when they change.
    known: BTreeMap<Key, String>,
    /// Where the mouse is, as long as the button is pressed.
    mouse: Option<Position>,
}

/// The button is down on a text, and nothing is selected yet.
#[derive(Debug)]
struct Press {
    region: Region,
    position: Position,
    place: Place,
}

/// What came of a press when the button is released.
#[derive(Debug, PartialEq, Eq)]
pub enum Released {
    /// It was a click, or not on a text.
    Click,
    /// Something was selected. This is its text, which can be empty.
    Text(String),
}

#[derive(Debug)]
pub struct Selecting {
    /// How soon a click has to follow another one to belong to it.
    pub again: Duration,
    pages: Vec<Page>,
    press: Option<Press>,
    /// The last press, and how many belonged together.
    last: Option<(Instant, Region, Place, usize)>,
    selected: Option<Selected>,
}

impl Default for Selecting {
    fn default() -> Self {
        Self {
            again: AGAIN,
            pages: Vec::new(),
            press: None,
            last: None,
            selected: None,
        }
    }
}

impl Selecting {
    /// Forgets what the last frame showed.
    pub fn start_frame(&mut self) {
        self.pages.clear();
    }

    /// An entry of a text has another number from now on.
    pub fn rename(&mut self, region: Region, from: i64, to: i64) {
        let rename = |key: &mut Key| {
            if key.0 == from {
                key.0 = to;
            }
        };
        let pages = self.pages.iter_mut().filter(|page| page.region == region);
        for line in pages.flat_map(|page| &mut page.lines) {
            rename(&mut line.key);
        }
        if let Some(press) = self.press.as_mut().filter(|press| press.region == region) {
            rename(&mut press.place.0);
        }
        if let Some((_, _, place, _)) = self.last.as_mut().filter(|last| last.1 == region) {
            rename(&mut place.0);
        }
        if let Some(selected) = self.selected.as_mut().filter(|one| one.region == region) {
            rename(&mut selected.anchor.0);
            if let Some((start, end)) = &mut selected.range {
                rename(&mut start.0);
                rename(&mut end.0);
            }
            let known = std::mem::take(&mut selected.known).into_iter();
            let known = known.map(|(mut key, line)| {
                rename(&mut key);
                (key, line)
            });
            selected.known = known.collect();
        }
    }

    fn page(&self, region: Region) -> Option<&Page> {
        self.pages.iter().find(|page| page.region == region)
    }

    /// The text that follows the mouse now.
    pub fn dragged(&self) -> Option<Region> {
        let selected = self.selected.as_ref();
        let selected = selected.filter(|selected| selected.mouse.is_some())?;
        Some(selected.region)
    }

    /// Where the selection began that follows the mouse in this text. All lines from there on have
    /// to be recorded.
    pub fn anchor(&self, region: Region) -> Option<Key> {
        let selected = self.selected.as_ref();
        let selected = selected.filter(|_| self.dragged() == Some(region))?;
        Some(selected.anchor.0)
    }

    /// The lines that have to be recorded. `entries` have their numbers and counts of lines.
    pub fn window(
        &self,
        region: Region,
        entries: &[(i64, usize)],
        first: usize,
        height: usize,
    ) -> Range<usize> {
        let count: usize = entries.iter().map(|(_, lines)| lines).sum();
        let mut start = first.saturating_sub(MARGIN);
        let mut end = (first + height + MARGIN).min(count);
        if let Some((entry, line)) = self.anchor(region) {
            let before = entries.iter().take_while(|(id, _)| *id < entry);
            let at: usize = before.map(|(_, lines)| lines).sum::<usize>() + line;
            start = start.min(at);
            end = end.max(at + 1).min(count);
        }
        start.min(end)..end
    }

    /// Records a text that was just drawn, and shows what is selected in it. `first` is the first
    /// visible one of the lines.
    pub fn record(
        &mut self,
        buffer: &mut Buffer,
        region: Region,
        area: Rect,
        lines: &[(Key, Line<'_>)],
        first: usize,
    ) {
        let lines = lines.iter().map(|(key, line)| TextLine::new(*key, line));
        self.pages.push(Page {
            region,
            area,
            lines: lines.collect(),
            first,
        });
        self.follow(region);
        let selected = self.selected.as_ref().filter(|one| one.region == region);
        if let Some(range) = selected.and_then(|selected| selected.range)
            && let Some(page) = self.page(region)
        {
            page.highlight(buffer, range);
        }
    }

    /// The mouse cannot reach a text, because it slides and is not where it was drawn.
    pub fn cover(&mut self, region: Region) {
        self.pages.retain(|page| page.region != region);
    }

    /// Brings the selection up to date with the text that is on the screen now.
    fn follow(&mut self, region: Region) {
        let Some(page) = self.pages.iter().find(|page| page.region == region) else {
            return;
        };
        let Some(selected) = self.selected.as_mut().filter(|one| one.region == region) else {
            return;
        };
        let is_same = |line: &TextLine| {
            let known = selected.known.get(&line.key);
            known.is_none_or(|known| *known == line.whole())
        };
        if selected.width != page.area.width || !page.lines.iter().all(is_same) {
            self.selected = None;
            return;
        }
        let Some(head) = selected.mouse.and_then(|mouse| page.place_at(mouse)) else {
            return;
        };
        let around = |place| match selected.unit {
            Unit::Character => Some((place, place)),
            Unit::Word => page.word_at(place),
            Unit::Line => page.line_at(place),
        };
        // Between two words is nothing, but what was selected before stays.
        let ends = [around(selected.anchor), around(head)];
        let mut ends = ends.into_iter().flatten();
        selected.range = ends.next().map(|one| {
            let other = ends.next().unwrap_or(one);
            (one.0.min(other.0), one.1.max(other.1))
        });
    }

    fn start(&mut self, press: &Press, unit: Unit, mouse: Position) {
        let Some(page) = self.page(press.region) else {
            return;
        };
        let mut lines = page.lines.iter();
        let line = lines.find(|line| line.key == press.place.0);
        let known = line.map(|line| (line.key, line.whole()));
        self.selected = Some(Selected {
            region: press.region,
            unit,
            anchor: press.place,
            range: None,
            width: page.area.width,
            known: known.into_iter().collect(),
            mouse: Some(mouse),
        });
        self.follow(press.region);
    }

    /// The button is pressed. The second click at the same
    /// place selects a word, and the third one a line.
    pub fn press(&mut self, position: Position, now: Instant) {
        self.clear();
        // The column of the scrollbar belongs to it, as for everything else in a row.
        let mut pages = self.pages.iter().rev();
        let page = pages.find(|page| {
            let area = page.area;
            Rect::new(area.x, area.y, area.width.saturating_add(1), area.height).contains(position)
        });
        let Some((region, place)) = page.and_then(|page| {
            let place = page.place_at(position)?;
            Some((page.region, place))
        }) else {
            self.last = None;
            return;
        };
        let last = self.last.filter(|(at, in_region, at_place, _)| {
            (*in_region, *at_place) == (region, place) && now.duration_since(*at) < self.again
        });
        let count = last.map_or(1, |(_, _, _, count)| (count + 1).min(3));
        self.last = Some((now, region, place, count));
        let press = Press {
            region,
            position,
            place,
        };
        match count {
            1 => self.press = Some(press),
            2 => self.start(&press, Unit::Word, position),
            _ => self.start(&press, Unit::Line, position),
        }
    }

    /// The mouse moves with the pressed button. Returns whether it was pressed on a text.
    pub fn drag(&mut self, position: Position) -> bool {
        if let Some(press) = self.press.take_if(|press| press.position != position) {
            self.last = None;
            self.start(&press, Unit::Character, position);
        } else if let Some(selected) = &mut self.selected
            && let Some(mouse) = &mut selected.mouse
        {
            *mouse = position;
            let region = selected.region;
            self.follow(region);
        } else {
            return self.press.is_some();
        }
        true
    }

    pub fn release(&mut self, position: Position) -> Released {
        self.drag(position);
        self.press = None;
        let Some(selected) = &mut self.selected else {
            return Released::Click;
        };
        if selected.mouse.take().is_none() {
            return Released::Click;
        }
        // Back where it began, the user has changed their mind.
        let is_nothing = |(start, end)| selected.unit == Unit::Character && start == end;
        let Some(range) = selected.range.filter(|range| !is_nothing(*range)) else {
            self.selected = None;
            return Released::Text(String::new());
        };
        let region = selected.region;
        let Some(page) = self.pages.iter().find(|page| page.region == region) else {
            return Released::Text(String::new());
        };
        let lines = page.lines.iter();
        let lines = lines.filter(|line| range.0.0 <= line.key && line.key <= range.1.0);
        selected.known = lines.map(|line| (line.key, line.whole())).collect();
        Released::Text(page.text(range))
    }

    /// The next click starts to count again, because this one did something else.
    pub fn forget_clicks(&mut self) {
        self.last = None;
    }

    /// A press is no click any more.
    pub fn cancel_press(&mut self) {
        self.press = None;
    }

    /// Removes the selection. Returns whether there was one.
    pub fn clear(&mut self) -> bool {
        self.press = None;
        self.selected.take().is_some()
    }

    /// Removes the selection if it is not in the conversation, because the details show something
    /// else.
    pub fn clear_details(&mut self) {
        let is_there = |region| region != Region::Conversation;
        self.press.take_if(|press| is_there(press.region));
        self.selected.take_if(|selected| is_there(selected.region));
        self.last.take_if(|(_, region, _, _)| is_there(*region));
    }

    /// How far the text has to move because the mouse is above or below it.
    pub fn beyond(&self) -> isize {
        let Some(page) = self.dragged().and_then(|region| self.page(region)) else {
            return 0;
        };
        let mouse = self.selected.as_ref().and_then(|selected| selected.mouse);
        let Some(mouse) = mouse.filter(|_| page.region != Region::Progress) else {
            return 0;
        };
        let speed = |distance: u16| 1 + isize::from((distance / 2).min(4) as i16);
        if mouse.y < page.area.y {
            -speed(page.area.y - mouse.y)
        } else if mouse.y >= page.area.bottom() {
            speed(mouse.y - page.area.bottom())
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests;
