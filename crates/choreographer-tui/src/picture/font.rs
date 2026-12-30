//! The letters in the picture of the graph, from the font that is in the program.

use tiny_skia::{Path, PathBuilder};
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use unicode_segmentation::UnicodeSegmentation;

static REGULAR: &[u8] = include_bytes!("../../fonts/IBMPlexSans-Regular.ttf");
static STRONG: &[u8] = include_bytes!("../../fonts/IBMPlexSans-SemiBold.ttf");

/// The size of the box for a character that the font does not have, in parts of the size of the
/// text: its height, its width and the thickness of its lines.
const MISSING: (f32, f32, f32) = (0.68, 0.5, 0.06);
/// The free space on both sides of this box.
const BESIDE: f32 = 0.06;

pub struct Font {
    face: Face<'static>,
}

impl Font {
    pub fn regular() -> Self {
        Self::new(REGULAR)
    }

    pub fn strong() -> Self {
        Self::new(STRONG)
    }

    fn new(data: &'static [u8]) -> Self {
        let face = Face::parse(data, 0).expect("the font is a part of the program");
        Self { face }
    }

    /// What one character that the user sees consists of. Nothing if the font lacks it.
    fn glyphs(&self, character: &str) -> Option<Vec<GlyphId>> {
        let glyphs = character.chars().map(|part| self.face.glyph_index(part));
        glyphs.collect()
    }

    fn scale(&self, size: f32) -> f32 {
        size / f32::from(self.face.units_per_em())
    }

    fn advance(&self, character: &str, size: f32) -> f32 {
        self.glyphs(character)
            .map_or((MISSING.1 + 2.0 * BESIDE) * size, |glyphs| {
                let widths = glyphs
                    .iter()
                    .map(|glyph| self.face.glyph_hor_advance(*glyph));
                let width: u16 = widths.flatten().sum();
                f32::from(width) * self.scale(size)
            })
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        let characters = text.graphemes(true);
        characters.map(|one| self.advance(one, size)).sum()
    }

    /// Where a text has to go on in the next line: at a space, or within a word that is wider than
    /// the room. Nothing if all of it fits. Measures only as much as needed.
    fn end_of_line(&self, text: &str, size: f32, room: f32) -> Option<usize> {
        let (mut width, mut space, mut was_space) = (0.0, None, false);
        for (index, one) in text.grapheme_indices(true) {
            let is_space = one.chars().all(char::is_whitespace);
            if is_space && !was_space {
                space = Some(index);
            }
            was_space = is_space;
            width += self.advance(one, size);
            if width > room && !is_space {
                // Each line has at least one character, so that this comes to an end.
                return Some(space.unwrap_or(index.max(one.len())));
            }
        }
        None
    }

    /// A text in at most so many lines. The last one is cut if not everything fits.
    pub fn wrap(&self, text: &str, size: f32, room: f32, most: usize) -> Vec<String> {
        let (mut rest, mut lines) = (text.trim(), Vec::new());
        while lines.len() + 1 < most {
            let Some(end) = self.end_of_line(rest, size, room) else {
                break;
            };
            lines.push(rest[..end].to_owned());
            rest = rest[end..].trim_start();
        }
        if !rest.is_empty() {
            lines.push(self.cut(rest, size, room));
        }
        lines
    }

    /// As much of a text as fits.
    fn cut(&self, text: &str, size: f32, room: f32) -> String {
        if self.end_of_line(text, size, room).is_none() {
            return text.into();
        }
        let mut free = room - self.advance("\u{2026}", size);
        let fitting = text.graphemes(true).take_while(|one| {
            free -= self.advance(one, size);
            free >= 0.0
        });
        let fitting: String = fitting.collect();
        format!("{}\u{2026}", fitting.trim_end())
    }

