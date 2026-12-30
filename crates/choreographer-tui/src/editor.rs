//! A text editor for everything that the user writes.
//!
//! `ratatui-textarea` keeps the text, the history and the selection, and breaks long lines. It
//! measures single characters, moves the cursor when the text is scrolled, and forgets the column
//! when the cursor passes a short line. So moving by lines, the mouse and drawing are done here,
//! by what the user sees as one character.

use crate::theme;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::Span;
use ratatui::widgets::Widget;
use ratatui_textarea::{CursorMove, TextArea, WrapMode};
use std::cell::Cell;
use unicode_segmentation::UnicodeSegmentation;

/// Every typed character is a step of its own.
const HISTORY: usize = 2000;
const TAB: usize = 4;

/// A line of the text, and a character in it.
type Place = (usize, usize);

#[derive(Debug)]
pub struct Editor {
    area: TextArea<'static>,
    /// Where it was drawn, for the mouse.
    drawn: Cell<Rect>,
    /// The first visible row.
    top: Cell<usize>,
    /// The cursor has to be visible with the next drawing.
    reveals: Cell<bool>,
    /// The column that up and down try to keep.
    column: Option<usize>,
    /// What [`Self::replace`] has replaced, with its own history. Undo goes back to the last one.
    replaced: Vec<TextArea<'static>>,
    /// What undo has taken away of that, and the text that it had replaced.
    undone: Vec<(TextArea<'static>, String)>,
}

/// A part of a line that is shown as one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    line: usize,
    start: usize,
    end: usize,
    /// The line ends here.
    is_last: bool,
}

/// What the user sees as one character. It can consist of several.
struct Piece<'a> {
    text: &'a str,
    /// The first character in the line, and how many there are.
    at: usize,
    count: usize,
    /// The column in the row, and how many it needs.
    x: usize,
    width: usize,
}

impl PartialEq for Editor {
    fn eq(&self, other: &Self) -> bool {
        self.area.lines() == other.area.lines()
    }
}

impl Editor {
    /// Starts with this text, and the cursor behind it.
    pub fn new(text: &str) -> Self {
        let mut area = TextArea::from(text.split('\n'));
        area.set_wrap_mode(WrapMode::WordOrGlyph);
        area.set_tab_length(TAB as u8);
        area.set_max_histories(HISTORY);
        area.move_cursor(CursorMove::Jump(u16::MAX, u16::MAX));
        Self {
            area,
            drawn: Cell::default(),
            top: Cell::new(0),
            reveals: Cell::new(true),
            column: None,
            replaced: Vec::new(),
            undone: Vec::new(),
        }
    }

    pub fn text(&self) -> String {
        self.area.lines().join("\n")
    }

    /// Whether there is nothing that backspace could remove.
    pub fn is_at_start(&self) -> bool {
        self.cursor() == (0, 0) && self.selection().is_none()
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((first, start), (last, end)) = self.selection()?;
        let lines = self.area.lines()[first..=last].iter().enumerate();
        let lines = lines.map(|(index, line)| {
            let to = if first + index == last {
                end
            } else {
                usize::MAX
            };
            let from = if index == 0 { start } else { 0 };
            line.chars().take(to).skip(from).collect::<String>()
        });
        Some(lines.collect::<Vec<_>>().join("\n"))
    }

    /// Puts text in the place of the selection, or at the cursor.
    pub fn insert(&mut self, text: &str) {
        self.changed();
        self.area.insert_str(text);
    }

    /// Puts another text in the place of all of it, with the cursor at its end. This is one step for
    /// undo, while the text area would make two of it.
    pub fn replace(&mut self, text: &str) {
        if self.text() == text {
            return;
        }
        self.changed();
        self.area.cancel_selection();
        let area = std::mem::replace(&mut self.area, Self::new(text).area);
        self.replaced.push(area);
        self.undone.clear();
    }

    fn undo(&mut self) {
        if !self.area.undo()
            && let Some(area) = self.replaced.pop()
        {
            self.area.cancel_selection();
            let area = std::mem::replace(&mut self.area, area);
            self.undone.push((area, self.text()));
        }
    }

