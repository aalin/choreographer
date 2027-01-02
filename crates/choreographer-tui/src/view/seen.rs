//! The images that agents opened, side by side with their names below. The output, the conversation
//! and the review show them. A click on one opens it.

use super::preview::{cells, is_near};
use super::{cut, style};
use crate::app::App;
use crate::links::LinkedImage;
use crate::mouse::Target;
use crate::previews::{Fit, LARGEST_SEEN, Source};
use crate::review::Reviewing;
use crate::selection::{decoration, left_out};
use crate::theme;
use choreographer_client::images::Problem;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;

/// The free columns between two images.
const GAP: usize = 2;
/// A review that is lower shows only the names, because the changes need the room.
const WITH_PREVIEWS: usize = 16;

struct Picture {
    image: LinkedImage,
    /// Nothing if there is only the name.
    fit: Option<Fit>,
    /// The name, or what is said instead.
    text: String,
    is_gone: bool,
    width: usize,
}

/// Images in as many rows as they need.
pub struct Strip {
    rows: Vec<Vec<Picture>>,
    /// The free columns at the left.
    indent: usize,
}

impl Strip {
    /// Arranges images in a text with this width. Without a largest size, there are only names.
    pub fn new<'a>(
        app: &App,
        files: impl Iterator<Item = &'a str>,
        largest: Option<(u16, u16)>,
        width: usize,
        indent: usize,
    ) -> Self {
        let room = width.saturating_sub(indent).max(1);
        let mut rows: Vec<Vec<Picture>> = Vec::new();
        let mut used = 0;
        for (number, file) in (1..).zip(files) {
            let name = format!("Image {number}");
            let source = Source::Seen(file.into());
            let is_gone = app.previews.is_gone(file);
            let fit = largest.filter(|_| !is_gone);
            let fit = fit.and_then(|largest| app.previews.fit_in(&source, largest, room));
            let text = match is_gone {
                true => Problem::Gone.explain(&name),
                false => name.clone(),
            };
            let text = cut(&text, room);
            let columns = fit.map_or(0, |fit| fit.columns.into());
            let width = Span::raw(&text).width().max(columns);
            let picture = Picture {
                image: LinkedImage { source, name },
                fit,
                text,
                is_gone,
                width,
            };
            match rows.last_mut().filter(|_| used + GAP + width <= room) {
                Some(row) => {
                    row.push(picture);
                    used += GAP + width;
                }
                None => {
                    rows.push(vec![picture]);
                    used = width;
                }
            }
        }
        Self { rows, indent }
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn height(&self) -> usize {
        self.rows.iter().map(|row| row_height(row)).sum()
    }

    /// Keeps only the first row. Returns how many images were in the others.
    fn shorten(&mut self) -> usize {
        self.rows
            .drain(1.min(self.rows.len())..)
            .map(|row| row.len())
            .sum()
    }

    /// They have the same width and height before the images are loaded.
    pub fn lines(&self, app: &App) -> Vec<Line<'static>> {
        let links = app.markdown.links();
        let mut lines = Vec::with_capacity(self.height());
        for row in &self.rows {
            let height = row_height(row) - 1;
            let line = |content: &dyn Fn(&Picture) -> Span<'static>| {
                let mut spans = vec![left_out(), decoration(" ".repeat(self.indent))];
                for picture in row {
                    let content = content(picture);
                    let free = picture.width.saturating_sub(content.width()) + GAP;
                    spans.extend([decoration(content), decoration(" ".repeat(free))]);
                }
                Line::from(spans)
            };
            for y in 0..height {
                lines.push(line(&|picture| {
                    // All of them end above their names.
                    let fit = picture.fit;
                    let y = fit.and_then(|fit| (y + usize::from(fit.rows)).checked_sub(height));
                    let Some((fit, y)) = fit.zip(y) else {
                        return "".into();
                    };
                    let number = app.previews.number(&picture.image.source, fit);
                    // Without the look of a link, which would underline the picture.
                    let link = links.add_image(picture.image.clone());
                    let style = Style {
                        underline_color: link.underline_color,
                        ..Style::new()
                    };
                    Span::styled(cells(number, fit, y as u16), style)
                }));
            }
            lines.push(line(&|picture| match picture.is_gone {
                true => picture.text.clone().fg(theme::QUIET),
                false => {
                    let link = links.add_image(picture.image.clone());
                    Span::styled(picture.text.clone(), link.fg(theme::SECONDARY))
                }
            }));
        }
        lines
    }

    /// Says that the images begin at this line of a text, so that those are loaded that are near to
    /// what is visible.
    pub fn place(&self, app: &App, mut start: usize, visible: &Range<usize>) {
        for row in &self.rows {
            let lines = start..start + row_height(row);
            start = lines.end;
            if !is_near(&lines, visible) {
                continue;
            }
            for picture in row {
                if let Some(fit) = picture.fit {
                    app.previews.is_near(&picture.image.source, fit);
                }
            }
        }
    }
}

/// The previews and the line of names.
fn row_height(row: &[Picture]) -> usize {
    let rows = row.iter().filter_map(|picture| picture.fit);
    1 + rows.map(|fit| usize::from(fit.rows)).max().unwrap_or(0)
}

/// The section of a review with the images of this work.
pub struct Section {
    strip: Strip,
    title: Line<'static>,
    /// The columns of the button in the title. Empty if everything fits.
    button: Range<u16>,
}

impl Section {
    /// Nothing if there are no images.
    pub fn new(app: &App, reviewing: &Reviewing, width: usize) -> Option<Self> {
        reviewing.below_images?;
        let files = app.seen.of_work(reviewing.review.assignment);
        let has_room = reviewing.height.get() >= WITH_PREVIEWS;
        let largest = has_room.then_some(LARGEST_SEEN);
        let mut strip = Strip::new(app, files, largest, width, 0);
        if strip.is_empty() {
            return None;
        }
        let shows_all = app.seen.shows_all;
        let hidden = match shows_all {
            true => 0,
            false => strip.shorten(),
        };
        let mut title = style::section(texts::output::IMAGES);
        title.spans.insert(0, left_out());
        let mut button = 0..0;
        if hidden > 0 || strip.rows.len() > 1 {
            let text = match shows_all {
                true => texts::key_hints::SHOW_FEWER.into(),
                false => format!("{hidden} more"),
            };
            title.push_span(decoration("  "));
            let start = title.width() as u16;
            let action = style::action("e", &text);
            button = start..start + style::width(&action);
            title.spans.extend(action.into_iter().map(decoration));
        }
        Some(Self {
            strip,
            title,
            button,
        })
    }

    pub fn lines(&self, app: &App) -> Vec<Line<'static>> {
        let mut lines = vec![self.title.clone()];
        lines.extend(self.strip.lines(app));
        lines.push(left_out().into());
        lines
    }

    /// Makes the button in the title one, and loads the images that are near. The section begins at
    /// the line `start` of a text, and `area` shows the lines `visible` of it.
    pub fn place(&self, app: &App, start: usize, visible: &Range<usize>, area: Rect) {
        app.seen.can_fold.set(!self.button.is_empty());
        self.strip.place(app, start + 1, visible);
        if visible.contains(&start) && !self.button.is_empty() {
            let y = area.y + (start - visible.start) as u16;
            let width = self.button.end - self.button.start;
            let place = Rect::new(area.x + self.button.start, y, width, 1);
            let key = KeyCode::Char('e').into();
            let mut hits = app.hits.borrow_mut();
            hits.add(place.intersection(area), Target::Key(key));
        }
    }
}
