//! Draws the graph into pixels. This knows nothing of the terminal or the plan: a [`Scene`] has
//! everything that is visible, so that two equal ones have the same picture.

use super::font::Font;
use super::part::READABLE;
use crate::graphics::Pixels;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

/// The thickness of lines and borders, and what stands out, in parts of the width of a cell.
const LINE: f32 = 0.13;
const LINE_SELECTED: f32 = 0.24;
const BORDER: f32 = 0.13;
const BORDER_SELECTED: f32 = 0.28;
/// How round the corners of boxes and lines are, in parts of the height of a cell.
const BOX_CORNER: f32 = 0.4;
const LINE_CORNER: f32 = 0.9;
/// The length of an arrow and half of its height, in parts of the width of a cell.
const ARROW: (f32, f32) = (1.1, 0.55);
/// The size of the texts in large boxes, in parts of the height of a cell. The title is as large
/// as the text of a terminal usually is, and never larger.
const HEADING: f32 = 0.64;
const TITLE: f32 = 0.72;
const MILESTONE: f32 = 0.6;
/// Their lines, in parts of the height of a cell: from the upper edge to the first one and from
/// the state to the title, between two lines of the same text, and below the last one.
const FIRST: f32 = 0.98;
const NEXT: f32 = 0.84;
const BELOW: f32 = 0.48;
/// The free space beside a text, in parts of the width of a cell.
const BESIDE: f32 = 1.2;
/// The number in the smallest boxes, in parts of their height.
const NUMBER: f32 = 0.72;
/// The text in small boxes is at most so large, in parts of their height.
const SMALL: f32 = 0.64;
/// Between two lines of a title in a small box and beside its texts, in parts of their size.
const SMALL_NEXT: f32 = 1.2;
const SMALL_BESIDE: f32 = 0.45;
/// Nobody can read a title that is smaller than this, in parts of the height of a cell of the
/// terminal and in pixels. Such boxes have only the number.
const LEAST: (f32, f32) = (0.25, 7.5);
/// The least room for the beginning of a title or a milestone, in parts of its size: about five letters.
const LEAST_ROOM: f32 = 2.5;
/// The height of the digits, in parts of the size of the text.
const DIGIT: f32 = 0.7;
/// The colored strip of a small box, in parts of the width of a cell.
const STRIP: f32 = 2.0;
/// No line is thinner than this, in pixels.
const THINNEST: f32 = 1.0;
/// How far the handles of a curve go for a quarter of a circle.
const ROUND: f32 = 0.5523;

pub type Rgb = [u8; 3];

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// In pixels: the left and upper edge, the width and the height.
    pub place: [f32; 4],
    /// The number, with a sign if a proposal is about the task.
    pub number: String,
    /// The number and the state.
    pub heading: String,
    pub title: String,
    /// The name of its milestone. Only large boxes have it.
    pub milestone: Option<String>,
    /// The color of the state.
    pub color: Rgb,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    pub corners: Vec<(f32, f32)>,
    /// It ends with an arrow.
    pub arrives: bool,
    /// It belongs to the selected task.
    pub is_related: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub card: Rgb,
    pub selected: Rgb,
    pub text: Rgb,
    /// For what matters less than the state and the title.
    pub quiet: Rgb,
    pub line: Rgb,
    pub related: Rgb,
}

/// Everything that is visible in the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    /// The size of a cell of the arrangement.
    pub unit: (f32, f32),
    /// The size of a cell of the terminal. Texts do not grow beyond it.
    pub cell: (f32, f32),
    /// The boxes have the state and the title below each other.
    pub is_large: bool,
    pub cards: Vec<Card>,
    pub ways: Vec<Way>,
    pub colors: Colors,
}

fn paint([red, green, blue]: Rgb) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    paint
}