    fn redo(&mut self) {
        // The replaced area can still know older steps that were undone before.
        let text = self.text();
        match self.undone.pop_if(|(_, before)| *before == text) {
            Some((area, _)) => {
                let area = std::mem::replace(&mut self.area, area);
                self.replaced.push(area);
            }
            None => drop(self.area.redo()),
        }
    }

    fn changed(&mut self) {
        self.column = None;
        self.reveals.set(true);
    }

    /// Handles the keys that edit or move. The others do nothing.
    pub fn key(&mut self, key: KeyEvent) {
        let has = |modifier| key.modifiers.contains(modifier);
        let (control, alt) = (has(KeyModifiers::CONTROL), has(KeyModifiers::ALT));
        let shift = has(KeyModifiers::SHIFT);
        let by_word = control || alt;
        let code = match key.code {
            KeyCode::Char(character) if by_word => KeyCode::Char(character.to_ascii_lowercase()),
            code => code,
        };
        let column = self.column;
        self.changed();
        match code {
            KeyCode::Up => self.move_by_row(-1, column, shift),
            KeyCode::Down => self.move_by_row(1, column, shift),
            KeyCode::Left if by_word => self.step(CursorMove::WordBack, shift),
            KeyCode::Right if by_word => self.step(CursorMove::WordForward, shift),
            // Some terminals send these for alt and an arrow, or for command and an arrow.
            KeyCode::Char('b') if alt => self.step(CursorMove::WordBack, false),
            KeyCode::Char('f') if alt => self.step(CursorMove::WordForward, false),
            KeyCode::Char('a') if control => self.move_in_row(false, shift),
            KeyCode::Char('e') if control => self.move_in_row(true, shift),
            KeyCode::Left => self.move_by_piece(false, shift),
            KeyCode::Right => self.move_by_piece(true, shift),
            KeyCode::Home if control => self.go((0, 0), shift),
            KeyCode::End if control => self.go(self.end(), shift),
            KeyCode::Home => self.move_in_row(false, shift),
            KeyCode::End => self.move_in_row(true, shift),
            KeyCode::Backspace if by_word => drop(self.area.delete_word()),
            KeyCode::Char('w') if control => drop(self.area.delete_word()),
            KeyCode::Delete if by_word => drop(self.area.delete_next_word()),
            KeyCode::Char('d') if alt => drop(self.area.delete_next_word()),
            KeyCode::Backspace => self.delete(false),
            KeyCode::Char('h') if control => self.delete(false),
            KeyCode::Delete => self.delete(true),
            KeyCode::Char('u') if control => {
                // It would only remove the selection otherwise.
                self.area.cancel_selection();
                self.area.clear();
            }
            KeyCode::Char('z') if control && shift => self.redo(),
            KeyCode::Char('y') if control => self.redo(),
            KeyCode::Char('z') if control => self.undo(),
            KeyCode::Char(character) if !by_word => self.area.insert_char(character),
            _ => {}
        }
    }

    fn cursor(&self) -> Place {
        let cursor = self.area.cursor();
        (cursor.0, cursor.1)
    }

    fn end(&self) -> Place {
        let line = self.area.lines().len() - 1;
        (line, self.length(line))
    }

    fn length(&self, line: usize) -> usize {
        self.area.lines()[line].chars().count()
    }

    /// The start and the end of the selection, if there is anything in it.
    fn selection(&self) -> Option<(Place, Place)> {
        let range = self.area.selection_range();
        range.filter(|(start, end)| start != end)
    }

    fn select(&mut self, selects: bool) {
        if !selects {
            self.area.cancel_selection();
        } else if self.selection().is_none() {
            self.area.start_selection();
        }
    }

    fn step(&mut self, step: CursorMove, selects: bool) {
        self.select(selects);
        self.area.move_cursor(step);
    }

    fn go(&mut self, (line, at): Place, selects: bool) {
        let limit = |value| u16::try_from(value).unwrap_or(u16::MAX);
        self.step(CursorMove::Jump(limit(line), limit(at)), selects);
    }

    /// The character next to a place, or nothing at the start and the end of a line.
    fn neighbor(&self, (line, at): Place, forward: bool) -> Option<(usize, usize)> {
        let line = &self.area.lines()[line];
        let mut pieces = pieces(line, 0, usize::MAX).into_iter();
        let found = pieces.find(|piece| {
            let end = piece.at + piece.count;
            if forward { at < end } else { at <= end }
        });
        let found = found.filter(|piece| forward || piece.at < at);
        found.map(|piece| (piece.at, piece.at + piece.count))
    }

