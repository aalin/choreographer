//! Pictures in the terminal, with the graphics protocol of kitty.
//!
//! A picture is shown by placeholders, which are normal text. Each cell has the character
//! U+10EEEE, and marks above it that say which part of which picture it is. So a picture scrolls
//! and disappears with the text around it. See "Unicode placeholders" in
//! <https://sw.kovidgoyal.net/kitty/graphics-protocol/>.
//!
//! The number of a picture for the terminal has 32 bits. The lower 24 are the color of the text and
//! the same for everything that this process shows, see [`color`]. The highest 8 are a mark in the
//! cell. So nothing that changes the colors of a cell can lead to another picture, and the color of
//! the underline, which the protocol could use as well, stays free for links.

use crate::links::END;
use crate::notify::base64;
use crate::theme::{self, Color};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

const PLACEHOLDER: char = '\u{10eeee}';

/// Asks whether the terminal knows placeholders, in two ways. Nothing is stored or shown.
///
/// The first one is the query for features, which only new versions of kitty know. The second one
/// is a placement that all of them refuse because of the placeholders: with a parent, there can be
/// none. The error says so. A terminal without placeholders only misses the picture.
pub const QUERY: &str = "\x1b_Ga=q,i=1,e=T,U=1\x1b\\\x1b_Ga=p,U=1,i=1,P=1,Q=1\x1b\\";
/// What is in the error for the second one, in kitty, Ghostty and Rex.
const REFUSED: &str = "virtual placement cannot refer to a parent";

/// The protocol wants the data in parts of at most this size.
const PART: usize = 4096;
/// So much of a large picture is sent at once, in parts. Keys are handled before the next piece.
const PIECE: usize = 32 * PART;

/// The numbers for the picture of the graph. The next one is sent while the one before is visible.
pub const GRAPH: [u8; 2] = [1, 2];
/// The previews have all numbers from here.
pub const FIRST_PREVIEW: u8 = 3;
/// Ends a picture of which only some parts were sent. Otherwise Ghostty takes the next picture for
/// the rest of it.
const CUT_OFF: &str = "\x1b_Gq=2,m=0;\x1b\\";

/// The marks for the numbers from 0 to 255, as ranges. From `rowcolumn-diacritics.txt` of kitty.
const MARKS: [(char, char); 75] = [
    ('\u{305}', '\u{305}'),
    ('\u{30d}', '\u{30e}'),
    ('\u{310}', '\u{310}'),
    ('\u{312}', '\u{312}'),
    ('\u{33d}', '\u{33f}'),
    ('\u{346}', '\u{346}'),
    ('\u{34a}', '\u{34c}'),
    ('\u{350}', '\u{352}'),
    ('\u{357}', '\u{357}'),
    ('\u{35b}', '\u{35b}'),
    ('\u{363}', '\u{36f}'),
    ('\u{483}', '\u{487}'),
    ('\u{592}', '\u{595}'),
    ('\u{597}', '\u{599}'),
    ('\u{59c}', '\u{5a1}'),
    ('\u{5a8}', '\u{5a9}'),
    ('\u{5ab}', '\u{5ac}'),
    ('\u{5af}', '\u{5af}'),
    ('\u{5c4}', '\u{5c4}'),
    ('\u{610}', '\u{617}'),
    ('\u{657}', '\u{65b}'),
    ('\u{65d}', '\u{65e}'),
    ('\u{6d6}', '\u{6dc}'),
    ('\u{6df}', '\u{6e2}'),
    ('\u{6e4}', '\u{6e4}'),
    ('\u{6e7}', '\u{6e8}'),
    ('\u{6eb}', '\u{6ec}'),
    ('\u{730}', '\u{730}'),
    ('\u{732}', '\u{733}'),
    ('\u{735}', '\u{736}'),
    ('\u{73a}', '\u{73a}'),
    ('\u{73d}', '\u{73d}'),
    ('\u{73f}', '\u{741}'),
    ('\u{743}', '\u{743}'),
    ('\u{745}', '\u{745}'),
    ('\u{747}', '\u{747}'),
    ('\u{749}', '\u{74a}'),
    ('\u{7eb}', '\u{7f1}'),
    ('\u{7f3}', '\u{7f3}'),
    ('\u{816}', '\u{819}'),
    ('\u{81b}', '\u{823}'),
    ('\u{825}', '\u{827}'),
    ('\u{829}', '\u{82d}'),
    ('\u{951}', '\u{951}'),
    ('\u{953}', '\u{954}'),
    ('\u{f82}', '\u{f83}'),
    ('\u{f86}', '\u{f87}'),
    ('\u{135d}', '\u{135f}'),
    ('\u{17dd}', '\u{17dd}'),
    ('\u{193a}', '\u{193a}'),
    ('\u{1a17}', '\u{1a17}'),
    ('\u{1a75}', '\u{1a7c}'),
    ('\u{1b6b}', '\u{1b6b}'),
    ('\u{1b6d}', '\u{1b73}'),
    ('\u{1cd0}', '\u{1cd2}'),
    ('\u{1cda}', '\u{1cdb}'),
    ('\u{1ce0}', '\u{1ce0}'),
    ('\u{1dc0}', '\u{1dc1}'),
    ('\u{1dc3}', '\u{1dc9}'),
    ('\u{1dcb}', '\u{1dcc}'),
    ('\u{1dd1}', '\u{1de6}'),
    ('\u{1dfe}', '\u{1dfe}'),
    ('\u{20d0}', '\u{20d1}'),
    ('\u{20d4}', '\u{20d7}'),
    ('\u{20db}', '\u{20dc}'),
    ('\u{20e1}', '\u{20e1}'),
    ('\u{20e7}', '\u{20e7}'),
    ('\u{20e9}', '\u{20e9}'),
    ('\u{20f0}', '\u{20f0}'),
    ('\u{2cef}', '\u{2cf1}'),
    ('\u{2de0}', '\u{2dff}'),
    ('\u{a66f}', '\u{a66f}'),
    ('\u{a67c}', '\u{a67d}'),
    ('\u{a6f0}', '\u{a6f1}'),
    ('\u{a8e0}', '\u{a8e5}'),
];