impl Scene {
    /// What is free is transparent, so that the background of the pane is visible there. Nothing
    /// if there is not enough memory.
    pub fn draw(&self) -> Option<Pixels> {
        let mut canvas = Canvas {
            pixels: Pixmap::new(self.width, self.height)?,
            fonts: Fonts::new(),
        };
        // What belongs to the selected task is above the others.
        for is_related in [false, true] {
            let ways = self.ways.iter().filter(|way| way.is_related == is_related);
            ways.for_each(|way| self.draw_way(&mut canvas, way));
        }
        for card in &self.cards {
            match self.is_large {
                true => self.draw_large(&mut canvas, card),
                false => self.draw_small(&mut canvas, card),
            }
        }
        Some(Pixels {
            width: self.width,
            height: self.height,
            rgba: canvas.pixels.take_demultiplied(),
        })
    }

    fn draw_way(&self, canvas: &mut Canvas, way: &Way) {
        let (color, line) = match way.is_related {
            true => (self.colors.related, LINE_SELECTED),
            false => (self.colors.line, LINE),
        };
        let mut corners = way.corners.clone();
        if let Some(end) = corners.last_mut().filter(|_| way.arrives) {
            let (x, y) = *end;
            let (length, half) = (ARROW.0 * self.unit.0, ARROW.1 * self.unit.0);
            let mut arrow = PathBuilder::new();
            arrow.move_to(x, y);
            arrow.line_to(x - length, y - half);
            arrow.line_to(x - length, y + half);
            arrow.close();
            canvas.fill(arrow.finish(), color);
            // The line would be visible beside the tip.
            end.0 -= length * 0.8;
        }
        canvas.stroke(
            rounded(&corners, LINE_CORNER * self.unit.1),
            color,
            line * self.unit.0,
        );
    }

    fn draw_box(&self, canvas: &mut Canvas, card: &Card) -> f32 {
        let corner = BOX_CORNER * self.unit.1;
        let (inside, border) = match card.is_selected {
            true => (self.colors.selected, BORDER_SELECTED),
            false => (self.colors.card, BORDER),
        };
        canvas.fill(rounded_box(card.place, corner), inside);
        canvas.stroke(
            rounded_box(card.place, corner),
            card.color,
            border * self.unit.0,
        );
        corner
    }

    fn draw_large(&self, canvas: &mut Canvas, card: &Card) {
        self.draw_box(canvas, card);
        let [left, top, ..] = card.place;
        let (beside, row) = (BESIDE * self.text_unit().0, self.text_unit().1);
        let texts = self.large_texts(&canvas.fonts, card);
        if let Some((text, (x, y))) = texts.milestone {
            let place = (left + x, top + y);
            canvas.write(&text, false, MILESTONE * row, place, self.colors.quiet);
        }
        let mut line = top + FIRST * row;
        for text in texts.heading {
            let place = (left + beside, line);
            canvas.write(&text, true, HEADING * row, place, card.color);
            line += NEXT * row;
        }
        line += (FIRST - NEXT) * row;
        for text in texts.title {
            let place = (left + beside, line);
            canvas.write(
                &text,
                card.is_selected,
                TITLE * row,
                place,
                self.colors.text,
            );
            line += NEXT * row;
        }
    }

    /// The size of a cell for texts, which stop growing at the size of the terminal.
    fn text_unit(&self) -> (f32, f32) {
        (self.unit.0.min(self.cell.0), self.unit.1.min(self.cell.1))
    }

    /// The texts of a large box. The state has more than one line only if the title is complete.
    /// The milestone has the last line, or the end of the first one if there are only two.
    fn large_texts(&self, fonts: &Fonts, card: &Card) -> LargeTexts {
        let [.., width, height] = card.place;
        let (column, row) = self.text_unit();
        let room = width - 2.0 * BESIDE * column;
        // Beside the first line of each text.
        let more = (height / row - 2.0 * FIRST - BELOW) / NEXT;
        let more = more.max(0.0) as usize;
        let has_own_line = card.milestone.is_some() && more > 0;
        let more = more - usize::from(has_own_line);
        let title = fonts
            .of(card.is_selected)
            .wrap(&card.title, TITLE * row, room, 1 + more);
        let left = more + 1 - title.len().max(1);
        let heading = fonts
            .strong
            .wrap(&card.heading, HEADING * row, room, 1 + left);
        let milestone = card.milestone.as_ref().and_then(|name| {
            let (font, size) = (&fonts.regular, MILESTONE * row);
            if has_own_line {
                let text = font.wrap(name, size, room, 1).pop()?;
                return Some((text, (BESIDE * column, height - BELOW * row)));
            }
            let state = heading.first().map_or(0.0, |state| {
                fonts.strong.width(state, HEADING * row) + BESIDE * column
            });
            if room - state < LEAST_ROOM * size {
                return None;
            }
            let text = font.wrap(name, size, room - state, 1).pop()?;
            let start = width - BESIDE * column - font.width(&text, size);
            Some((text, (start, FIRST * row)))
        });
        LargeTexts {
            heading,
            title,
            milestone,
        }
    }

