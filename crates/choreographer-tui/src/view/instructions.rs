//! The line at the top that says that a project has no instructions for agents.

use super::{permissions, style};
use crate::app::App;
use crate::app::instructions::{ASK, DISMISS};
use crate::mouse::Target;
use crate::theme;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};

/// Below this height, everything else needs the line more.
const ROOMY: u16 = 24;

/// From the longest to the shortest.
const TEXTS: [&str; 3] = [
    texts::instructions::MISSING,
    texts::instructions::MISSING_SHORT,
    texts::instructions::MISSING_SHORTEST,
];

fn buttons() -> [(Vec<Span<'static>>, Target); 2] {
    [
        (style::action("A", texts::instructions::ASK_BUTTON), ASK),
        (
            style::action("D", texts::instructions::HIDE_BUTTON),
            DISMISS,
        ),
    ]
    .map(|(button, key)| (button, Target::Key(key.into())))
}

/// The longest text that fits next to the buttons, if the hint has a place on this screen.
fn text(app: &App, screen: Rect) -> Option<String> {
    // Both hints use the same line, and the other one ends as soon as the user has looked.
    let is_taken = permissions::has_hint(app, screen);
    if !app.lacks_instructions()
        || is_taken
        || screen.height < ROOMY
        || !app.notice_text().is_empty()
    {
        return None;
    }
    // A free column separates the buttons.
    let taken: u16 = buttons().iter().map(|one| style::width(&one.0) + 1).sum();
    let room = usize::from(screen.width.saturating_sub(taken));
    let mut texts = TEXTS.into_iter().map(|text| format!(" {text} "));
    texts.find(|text| text.len() <= room)
}

pub fn height(app: &App, screen: Rect) -> u16 {
    text(app, screen).is_some().into()
}

pub fn draw(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let Some(text) = text(app, frame.area()).filter(|_| !area.is_empty()) else {
        return;
    };
    frame.render_widget(Line::from(text.as_str().fg(theme::SECONDARY)), area);
    let mut x = area.x + text.len() as u16;
    for (button, target) in buttons() {
        let place = Rect::new(x, area.y, style::width(&button), 1).intersection(area);
        x = place.right() + 1;
        // The line appears by itself, maybe where the user was about to click.
        app.hits.borrow_mut().add_decision(place, target, &text);
        frame.render_widget(Line::from(button), place);
    }
}