fn mark(number: u8) -> char {
    let mut marks = MARKS.iter().flat_map(|(first, last)| *first..=*last);
    marks.nth(number.into()).expect("there are 256 marks")
}

/// Shows a part of a picture in one cell.
pub fn placeholder(number: u8, row: u16, column: u16) -> String {
    let place = |place: u16| mark(place.try_into().unwrap_or(u8::MAX));
    [PLACEHOLDER, place(row), place(column), mark(number)]
        .iter()
        .collect()
}

pub fn is_placeholder(symbol: &str) -> bool {
    symbol.starts_with(PLACEHOLDER)
}

/// The lower part of the numbers of all pictures. Programs in the same terminal share them, so
/// each process has its own.
fn base() -> u32 {
    let mixed = std::process::id().wrapping_mul(0x9e37_79b1) >> 8;
    mixed.max(1)
}

/// The color that the text of every placeholder needs.
pub fn color() -> Color {
    theme::picture(base())
}

fn id(number: u8) -> u32 {
    u32::from(number) << 24 | base()
}

/// A picture that is scaled already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel.
    pub rgba: Vec<u8>,
}

/// Gives a picture to the terminal, which shows nothing until there are placeholders.
pub fn send(number: u8, pixels: &Pixels, columns: u16, rows: u16) -> String {
    let size = (pixels.width, pixels.height);
    let data = base64(&pixels.rgba);
    parts(number, &data, size, (columns, rows), "").concat()
}

/// The data of a picture for [`pieces`], compressed because it is large. Fast matters more here
/// than small.
pub fn compress(pixels: &Pixels) -> Option<String> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&pixels.rgba).ok()?;
    Some(base64(&encoder.finish().ok()?))
}

/// The same as [`send`] for a large picture. Until all pieces are sent, in this order, the terminal
/// must not get another command about pictures.
pub fn pieces(number: u8, data: &str, size: (u32, u32), columns: u16, rows: u16) -> Vec<String> {
    let parts = parts(number, data, size, (columns, rows), "o=z,");
    let pieces = parts.chunks(PIECE / PART);
    pieces.map(<[String]>::concat).collect()
}