    fn draw_small(&self, canvas: &mut Canvas, card: &Card) {
        let corner = self.draw_box(canvas, card);
        let [left, top, width, height] = card.place;
        let strip = STRIP * self.unit.0;
        canvas.fill(half_round([left, top, strip, height], corner), card.color);
        let middle = top + height / 2.0;
        if let Some(texts) = self.small_texts(&canvas.fonts, card) {
            let size = texts.size;
            let line = middle + DIGIT * size / 2.0;
            let start = left + strip + SMALL_BESIDE * size;
            canvas.write(&card.number, true, size, (start, line), card.color);
            // The lines of the title are in the middle together.
            let next = SMALL_NEXT * size;
            let mut line = line - (texts.title.len() as f32 - 1.0) * next / 2.0;
            for text in texts.title {
                let place = (left + texts.beside, line);
                canvas.write(&text, card.is_selected, size, place, self.colors.text);
                line += next;
            }
            return;
        }
        let font = &canvas.fonts.strong;
        let room = width - strip;
        let size = NUMBER * height;
        // Long numbers have to fit as well.
        let size = size.min(size * 0.9 * room / font.width(&card.number, size).max(1.0));
        let start = left + strip + (room - font.width(&card.number, size)) / 2.0;
        let place = (start, middle + DIGIT * size / 2.0);
        canvas.write(&card.number, true, size, place, card.color);
    }

    /// The texts of a small box. Nothing if it has only the number, because the title would be too
    /// small or have too little room.
    fn small_texts(&self, fonts: &Fonts, card: &Card) -> Option<SmallTexts> {
        let [.., width, height] = card.place;
        // The same size as in the smallest of the large boxes, as long as the box is high enough.
        let size = (TITLE * READABLE as f32 * self.cell.1).min(SMALL * height);
        if size < (LEAST.0 * self.cell.1).max(LEAST.1) {
            return None;
        }
        let number = fonts.strong.width(&card.number, size);
        let beside = STRIP * self.unit.0 + number + 2.0 * SMALL_BESIDE * size;
        let room = width - beside - SMALL_BESIDE * size;
        if room < LEAST_ROOM * size {
            return None;
        }
        let lines = (height / (SMALL_NEXT * size)).clamp(1.0, 2.0) as usize;
        let title = fonts
            .of(card.is_selected)
            .wrap(&card.title, size, room, lines);
        Some(SmallTexts {
            size,
            beside,
            title,
        })
    }
}

/// The lines of the state and of the title in a large box.
struct LargeTexts {
    heading: Vec<String>,
    title: Vec<String>,
    /// With its place, from the left and upper edge of the box.
    milestone: Option<(String, (f32, f32))>,
}

/// The number and the title in a small box.
struct SmallTexts {
    size: f32,
    /// From the left edge of the box to the title.
    beside: f32,
    title: Vec<String>,
}

struct Canvas {
    pixels: Pixmap,
    fonts: Fonts,
}

struct Fonts {
    regular: Font,
    strong: Font,
}

impl Fonts {
    fn new() -> Self {
        Self {
            regular: Font::regular(),
            strong: Font::strong(),
        }
    }

    fn of(&self, is_strong: bool) -> &Font {
        match is_strong {
            true => &self.strong,
            false => &self.regular,
        }
    }
}