    fn move_by_piece(&mut self, forward: bool, selects: bool) {
        if let Some((start, end)) = self.selection().filter(|_| !selects) {
            return self.go(if forward { end } else { start }, false);
        }
        let (line, at) = self.cursor();
        let next = match self.neighbor((line, at), forward) {
            Some((_, end)) if forward => (line, end),
            Some((start, _)) => (line, start),
            None if forward && line + 1 < self.area.lines().len() => (line + 1, 0),
            None if !forward && line > 0 => (line - 1, self.length(line - 1)),
            None => (line, at),
        };
        self.go(next, selects);
    }

    fn delete(&mut self, forward: bool) {
        let (line, at) = self.cursor();
        if self.selection().is_none()
            && let Some((start, end)) = self.neighbor((line, at), forward)
        {
            self.go((line, start), false);
            self.area.delete_str(end - start);
        } else if !forward {
            self.area.delete_char();
        } else if self.selection().is_some() || (line, at) != self.end() {
            self.area.delete_next_char();
        }
    }

    /// Moves to the start or the end of the row, and from there to that of the line.
    fn move_in_row(&mut self, forward: bool, selects: bool) {
        let rows = self.rows();
        let row = rows[row_of(&rows, self.cursor())];
        let (edge, line_edge) = match forward {
            true => (self.last_place(row), (row.line, self.length(row.line))),
            false => ((row.line, row.start), (row.line, 0)),
        };
        let is_there = self.cursor() == edge;
        self.go(if is_there { line_edge } else { edge }, selects);
    }

    fn move_by_row(&mut self, step: isize, column: Option<usize>, selects: bool) {
        let rows = self.rows();
        let (row, x) = self.on_screen(&rows, self.cursor());
        let column = column.unwrap_or(x);
        let next = row.checked_add_signed(step);
        let place = match next.and_then(|next| rows.get(next)) {
            Some(next) => self.place_in(*next, column),
            None if step < 0 => (0, 0),
            None => self.end(),
        };
        self.go(place, selects);
        self.column = Some(column);
    }

    /// The text as rows of the width in which it was drawn last.
    fn rows(&self) -> Vec<Row> {
        let mut starts = Vec::new();
        loop {
            let start = self.area.screen_to_data(starts.len(), 0);
            // Behind the last row, it stays there.
            if starts.last() == Some(&(start.0, start.1)) {
                break;
            }
            starts.push((start.0, start.1));
        }
        let ends = starts.iter().skip(1).map(Some).chain([None]);
        let rows = starts.iter().zip(ends).map(|(&(line, start), next)| {
            let next = next.filter(|next| next.0 == line);
            Row {
                line,
                start,
                end: next.map_or_else(|| self.length(line), |next| next.1),
                is_last: next.is_none(),
            }
        });
        rows.collect()
    }

    fn rows_at(&self, width: u16) -> Vec<Row> {
        // It breaks the lines when it is drawn. Nothing of that is used.
        let area = Rect::new(0, 0, width.max(1), 1);
        (&self.area).render(area, &mut Buffer::empty(area));
        self.rows()
    }

    /// How many rows it needs.
    pub fn height(&self, width: u16) -> usize {
        self.rows_at(width).len()
    }