    /// The shape of a text that stands on a line. Nothing if there is nothing to see.
    pub fn shape(&self, text: &str, size: f32, (mut x, y): (f32, f32)) -> Option<Path> {
        let mut shape = Shape {
            path: PathBuilder::new(),
            scale: self.scale(size),
            x,
            y,
        };
        for character in text.graphemes(true) {
            shape.x = x;
            match self.glyphs(character) {
                Some(glyphs) => {
                    for glyph in glyphs {
                        self.face.outline_glyph(glyph, &mut shape);
                        let width = self.face.glyph_hor_advance(glyph).unwrap_or(0);
                        shape.x += f32::from(width) * shape.scale;
                    }
                }
                None => shape.missing(size),
            }
            x += self.advance(character, size);
        }
        shape.path.finish()
    }
}

struct Shape {
    path: PathBuilder,
    scale: f32,
    /// Where the letter begins.
    x: f32,
    y: f32,
}

impl Shape {
    fn place(&self, x: f32, y: f32) -> (f32, f32) {
        // The font counts upwards.
        (self.x + x * self.scale, self.y - y * self.scale)
    }

    /// An empty box. The inner lines go the other way round, so that they cut out its middle.
    fn missing(&mut self, size: f32) {
        let (height, width, line) = (MISSING.0 * size, MISSING.1 * size, MISSING.2 * size);
        let (left, right) = (self.x + BESIDE * size, self.x + BESIDE * size + width);
        let (top, bottom) = (self.y - height, self.y);
        self.path.move_to(left, top);
        self.path.line_to(right, top);
        self.path.line_to(right, bottom);
        self.path.line_to(left, bottom);
        self.path.close();
        self.path.move_to(left + line, top + line);
        self.path.line_to(left + line, bottom - line);
        self.path.line_to(right - line, bottom - line);
        self.path.line_to(right - line, top + line);
        self.path.close();
    }
}

impl OutlineBuilder for Shape {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.place(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.place(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.place(x1, y1), self.place(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2)) = (self.place(x1, y1), self.place(x2, y2));
        let (x, y) = self.place(x, y);
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_cut_and_unknown_characters_get_a_box() {
        let font = Font::regular();
        let whole = "Draw the graph";
        assert_eq!(font.cut(whole, 20.0, 1000.0), whole);
        let short = font.cut(whole, 20.0, 90.0);
        assert!(short.ends_with('\u{2026}') && short.len() < whole.len());
        assert!(font.width(&short, 20.0) <= 90.0);
        let missing = (MISSING.1 + 2.0 * BESIDE) * 20.0;
        // Several characters of Unicode can be one for the user.
        for text in ["\u{65e5}", "\u{1f468}\u{200d}\u{1f469}"] {
            assert_eq!(font.width(text, 20.0), missing);
            assert!(font.shape(text, 20.0, (0.0, 20.0)).is_some());
        }
        assert!(font.shape(" ", 20.0, (0.0, 20.0)).is_none());
    }

    #[test]
    fn texts_wrap_at_spaces_and_only_the_last_line_is_cut() {
        let font = Font::regular();
        let wide = |text: &str| font.width(text, 20.0) + 0.1;
        let wrap = |text: &str, room, most| font.wrap(text, 20.0, room, most);
        assert_eq!(
            wrap("Draw the graph", wide("Draw the"), 3),
            ["Draw the", "graph"]
        );
        let lines = wrap("Draw the graph again and again", wide("Draw the"), 2);
        assert_eq!(lines[0], "Draw the");
        assert!(lines.len() == 2 && lines[1].ends_with('\u{2026}'));
        assert_eq!(wrap("a mmmmm", wide("mmm"), 9), ["a", "mmm", "mm"]);
        let chinese = "\u{4efb}\u{52a1}\u{56fe}\u{8868}\u{6587}";
        let lines = wrap(chinese, wide("\u{4efb}\u{52a1}"), 9);
        assert_eq!(lines, ["\u{4efb}\u{52a1}", "\u{56fe}\u{8868}", "\u{6587}"]);
        // Without any room, each line still has a character.
        assert_eq!(wrap("abc", 0.0, 3).len(), 3);
        assert!(wrap(" ", 9.0, 3).is_empty());
    }
}