fn parts(
    number: u8,
    data: &str,
    (width, height): (u32, u32),
    (columns, rows): (u16, u16),
    compression: &str,
) -> Vec<String> {
    let mut parts = data.as_bytes().chunks(PART).peekable();
    let id = id(number);
    // `q=2` keeps the terminal from answering, because the answer would arrive like keys.
    let mut keys =
        format!("a=T,U=1,i={id},f=32,{compression}s={width},v={height},c={columns},r={rows},q=2,");
    let mut texts = Vec::new();
    while let Some(part) = parts.next() {
        let goes_on = u8::from(parts.peek().is_some());
        let mut text = format!("\x1b_G{keys}m={goes_on};");
        text.extend(part.iter().map(|byte| char::from(*byte)));
        text.push_str("\x1b\\");
        texts.push(text);
        keys = "q=2,".into();
    }
    texts
}

/// Removes a picture from the terminal, with its data.
pub fn remove(number: u8) -> String {
    format!("\x1b_Ga=d,d=I,i={},q=2\x1b\\", id(number))
}

/// The highest number that a picture has had, and whether one is on its way. A crash can happen anywhere, so what removes all
/// pictures must not need a lock.
#[derive(Debug, Clone, Default)]
pub struct Used {
    highest: Arc<AtomicU8>,
    is_sending: Arc<AtomicBool>,
}

impl Used {
    pub fn add(&self, number: u8) {
        self.highest.fetch_max(number, Ordering::Relaxed);
    }

    /// Only some pieces of a picture are sent.
    pub fn set_sending(&self, is_sending: bool) {
        self.is_sending.store(is_sending, Ordering::Relaxed);
    }

    /// Removes everything that was ever sent. Empty if this was nothing.
    pub fn end(&self) -> String {
        let numbers = 1..=self.highest.load(Ordering::Relaxed);
        let removed: String = numbers.map(remove).collect();
        let cut_off = match self.is_sending.load(Ordering::Relaxed) {
            true => CUT_OFF,
            false => "",
        };
        match removed.is_empty() {
            true => removed,
            // Ends a sequence that was cut off, which would swallow the first command.
            false => format!("{END}{cut_off}{removed}"),
        }
    }
}

/// What the terminal has answered to [`QUERY`], without the start and the end.
pub fn knows_placeholders(answer: &str) -> bool {
    let (keys, message) = answer.split_once(';').unwrap_or((answer, ""));
    let has = |wanted: &str| keys.split(',').any(|key| key == wanted);
    message.contains(REFUSED) || (message == "OK" && has("e=T") && has("U=1"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Span;

    #[test]
    fn a_picture_is_sent_in_parts_and_removed_at_the_end() {
        let used = Used::default();
        assert_eq!(used.end(), "", "other terminals never get a command");
        let pixels = Pixels {
            width: 40,
            height: 30,
            rgba: vec![7; 40 * 30 * 4],
        };
        used.add(2);
        let sent = send(2, &pixels, 5, 2);
        let parts: Vec<_> = sent.split_terminator("\x1b\\").collect();
        let id = 2 << 24 | base();
        let start = format!("\x1b_Ga=T,U=1,i={id},f=32,s=40,v=30,c=5,r=2,q=2,m=1;");
        assert!(parts[0].starts_with(&start), "{}", parts[0]);
        assert_eq!(parts.len(), 2);
        assert!(parts[1].starts_with("\x1b_Gq=2,m=0;"));
        let data = parts.iter().map(|part| part.split_once(';').unwrap().1);
        let data: Vec<_> = data.collect();
        assert_eq!(data[0].len(), PART);
        assert_eq!(data.concat(), base64(&pixels.rgba));
        assert!(
            used.end()
                .contains(&format!("\x1b_Ga=d,d=I,i={id},q=2\x1b\\"))
        );
    }

    #[test]
    fn a_placeholder_is_one_cell_for_every_picture() {
        let count = MARKS.iter().map(|(first, last)| (*first..=*last).count());
        assert_eq!(count.sum::<usize>(), 256);
        for number in [1, 2, 255] {
            let symbol = placeholder(number, 7, 29);
            assert_eq!(Span::raw(&symbol).width(), 1);
            assert_eq!(Span::raw(&symbol).styled_graphemes(color()).count(), 1);
            assert_eq!(symbol.chars().count(), 4);
        }
        assert_eq!(placeholder(2, 0, 1), "\u{10eeee}\u{305}\u{30d}\u{30e}");
    }
}
