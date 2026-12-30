//! The images of a message that is not sent yet, above its text: with previews if the text still
//! has enough room, and otherwise only their names. A click on a name removes the image, and one on
//! a preview opens it.

use super::{cut, preview};
use crate::app::App;
use crate::form::Form;
use crate::mouse::Target;
use crate::previews::{Fit, LARGEST_DRAFT, Source};
use crate::theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::Span;

/// Enough to recognize a name, and there can be ten.
const LONGEST: usize = 40;
/// Previews leave at least so many lines for the text.
const TEXT: usize = 3;
/// So many columns are enough for a preview with its name, which can be cut.
const NARROWEST: usize = LARGEST_DRAFT.0 as usize;

struct Attached {
    index: usize,
    name: String,
    preview: Option<(Source, Fit)>,
}

impl Attached {
    fn new(form: &Form, index: usize, room: usize) -> Self {
        let start = format!("[image {}: ", index + 1);
        let room = room.saturating_sub(start.len() + 3);
        let name = cut(form.images[index].name(), room);
        Self {
            index,
            name: format!("{start}{name} \u{2717}]"),
            preview: None,
        }
    }

    fn width(&self) -> usize {
        let preview = self.preview.as_ref();
        let preview = preview.map_or(0, |(_, fit)| fit.columns.into());
        Span::raw(&self.name).width().max(preview)
    }

    /// Without the name.
    fn height(&self) -> usize {
        let preview = self.preview.as_ref();
        preview.map_or(0, |(_, fit)| fit.rows.into())
    }
}

type Row = Vec<Attached>;

fn row_height(row: &Row) -> usize {
    1 + row.iter().map(Attached::height).max().unwrap_or(0)
}

/// The images side by side, as many as fit into each row. `height` is the most that they and the
/// text can have together. Both the height of the box and drawing it depend on this.
fn arrange(app: &App, form: &Form, width: u16, height: u16) -> Vec<Row> {
    let with_previews = with_previews(app, form, width.into());
    let needed: usize = with_previews.iter().map(row_height).sum();
    let has_previews = needed > with_previews.len();
    match has_previews && needed + TEXT <= height.into() {
        true => with_previews,
        false => names(form, width.into()),
    }
}

fn with_previews(app: &App, form: &Form, width: usize) -> Vec<Row> {
    let count = form.images.len();
    let in_row = ((width + 1) / (NARROWEST + 1)).min(count).max(1);
    // Names are longer if there is room for it.
    let room = ((width + 1) / in_row).saturating_sub(1).min(LONGEST);
    let attached = |index: usize| {
        let source = Source::from(&form.images[index]);
        let fit = app.previews.fit(&source, room);
        Attached {
            preview: fit.map(|fit| (source, fit)),
            ..Attached::new(form, index, room)
        }
    };
    let indexes: Vec<_> = (0..count).collect();
    let rows = indexes.chunks(in_row);
    rows.map(|row| row.iter().map(|index| attached(*index)).collect())
        .collect()
}

fn names(form: &Form, width: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut used = 0;
    for index in 0..form.images.len() {
        let image = Attached::new(form, index, LONGEST.min(width));
        let needed = image.width() + 1;
        match rows.last_mut().filter(|_| used + needed <= width + 1) {
            Some(row) => row.push(image),
            None => {
                used = 0;
                rows.push(vec![image]);
            }
        }
        used += needed;
    }
    rows
}

/// The lines that a box needs for its images and its text, if it can have `most` of them.
pub fn height(app: &App, form: &Form, width: u16, most: u16, text: usize) -> usize {
    let rows = arrange(app, form, width, most);
    let images: usize = rows.iter().map(row_height).sum();
    // Drawing finds the same room for the text.
    let has_previews = images > rows.len();
    images + if has_previews { text.max(TEXT) } else { text }
}

/// Draws the images of a message above its text, and returns what is left for the text.
pub fn draw(frame: &mut Frame<'_>, app: &App, form: &Form, has_focus: bool, area: Rect) -> Rect {
    let rows = arrange(app, form, area.width, area.height);
    let needed: usize = rows.iter().map(row_height).sum();
    // The user has to see the text, too.
    let height = needed.min(area.height.saturating_sub(1).into());
    let [top, rest] =
        Layout::vertical([Constraint::Length(height as u16), Constraint::Fill(1)]).areas(area);
    // Only names are cut, and each of their rows is a line.
    let is_cut = height < needed;
    let shown = if is_cut {
        height.saturating_sub(1)
    } else {
        rows.len()
    };
    let mut y = top.y;
    for row in &rows[..shown] {
        let height = row_height(row) as u16;
        draw_row(frame, app, row, has_focus, Rect { y, height, ..top });
        y += height;
    }
    if let Some(line) = top.rows().next_back().filter(|_| is_cut) {
        let hidden: usize = rows[shown..].iter().map(Vec::len).sum();
        let end = if hidden == 1 { "" } else { "s" };
        let text = format!("+{hidden} image{end}");
        frame.render_widget(text.fg(theme::SECONDARY), line);
    }
    rest
}

/// The names are in the last line, each directly below its preview.
fn draw_row(frame: &mut Frame<'_>, app: &App, row: &Row, has_focus: bool, area: Rect) {
    let mut hits = app.hits.borrow_mut();
    let last = area.bottom().saturating_sub(1);
    let mut x = area.x;
    for image in row {
        if let Some((source, fit)) = &image.preview {
            let place = Rect::new(x, last - fit.rows, fit.columns, fit.rows).intersection(area);
            let number = app.previews.number(source, *fit);
            for (row, line) in (0..).zip(place.rows()) {
                frame.render_widget(Span::raw(preview::cells(number, *fit, row)), line);
            }
            app.previews.is_near(source, *fit);
            if has_focus {
                hits.add(place, Target::Preview(image.index));
            }
        }
        let width = Span::raw(&image.name).width() as u16;
        let place = Rect::new(x, last, width, 1).intersection(area);
        frame.render_widget(Span::from(image.name.as_str()).fg(theme::KEY), place);
        if has_focus {
            hits.add(place, Target::Image(image.index));
        }
        x += image.width() as u16 + 1;
    }
}