    fn pieces(&self, row: Row) -> Vec<Piece<'_>> {
        pieces(&self.area.lines()[row.line], row.start, row.end)
    }

    /// The last place that belongs to a row. The end of a broken row is the start of the next.
    fn last_place(&self, row: Row) -> Place {
        let pieces = self.pieces(row);
        let last = pieces.last().filter(|_| !row.is_last);
        (row.line, last.map_or(row.end, |piece| piece.at))
    }

    fn place_in(&self, row: Row, x: usize) -> Place {
        let pieces = self.pieces(row);
        let found = pieces.iter().find(|piece| x < piece.x + piece.width);
        found.map_or_else(|| self.last_place(row), |piece| (row.line, piece.at))
    }

    /// The row and the column of a place.
    fn on_screen(&self, rows: &[Row], place: Place) -> (usize, usize) {
        let row = row_of(rows, place);
        let pieces = self.pieces(rows[row]);
        let before = pieces.iter().take_while(|piece| piece.at < place.1);
        (row, before.last().map_or(0, |piece| piece.x + piece.width))
    }

    /// The place in the text at a position of the screen, or the closest one.
    fn place_at(&self, position: Position) -> Place {
        let (rows, drawn) = (self.rows(), self.drawn.get());
        let row = self.top.get() + usize::from(position.y.saturating_sub(drawn.y));
        // Dragging out of the box goes on in this direction.
        let row = row.saturating_sub(usize::from(position.y < drawn.y));
        let row = rows[row.min(rows.len() - 1)];
        self.place_in(row, position.x.saturating_sub(drawn.x).into())
    }

    /// Sets the cursor, or selects up to this position.
    pub fn click(&mut self, position: Position, selects: bool) {
        let place = self.place_at(position);
        self.changed();
        self.go(place, selects);
    }

    /// Scrolls the text. The cursor stays where it is, and is visible again with the next key.
    pub fn scroll(&self, step: isize) {
        self.top.set(self.top.get().saturating_add_signed(step));
        self.reveals.set(false);
    }

    /// Shows a row at the top, like [`Self::scroll`].
    pub fn show_line(&self, line: usize) {
        self.top.set(line);
        self.reveals.set(false);
    }

    /// Draws the text, and the cursor if it has the focus. Returns the first visible row and how
    /// many there are.
    pub fn draw(&self, frame: &mut Frame<'_>, area: Rect, has_focus: bool) -> (usize, usize) {
        let rows = self.rows_at(area.width);
        let visible = usize::from(area.height);
        let (row, x) = self.on_screen(&rows, self.cursor());
        let mut top = self.top.get();
        let before = self.drawn.replace(area);
        let has_moved = before.as_size() != area.as_size();
        if self.reveals.take() || has_moved {
            top = top.max((row + 1).saturating_sub(visible)).min(row);
        }
        top = top.min(rows.len().saturating_sub(visible));
        self.top.set(top);
        let selection = self.selection();
        for (y, row) in (area.y..area.bottom()).zip(&rows[top..]) {
            self.draw_row(frame.buffer_mut(), area, y, *row, selection);
        }
        if has_focus && (top..top + visible).contains(&row) {
            // There is a free column behind the text.
            let x = area.x + (x as u16).min(area.width);
            frame.set_cursor_position((x, area.y + (row - top) as u16));
        }
        (top, rows.len())
    }

    fn draw_row(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        y: u16,
        row: Row,
        selection: Option<(Place, Place)>,
    ) {
        let is_selected =
            |at| selection.is_some_and(|(a, b)| a <= (row.line, at) && (row.line, at) < b);
        let style = |at| match is_selected(at) {
            true => Style::new().bg(theme::SELECTED_TEXT),
            false => Style::new(),
        };
        let pieces = self.pieces(row);
        for piece in &pieces {
            // The space at which a line is broken can be behind the edge.
            if piece.width == 0 || piece.x + piece.width > area.width.into() {
                continue;
            }
            let spaces = " ".repeat(TAB);
            let text = match piece.text {
                "\t" => &spaces[..piece.width],
                text => text,
            };
            buffer.set_string(area.x + piece.x as u16, y, text, style(piece.at));
        }
        // A selected line break is visible, too.
        let end = pieces.last().map_or(0, |piece| piece.x + piece.width);
        if row.is_last && is_selected(row.end) && end < area.width.into() {
            buffer.set_string(area.x + end as u16, y, " ", style(row.end));
        }
    }
}

fn row_of(rows: &[Row], place: Place) -> usize {
    let after = rows.partition_point(|row| (row.line, row.start) <= place);
    after.saturating_sub(1)
}

