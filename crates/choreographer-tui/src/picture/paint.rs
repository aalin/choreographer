//! Draws the graph into pixels. This knows nothing of the terminal or the plan: a [`Scene`] has
//! everything that is visible, so that two equal ones have the same picture.

use super::font::Font;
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
/// Texts in large boxes: the size and the place below the upper edge, in parts of the height of
/// a cell. The title is as large as the text of a terminal usually is.
const HEADING: (f32, f32) = (0.64, 0.98);
const TITLE: (f32, f32) = (0.72, 1.96);
/// The free space beside a text, in parts of the width of a cell.
const BESIDE: f32 = 1.2;
/// The number in a small box, in parts of its height.
const NUMBER: f32 = 0.72;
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
    pub has_titles: bool,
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
            regular: Font::regular(),
            strong: Font::strong(),
        };
        // What belongs to the selected task is above the others.
        for is_related in [false, true] {
            let ways = self.ways.iter().filter(|way| way.is_related == is_related);
            ways.for_each(|way| self.draw_way(&mut canvas, way));
        }
        for card in &self.cards {
            match self.has_titles {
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
        let [left, top, width, _] = card.place;
        let (beside, row) = (BESIDE * self.unit.0, self.unit.1);
        let room = width - 2.0 * beside;
        let texts = [
            (&card.heading, HEADING, true, card.color),
            (&card.title, TITLE, card.is_selected, self.colors.text),
        ];
        for (text, (size, below), is_strong, color) in texts {
            let font = match is_strong {
                true => &canvas.strong,
                false => &canvas.regular,
            };
            let text = font.cut(text, size * row, room);
            let shape = font.shape(&text, size * row, (left + beside, top + below * row));
            canvas.fill(shape, color);
        }
    }

    fn draw_small(&self, canvas: &mut Canvas, card: &Card) {
        let corner = self.draw_box(canvas, card);
        let [left, top, width, height] = card.place;
        let strip = STRIP * self.unit.0;
        canvas.fill(half_round([left, top, strip, height], corner), card.color);
        let font = &canvas.strong;
        let room = width - strip;
        let size = NUMBER * height;
        // Long numbers have to fit as well.
        let size = size.min(size * 0.9 * room / font.width(&card.number, size).max(1.0));
        let start = left + strip + (room - font.width(&card.number, size)) / 2.0;
        let line = top + height / 2.0 + DIGIT * size / 2.0;
        let shape = font.shape(&card.number, size, (start, line));
        canvas.fill(shape, card.color);
    }
}

struct Canvas {
    pixels: Pixmap,
    regular: Font,
    strong: Font,
}

impl Canvas {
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
