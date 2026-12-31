//! The preview of an image with its name below, in the conversation and in the instructions of a
//! task. A click on both opens the image.

use super::cut;
use crate::app::App;
use crate::graphics::placeholder;
use crate::previews::Fit;
use crate::selection::{decoration, left_out};
use choreographer_core::image::Image;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use std::ops::Range;

/// So many heights of the pane above and below what is visible, images are loaded already.
const NEAR: usize = 2;

/// What stands for an image in a text, with the number that the planner uses.
fn label(image: &Image) -> String {
    format!("[image {}: {}]", image.id.0, image.name)
}

/// One row of a preview. Its place is free until the terminal has the image.
pub fn cells(number: Option<u8>, fit: Fit, row: u16) -> String {
    match number {
        Some(number) => (0..fit.columns)
            .map(|column| placeholder(number, row, column))
            .collect(),
        None => " ".repeat(fit.columns.into()),
    }
}

/// The lines of an image with its name.
pub fn height(app: &App, image: &Image, room: usize) -> usize {
    let fit = app.previews.fit(&image.into(), room);
    1 + fit.map_or(0, |fit| fit.rows.into())
}

/// The rows of the preview, if there is one. They have the same width and height before it is
/// loaded.
pub fn rows(app: &App, image: &Image, room: usize) -> Vec<Line<'static>> {
    let source = image.into();
    let Some(fit) = app.previews.fit(&source, room) else {
        return Vec::new();
    };
    let number = app.previews.number(&source, fit);
    // Without the look of a link, which would underline the picture.
    let style = Style {
        underline_color: app.markdown.links().add_image(image).underline_color,
        ..Style::new()
    };
    let rows = (0..fit.rows).map(|row| {
        let cells = cells(number, fit, row);
        Line::from(vec![left_out(), decoration(Span::styled(cells, style))])
    });
    rows.collect()
}

/// The name, which is a link to the image.
pub fn name(app: &App, image: &Image, room: usize) -> Span<'static> {
    let link = app.markdown.links().add_image(image);
    Span::styled(cut(&label(image), room), link)
}

/// Whether these lines of a text are visible, or could soon be.
pub fn is_near(lines: &Range<usize>, visible: &Range<usize>) -> bool {
    let around = NEAR * visible.len();
    lines.start < visible.end + around && lines.end + around > visible.start
}

/// Says that an image is in these lines of a text, so that it is loaded if they are near to what is
/// visible.
pub fn place(app: &App, image: &Image, room: usize, lines: &Range<usize>, visible: &Range<usize>) {
    let source = image.into();
    if let Some(fit) = app
        .previews
        .fit(&source, room)
        .filter(|_| is_near(lines, visible))
    {
        app.previews.is_near(&source, fit);
    }
}