/// The characters of a line from `start` to `end`, as the user sees them.
fn pieces(line: &str, start: usize, end: usize) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let (mut at, mut x) = (0, 0);
    for text in line.graphemes(true) {
        let count = text.chars().count();
        if at >= end {
            break;
        }
        if at >= start {
            let width = match text {
                "\t" => TAB - x % TAB,
                _ if text.contains(char::is_control) => 0,
                _ => Span::raw(text).width(),
            };
            pieces.push(Piece {
                text,
                at,
                count,
                x,
                width,
            });
            x += width;
        }
        at += count;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    const NONE: KeyModifiers = KeyModifiers::NONE;
    const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
    const CONTROL: KeyModifiers = KeyModifiers::CONTROL;
    const ALT: KeyModifiers = KeyModifiers::ALT;

    /// Draws it with a free column on the left, and returns the rows and the cursor.
    fn draw(editor: &Editor, width: u16, height: u16) -> (Vec<String>, Position) {
        let mut terminal = Terminal::new(TestBackend::new(width + 2, height)).unwrap();
        let area = Rect::new(1, 0, width, height);
        terminal
            .draw(|frame| {
                editor.draw(frame, area, true);
            })
            .unwrap();
        let cursor = terminal.get_cursor_position().unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer.content.chunks(usize::from(width) + 2);
        let rows = rows.map(|cells| {
            let text: String = cells.iter().map(ratatui::buffer::Cell::symbol).collect();
            text.trim().to_owned()
        });
        (rows.collect(), cursor)
    }

    fn press(editor: &mut Editor, code: KeyCode, modifiers: KeyModifiers) {
        editor.key(KeyEvent::new(code, modifiers));
    }

    fn control(editor: &mut Editor, key: char) {
        press(editor, KeyCode::Char(key), CONTROL);
    }

    #[test]
    fn control_u_removes_everything_and_can_be_undone() {
        let mut editor = Editor::new("");
        editor.insert("one\ntwo");
        press(&mut editor, KeyCode::Left, SHIFT);
        control(&mut editor, 'u');
        assert_eq!(editor.text(), "");
        control(&mut editor, 'z');
        assert_eq!(editor.text(), "one\ntwo");
        control(&mut editor, 'y');
        assert_eq!(editor.text(), "");
        control(&mut editor, 'z');
        press(&mut editor, KeyCode::Char('z'), CONTROL | SHIFT);
        assert_eq!(editor.text(), "");
    }

    #[test]
    fn words_can_be_removed_and_passed() {
        let mut editor = Editor::new("one zwei drei ");
        control(&mut editor, 'w');
        assert_eq!(editor.text(), "one zwei ");
        press(&mut editor, KeyCode::Left, ALT);
        press(&mut editor, KeyCode::Backspace, ALT);
        assert_eq!(editor.text(), "zwei ");
        press(&mut editor, KeyCode::Right, CONTROL);
        press(&mut editor, KeyCode::Char('b'), ALT);
        press(&mut editor, KeyCode::Char('x'), NONE);
        assert_eq!(editor.text(), "xzwei ");
        press(&mut editor, KeyCode::Char('q'), ALT);
        assert_eq!(editor.text(), "xzwei ", "it is no text");
    }

    #[test]
    fn text_replaces_the_selection() {
        let mut editor = Editor::new("one two");
        press(&mut editor, KeyCode::Left, CONTROL | SHIFT);
        editor.insert("a\nb");
        assert_eq!(editor.text(), "one a\nb");
        press(&mut editor, KeyCode::Home, CONTROL | SHIFT);
        press(&mut editor, KeyCode::Char('x'), NONE);
        assert_eq!(editor.text(), "x");
        press(&mut editor, KeyCode::Left, SHIFT);
        press(&mut editor, KeyCode::Right, NONE);
        press(&mut editor, KeyCode::Char('y'), NONE);
        assert_eq!(editor.text(), "xy", "without shift it is not selected");
    }

    #[test]
    fn a_click_sets_the_cursor_in_broken_lines_with_wide_characters() {
        // The family is one character of seven, and the heart is wide because of its second one.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let editor = Editor::new(&format!(
            "Hello wide \u{4f60}\u{597d} {family}\u{2764}\u{fe0f}x"
        ));
        let (rows, _) = draw(&editor, 12, 4);
        assert_eq!(rows[0], "Hello wide");
        assert!(rows[1].contains('x') || rows[2].contains('x'), "{rows:?}");
        for (x, y, before) in [
            (3, 0, "He"),
            // Both halves of a wide character are the same.
            (1, 1, "Hello wide "),
            (2, 1, "Hello wide "),
            (3, 1, "Hello wide \u{4f60}"),
            // Behind the end of a row, the cursor stays in it.
            (12, 0, "Hello wide"),
            (12, 3, &editor.text()),
        ] {
            let mut clicked = Editor::new(&editor.text());
            draw(&clicked, 12, 4);
            clicked.click(Position::new(x, y), false);
            clicked.insert("|");
            assert!(
                clicked.text().starts_with(&format!("{before}|")),
                "{clicked:?}"
            );
        }
        // The cursor passes what looks like one character with one key.
        let mut editor = Editor::new(&format!("{family}\u{2764}\u{fe0f}x"));
        let (_, last) = draw(&editor, 12, 4);
        assert_eq!((last.x, last.y), (6, 0));
        press(&mut editor, KeyCode::Left, NONE);
        press(&mut editor, KeyCode::Left, NONE);
        let (_, cursor) = draw(&editor, 12, 4);
        assert_eq!((cursor.x, cursor.y), (last.x - 3, last.y));
        press(&mut editor, KeyCode::Backspace, NONE);
        assert_eq!(editor.text(), "\u{2764}\u{fe0f}x");
        press(&mut editor, KeyCode::Delete, NONE);
        assert_eq!(editor.text(), "x");
    }

    #[test]
    fn up_and_down_move_through_rows_and_keep_the_column() {
        let mut editor = Editor::new("aaaa bbbb cccc\n\ndddd eeee");
        draw(&editor, 10, 9);
        press(&mut editor, KeyCode::Home, CONTROL);
        (0..7).for_each(|_| press(&mut editor, KeyCode::Right, NONE));
        let mut at = |code| {
            press(&mut editor, code, NONE);
            let (_, cursor) = draw(&editor, 10, 9);
            (cursor.x - 1, cursor.y)
        };
        assert_eq!(
            at(KeyCode::Down),
            (4, 1),
            "the second row of the first line"
        );
        assert_eq!(at(KeyCode::Down), (0, 2));
        assert_eq!(at(KeyCode::Down), (7, 3));
        assert_eq!(at(KeyCode::Down), (9, 3), "the end of the text");
        assert_eq!(at(KeyCode::Home), (0, 3));
        (0..3).for_each(|_| _ = at(KeyCode::Up));
        assert_eq!(at(KeyCode::Home), (0, 0));
        assert_eq!(at(KeyCode::End), (9, 0), "the end of the row");
        assert_eq!(at(KeyCode::End), (4, 1), "the end of the line");
    }

    #[test]
    fn the_cursor_is_visible_until_the_text_is_scrolled() {
        let text: Vec<_> = (1..=20).map(|line| format!("line {line}")).collect();
        let mut editor = Editor::new(&text.join("\n"));
        assert_eq!(draw(&editor, 20, 3).0, text[17..]);
        editor.scroll(-5);
        assert_eq!(draw(&editor, 20, 3).0, text[12..15]);
        assert_eq!(draw(&editor, 20, 3).0, text[12..15], "it stays there");
        editor.click(Position::new(1, 1), false);
        editor.click(Position::new(5, 2), true);
        editor.insert("X");
        assert_eq!(draw(&editor, 20, 3).0, ["line 13", "X 15", "line 16"]);
        editor.scroll(-50);
        assert_eq!(draw(&editor, 20, 3).0, text[..3]);
        press(&mut editor, KeyCode::Char('!'), NONE);
        assert_eq!(draw(&editor, 20, 3).0[2], "X! 15");
    }

    #[test]
    fn any_size_and_any_text_can_be_drawn() {
        for text in [
            "",
            "\n\n",
            "\ta\tb",
            "\u{4f60}\u{597d}",
            "a\u{7}b",
            "wwwwwwwwwwwww w",
        ] {
            for (width, height) in [(0, 0), (1, 1), (2, 3), (9, 0), (9, 2)] {
                let mut editor = Editor::new(text);
                for code in [KeyCode::Up, KeyCode::Home, KeyCode::Down, KeyCode::End] {
                    draw(&editor, width, height);
                    press(&mut editor, code, SHIFT);
                    editor.click(Position::new(width, height), true);
                }
                assert_eq!(editor.text(), text);
            }
        }
        let (rows, _) = draw(&Editor::new("\tab\tc"), 20, 1);
        assert_eq!(rows, ["ab  c"]);
    }
}