impl Canvas {
    fn write(&mut self, text: &str, is_strong: bool, size: f32, place: (f32, f32), color: Rgb) {
        let shape = self.fonts.of(is_strong).shape(text, size, place);
        self.fill(shape, color);
    }

    fn fill(&mut self, path: Option<Path>, color: Rgb) {
        if let Some(path) = path {
            let transform = Transform::identity();
            self.pixels
                .fill_path(&path, &paint(color), FillRule::Winding, transform, None);
        }
    }

    fn stroke(&mut self, path: Option<Path>, color: Rgb, width: f32) {
        let stroke = Stroke {
            width: width.max(THINNEST),
            line_cap: LineCap::Butt,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        if let Some(path) = path {
            let transform = Transform::identity();
            self.pixels
                .stroke_path(&path, &paint(color), &stroke, transform, None);
        }
    }
}

/// A line whose corners are rounded as far as its parts are long enough.
fn rounded(corners: &[(f32, f32)], radius: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    let (first, last) = (corners.first()?, corners.last()?);
    path.move_to(first.0, first.1);
    for corner in corners.windows(3) {
        let [before, at, after] = [corner[0], corner[1], corner[2]];
        // Two corners share the part between them.
        let toward = |other: (f32, f32)| {
            let (x, y) = (other.0 - at.0, other.1 - at.1);
            let length = x.hypot(y).max(f32::EPSILON);
            (x / length, y / length, length / 2.0)
        };
        let ((x1, y1, one), (x2, y2, two)) = (toward(before), toward(after));
        let radius = radius.min(one).min(two);
        path.line_to(at.0 + x1 * radius, at.1 + y1 * radius);
        path.quad_to(at.0, at.1, at.0 + x2 * radius, at.1 + y2 * radius);
    }
    path.line_to(last.0, last.1);
    path.finish()
}

fn rounded_box([left, top, width, height]: [f32; 4], corner: f32) -> Option<Path> {
    let (right, bottom) = (left + width, top + height);
    let corner = corner.min(width / 2.0).min(height / 2.0);
    let handle = corner * (1.0 - ROUND);
    let mut path = PathBuilder::new();
    path.move_to(left + corner, top);
    path.line_to(right - corner, top);
    path.cubic_to(
        right - handle,
        top,
        right,
        top + handle,
        right,
        top + corner,
    );
    path.line_to(right, bottom - corner);
    path.cubic_to(
        right,
        bottom - handle,
        right - handle,
        bottom,
        right - corner,
        bottom,
    );
    path.line_to(left + corner, bottom);
    path.cubic_to(
        left + handle,
        bottom,
        left,
        bottom - handle,
        left,
        bottom - corner,
    );
    path.line_to(left, top + corner);
    path.cubic_to(left, top + handle, left + handle, top, left + corner, top);
    path.close();
    path.finish()
}

/// The left end of a rounded box.
fn half_round([left, top, width, height]: [f32; 4], corner: f32) -> Option<Path> {
    let (right, bottom) = (left + width, top + height);
    let corner = corner.min(width).min(height / 2.0);
    let handle = corner * (1.0 - ROUND);
    if corner <= 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(
            left, top, width, height,
        )?));
    }
    let mut path = PathBuilder::new();
    path.move_to(right, top);
    path.line_to(right, bottom);
    path.line_to(left + corner, bottom);
    path.cubic_to(
        left + handle,
        bottom,
        left,
        bottom - handle,
        left,
        bottom - corner,
    );
    path.line_to(left, top + corner);
    path.cubic_to(left, top + handle, left + handle, top, left + corner, top);
    path.close();
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::layout::{BOX_HEIGHT, BOX_WIDTH};

    const TEXT: &str = "Highlight syntax in the review of the work and in the changes so far";

    fn scene(scale: f32, is_large: bool) -> Scene {
        let cell = (23.0, 58.0);
        let unit = (cell.0 * scale, cell.1 * scale);
        let card = Card {
            place: [
                0.0,
                0.0,
                (BOX_WIDTH as f32 - 0.6) * unit.0,
                (BOX_HEIGHT as f32 - 0.5) * unit.1,
            ],
            number: "27".into(),
            heading: format!("27  on hold: {}", "Starts after #190. ".repeat(20)),
            title: TEXT.into(),
            milestone: None,
            color: [0; 3],
            is_selected: false,
        };
        Scene {
            width: 1,
            height: 1,
            unit,
            cell,
            is_large,
            cards: vec![card],
            ways: Vec::new(),
            colors: Colors {
                card: [0; 3],
                selected: [0; 3],
                text: [0; 3],
                quiet: [0; 3],
                line: [0; 3],
                related: [0; 3],
            },
        }
    }

    #[test]
    fn larger_boxes_have_more_text_of_the_same_size() {
        let (fonts, normal, closest) = (Fonts::new(), scene(1.0, true), scene(2.0, true));
        assert_eq!(normal.text_unit(), closest.text_unit());
        let texts = |scene: &Scene| {
            let texts = scene.large_texts(&fonts, &scene.cards[0]);
            (texts.heading, texts.title)
        };
        let (heading, title) = texts(&normal);
        assert_eq!((heading.len(), title.len()), (1, 1));
        assert!(title[0].ends_with('\u{2026}'));
        let (heading, title) = texts(&closest);
        assert_eq!(title.join(" "), TEXT);
        assert!(heading.len() > 1 && heading.last().unwrap().ends_with('\u{2026}'));
        // The title comes before the reason of the state.
        let between = scene(1.5, true);
        let (heading, title) = texts(&between);
        assert_eq!((heading.len(), title.join(" ").as_str()), (1, TEXT));
    }

    #[test]
    fn a_milestone_is_beside_the_state_or_has_the_last_line() {
        let fonts = Fonts::new();
        let texts = |scale, heading: &str| {
            let mut scene = scene(scale, true);
            scene.cards[0].heading = heading.into();
            scene.cards[0].milestone = Some("Milestones in the graph of the terminal".into());
            let texts = scene.large_texts(&fonts, &scene.cards[0]);
            (scene, texts)
        };
        let (scene, beside) = texts(1.0, "27  working");
        let (column, row) = scene.text_unit();
        let (name, (start, line)) = beside.milestone.unwrap();
        assert_eq!(
            (beside.heading[0].as_str(), line),
            ("27  working", FIRST * row)
        );
        assert!(name.starts_with("Mile") && name.ends_with('\u{2026}'));
        let state = fonts.strong.width(&beside.heading[0], HEADING * row);
        assert!(start >= (2.0 * BESIDE * column + state) - 0.1);

        let long = "Starts after #190. ".repeat(20);
        let (_, full) = texts(1.0, &long);
        assert!(full.milestone.is_none() && full.heading[0].ends_with('\u{2026}'));

        let (scene, below) = texts(2.0, &long);
        let (name, (start, line)) = below.milestone.unwrap();
        assert_eq!(name, "Milestones in the graph of the terminal");
        assert_eq!(start, BESIDE * column);
        let lines = (below.heading.len() + below.title.len() - 2) as f32;
        let before = (2.0 * FIRST + lines * NEXT) * row;
        assert!(line >= before + NEXT * row - 0.1 && line < scene.cards[0].place[3]);
    }

    #[test]
    fn small_boxes_have_the_beginning_of_the_title_and_the_smallest_only_the_number() {
        let fonts = Fonts::new();
        let texts = |scale| {
            let scene = scene(scale, false);
            scene.small_texts(&fonts, &scene.cards[0])
        };
        let (high, low) = (texts(0.64).unwrap(), texts(0.3).unwrap());
        assert_eq!((high.title.len(), low.title.len()), (2, 1));
        assert!(low.title[0].starts_with("Highlight"));
        // As large as in the smallest of the large boxes.
        let large = TITLE * scene(READABLE as f32, true).text_unit().1;
        assert!((high.size - large).abs() < 0.01 && (low.size - large).abs() < 0.01);
        assert!(texts(0.1).is_none());
    }
}
