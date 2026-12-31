//! Hyperlinks of the terminal, OSC 8.
//!
//! Ratatui knows nothing about them. A link is a part of the style instead: its cells have a mark
//! in place of the color of the underline, see [`theme::link_mark`]. So a link moves, wraps and
//! disappears with its text, and Ratatui finds the cells that change as always. [`LinkBackend`]
//! replaces the marks by the addresses when it writes the cells to the terminal. A link to a task
//! has a mark, too, but the terminal never hears of it. The same is true for an image. The cells of
//! its preview need a color of their own, which they also get here, see [`graphics::color`].

use crate::graphics;
use crate::previews::Source;
use crate::theme::{self, Color};
use choreographer_core::graph::TaskId;
use choreographer_core::image::Image;
use choreographer_core::text::is_unsafe;
use ratatui::backend::{Backend, ClearType, CrosstermBackend, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};
use ratatui::style::{Modifier, Style};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io::{self, Write};
use std::rc::Rc;

/// Ends a link, if there is one.
pub const END: &str = "\x1b]8;;\x1b\\";

/// Terminals ignore links that are much longer.
const MAX_LENGTH: usize = 2000;

/// Where a link leads. It is safe to write it to the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(String);

impl Address {
    /// Returns nothing if it is no address for a browser or a mail program.
    pub fn new(text: &str) -> Option<Self> {
        let mut address = String::new();
        for character in text.trim().chars().filter(|c| !is_unsafe(*c)) {
            if character.is_ascii_graphic() {
                address.push(character);
            } else {
                let mut bytes = [0; 4];
                for byte in character.encode_utf8(&mut bytes).bytes() {
                    address.push_str(&format!("%{byte:02X}"));
                }
            }
        }
        let is_allowed = ["http://", "https://", "mailto:"].iter().any(|scheme| {
            let start = address.get(..scheme.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
                && address.len() > scheme.len()
        });
        (is_allowed && address.len() <= MAX_LENGTH).then_some(Self(address))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An image that a link opens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinkedImage {
    pub source: Source,
    /// What the user calls it.
    pub name: String,
}

impl From<&Image> for LinkedImage {
    fn from(image: &Image) -> Self {
        Self {
            source: image.into(),
            name: image.name.clone(),
        }
    }
}

/// The addresses of all links that can be on the screen, by the numbers in their marks.
#[derive(Debug, Clone, Default)]
pub struct Links(Rc<RefCell<Numbered>>);

#[derive(Debug, Default)]
struct Numbered {
    addresses: HashMap<u32, Address>,
    /// The code that a button copies. These have numbers of the same kind.
    codes: HashMap<u32, Rc<str>>,
    /// The tasks that links open, also with numbers of the same kind.
    tasks: HashMap<u32, TaskId>,
    /// The images that links open, also with numbers of the same kind. An image keeps its number.
    images: HashMap<u32, Rc<LinkedImage>>,
    image_numbers: HashMap<Rc<LinkedImage>, u32>,
    last: u32,
    /// All tasks that exist, and how often this has changed.
    known: BTreeSet<TaskId>,
    changes: u64,
}

impl Numbered {
    /// A number that is free.
    fn next(&mut self) -> u32 {
        loop {
            self.last = self.last % theme::MAX_LINK + 1;
            let is_used = self.addresses.contains_key(&self.last)
                || self.codes.contains_key(&self.last)
                || self.tasks.contains_key(&self.last)
                || self.images.contains_key(&self.last);
            if !is_used {
                return self.last;
            }
        }
    }
}

impl Links {
    /// Returns the style that turns text into this link, and its number. All text with this style
    /// is the same link, also on several lines.
    pub fn add(&self, address: Address) -> (Style, u32) {
        let mut links = self.0.borrow_mut();
        let number = links.next();
        links.addresses.insert(number, address);
        (theme::link(number), number)
    }

    /// Returns the style that turns text into a button that copies this code, and its number.
    pub fn add_code(&self, code: &str) -> (Style, u32) {
        let mut links = self.0.borrow_mut();
        let number = links.next();
        links.codes.insert(number, code.into());
        (theme::mark(number), number)
    }

    /// Like [`Links::add`], for a link that opens a task. Nothing if the task does not exist.
    pub fn add_task(&self, task: TaskId) -> Option<(Style, u32)> {
        let mut links = self.0.borrow_mut();
        if !links.known.contains(&task) {
            return None;
        }
        let number = links.next();
        links.tasks.insert(number, task);
        Some((theme::link(number), number))
    }

    /// Like [`Links::add`], for a link that opens an image. It is the same one each time.
    pub fn add_image(&self, image: impl Into<LinkedImage>) -> Style {
        let image = Rc::new(image.into());
        let mut links = self.0.borrow_mut();
        if let Some(number) = links.image_numbers.get(&image) {
            return theme::link(*number);
        }
        let number = links.next();
        links.images.insert(number, image.clone());
        links.image_numbers.insert(image, number);
        theme::link(number)
    }

    /// The image that a text with this color of the underline opens.
    pub fn image(&self, underline: Color) -> Option<Rc<LinkedImage>> {
        let number = theme::link_number(underline)?;
        self.0.borrow().images.get(&number).cloned()
    }

    /// Says which tasks exist. Returns whether they are others than before, so that texts have to
    /// be formatted again.
    pub fn know_tasks(&self, tasks: impl Iterator<Item = TaskId>) -> bool {
        let tasks: BTreeSet<_> = tasks.collect();
        let mut links = self.0.borrow_mut();
        let has_changed = links.known != tasks;
        if has_changed {
            links.known = tasks;
            links.changes += 1;
        }
        has_changed
    }

    /// Another number each time when other tasks exist.
    pub fn task_changes(&self) -> u64 {
        self.0.borrow().changes
    }

    /// The task that a text with this color of the underline opens.
    pub fn task(&self, underline: Color) -> Option<TaskId> {
        let number = theme::link_number(underline)?;
        self.0.borrow().tasks.get(&number).copied()
    }

    /// The code that a text with this color of the underline copies.
    pub fn code(&self, underline: Color) -> Option<Rc<str>> {
        let number = theme::link_number(underline)?;
        self.0.borrow().codes.get(&number).cloned()
    }

    /// The link to an address that a cell or a text with this color of the underline belongs to: its
    /// number and where it leads.
    pub fn find(&self, underline: Color) -> Option<(u32, Address)> {
        let number = theme::link_number(underline)?;
        let address = self.0.borrow().addresses.get(&number)?.clone();
        Some((number, address))
    }

    /// Removes the links of a text that is about to be formatted again. If they are the newest
    /// ones, it gets the same numbers again, so that a button stays the same between two frames.
    pub fn replace(&self, numbers: &[u32]) {
        numbers.iter().for_each(|number| self.remove(*number));
        let mut links = self.0.borrow_mut();
        if let (Some(first), Some(last)) = (numbers.first(), numbers.last())
            && *last == links.last
            && first <= last
        {
            links.last = first - 1;
        }
    }

    pub fn remove(&self, number: u32) {
        let mut links = self.0.borrow_mut();
        links.addresses.remove(&number);
        links.codes.remove(&number);
        links.tasks.remove(&number);
    }
}

/// Writes to the terminal like [`CrosstermBackend`], and links as well.
pub struct LinkBackend<W: Write> {
    inner: CrosstermBackend<W>,
    links: Links,
}

impl<W: Write> LinkBackend<W> {
    pub fn new(writer: W, links: Links) -> Self {
        let inner = CrosstermBackend::new(writer);
        Self { inner, links }
    }
}

impl<W: Write> Backend for LinkBackend<W> {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let mut content = content.peekable();
        while let Some((_, _, first)) = content.peek() {
            // Cells next to each other mostly belong together, so an address is not written for
            // each of them.
            let mark = first.underline_color;
            let is_picture = graphics::is_placeholder(first.symbol());
            let is_same = |cell: &Cell| {
                cell.underline_color == mark
                    && graphics::is_placeholder(cell.symbol()) == is_picture
            };
            let mut cells = Vec::new();
            while let Some(cell) = content.next_if(|(_, _, cell)| is_same(cell)) {
                cells.push(cell);
            }
            if theme::link_number(mark).is_none() && !is_picture {
                self.inner.draw(cells.into_iter())?;
                continue;
            }
            let unmarked = cells.into_iter().map(|(x, y, cell)| {
                let mut cell = cell.clone();
                cell.underline_color = Cell::EMPTY.underline_color;
                if is_picture {
                    cell.fg = graphics::color();
                    cell.modifier = Modifier::empty();
                }
                (x, y, cell)
            });
            let cells: Vec<_> = unmarked.collect();
            let link = self.links.find(mark);
            if let Some((number, address)) = &link {
                // The terminal takes parts with the same ID for one link.
                write!(self.inner, "\x1b]8;id={number};{}\x1b\\", address.as_str())?;
            }
            self.inner
                .draw(cells.iter().map(|(x, y, cell)| (*x, *y, cell)))?;
            if link.is_some() {
                write!(self.inner, "{END}")?;
            }
        }
        Ok(())
    }

    fn append_lines(&mut self, count: u16) -> io::Result<()> {
        self.inner.append_lines(count)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        self.inner.size()
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Markdown;
    use ratatui::layout::Rect;
    use ratatui::text::Line;
    use ratatui::widgets::{Clear, Paragraph};
    use ratatui::{Terminal, TerminalOptions, Viewport};
    use unicode_segmentation::UnicodeSegmentation;

    /// What the backend wrote.
    #[derive(Clone, Default)]
    struct Output(Rc<RefCell<Vec<u8>>>);

    impl Write for Output {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    const WIDTH: u16 = 20;
    const HEIGHT: u16 = 5;

    /// A terminal that understands just enough to know the text and the link of every cell.
    struct Screen {
        terminal: Terminal<LinkBackend<Output>>,
        output: Output,
        cells: Vec<Vec<(String, String)>>,
    }

    impl Screen {
        fn new(links: &Links) -> Self {
            let output = Output::default();
            let backend = LinkBackend::new(output.clone(), links.clone());
            let viewport = Viewport::Fixed(Rect::new(0, 0, WIDTH, HEIGHT));
            let terminal = Terminal::with_options(backend, TerminalOptions { viewport }).unwrap();
            let empty = (" ".to_owned(), String::new());
            let cells = vec![vec![empty; WIDTH.into()]; HEIGHT.into()];
            Self {
                terminal,
                output,
                cells,
            }
        }

        /// Draws a frame, and returns what was written for it.
        fn draw(&mut self, render: impl FnOnce(&mut ratatui::Frame<'_>)) -> String {
            self.output.0.borrow_mut().clear();
            self.terminal.draw(render).unwrap();
            let written = String::from_utf8(self.output.0.borrow().clone()).unwrap();
            self.show(&written);
            written
        }

        fn show(&mut self, written: &str) {
            let (mut x, mut y, mut link) = (0, 0, String::new());
            let mut rest = written;
            while !rest.is_empty() {
                if let Some(command) = rest.strip_prefix("\x1b]8;") {
                    let (address, after) = command.split_once("\x1b\\").unwrap();
                    link = address.trim_start_matches(';').to_owned();
                    rest = after;
                } else if let Some(command) = rest.strip_prefix("\x1b[") {
                    let end = command.find(|c: char| c.is_ascii_alphabetic()).unwrap();
                    if &command[end..=end] == "H" {
                        let (row, column) = command[..end].split_once(';').unwrap();
                        y = row.parse::<usize>().unwrap() - 1;
                        x = column.parse::<usize>().unwrap() - 1;
                    }
                    rest = &command[end + 1..];
                } else {
                    let end = rest.find('\x1b').unwrap_or(rest.len());
                    for symbol in rest[..end].graphemes(true) {
                        assert!(!symbol.contains(char::is_control), "{symbol:?}");
                        self.cells[y][x] = (symbol.to_owned(), link.clone());
                        x += 1;
                        if Line::raw(symbol).width() == 2 {
                            self.cells[y][x] = (String::new(), link.clone());
                            x += 1;
                        }
                    }
                    rest = &rest[end..];
                }
            }
            assert_eq!(link, "", "a link stays open");
        }

        /// The text of every link on the screen, with its ID and address.
        fn links(&self) -> Vec<(String, String)> {
            let mut links: Vec<(String, String)> = Vec::new();
            for (symbol, link) in self
                .cells
                .iter()
                .flatten()
                .filter(|cell| !cell.1.is_empty())
            {
                match links.iter_mut().find(|(known, _)| known == link) {
                    Some((_, text)) => text.push_str(symbol),
                    None => links.push((link.clone(), symbol.clone())),
                }
            }
            links
        }
    }

    fn link(link: &str, text: &str) -> (String, String) {
        (link.into(), text.into())
    }

    #[test]
    fn a_link_is_written_once_for_all_its_cells() {
        let markdown = Markdown::default();
        let mut screen = Screen::new(markdown.links());
        let text = markdown.format("See [the docs](https://a.example/x) now", 20);
        let mut draw = |lines: &[Line<'static>]| {
            screen.draw(|frame| frame.render_widget(Paragraph::new(lines.to_vec()), frame.area()))
        };
        let written = draw(&text);
        let start = "\x1b]8;id=1;https://a.example/x\x1b\\";
        assert_eq!(written.matches(start).count(), 1, "{written:?}");
        assert_eq!(written.matches(END).count(), 1);
        let inside = written.split(start).nth(1).unwrap();
        let inside = inside.split(END).next().unwrap();
        assert!(inside.contains("the docs"), "{inside:?}");
        // The mark is no color of the terminal.
        assert!(!written.contains("\x1b[58"), "{written:?}");
        assert!(!draw(&text).contains("\x1b]8"), "nothing has changed");
        assert_eq!(
            screen.links(),
            [link("id=1;https://a.example/x", "the docs")]
        );
    }

    #[test]
    fn a_link_that_wraps_is_one_link() {
        let markdown = Markdown::default();
        let mut screen = Screen::new(markdown.links());
        let text = markdown.format("- a [link of several 日本 words](https://a.example)", 12);
        screen.draw(|frame| frame.render_widget(Paragraph::new(text.to_vec()), frame.area()));
        let found = screen.links();
        assert_eq!(
            found,
            [link("id=1;https://a.example", "link ofseveral日本 words")]
        );
    }

    #[test]
    fn a_link_to_a_task_is_not_written() {
        let markdown = Markdown::default();
        markdown.know_tasks([TaskId(85)].into_iter());
        let mut screen = Screen::new(markdown.links());
        let text = markdown.format("See #85", 20);
        let mark = text[0].spans[1].style.underline_color.unwrap();
        assert_eq!(markdown.links().task(mark), Some(TaskId(85)));
        let written =
            screen.draw(|frame| frame.render_widget(Paragraph::new(text.to_vec()), frame.area()));
        assert!(written.contains("#85"), "{written:?}");
        assert!(!written.contains("\x1b]8"), "{written:?}");
        assert!(!written.contains("\x1b[58"), "{written:?}");
    }

    #[test]
    fn no_old_link_stays_when_the_screen_changes() {
        let markdown = Markdown::default();
        let mut screen = Screen::new(markdown.links());
        let source = "[same](https://a.example)\n[same](https://b.example)\nsame\n日本\n\
                      [日本](https://c.example)\n\nsame\n[same](https://d.example)";
        let text = markdown.format(source, WIDTH.into());
        for top in [0, 1, 2, 1, 3, 4, 0, 7, 5, 2] {
            let lines = text[top..].to_vec();
            screen.draw(|frame| frame.render_widget(Paragraph::new(lines.clone()), frame.area()));
            // A terminal that shows only this must look the same.
            let mut fresh = Screen::new(markdown.links());
            fresh.draw(|frame| frame.render_widget(Paragraph::new(lines), frame.area()));
            assert_eq!(screen.links(), fresh.links(), "{top}");
        }
        let over = Rect::new(0, 0, 3, 2);
        screen.draw(|frame| {
            frame.render_widget(Paragraph::new(text.to_vec()), frame.area());
            frame.render_widget(Clear, over);
            frame.render_widget(Paragraph::new("sam\nsam"), over);
        });
        let first = [
            link("id=1;https://a.example", "e"),
            link("id=2;https://b.example", "e"),
        ];
        assert_eq!(screen.links()[..2], first);
        screen.draw(|frame| frame.render_widget(Paragraph::new("same\nsame"), frame.area()));
        assert_eq!(screen.links(), []);
    }

    #[test]
    fn an_address_is_safe_for_the_terminal() {
        let address = |text| Address::new(text).map(|address| address.0);
        for allowed in [
            "https://a.example/?b=c;d",
            "HTTP://a.example",
            "mailto:a@b.example",
        ] {
            assert_eq!(address(allowed).as_deref(), Some(allowed));
        }
        for forbidden in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "//a.example",
            "src/view.rs",
            "https:/a.example",
            "https://",
            "java\x1bscript:https://a.example",
            "",
            "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
        ] {
            assert_eq!(address(forbidden), None, "{forbidden:?}");
        }
        assert_eq!(
            address("https://a.example/\x1b\\\x07\u{9c}\r\n\u{202e}é b").as_deref(),
            Some("https://a.example/\\%C3%A9%20b")
        );
        assert_eq!(address(&format!("https://{}", "a".repeat(3000))), None);
    }
}
