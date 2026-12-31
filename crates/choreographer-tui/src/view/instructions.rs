//! The line at the top that says that a project has no instructions for agents.

use super::{permissions, style};
use crate::app::App;
use crate::app::instructions::{ASK, DISMISS};
use crate::mouse::Target;
use crate::theme;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};

/// Below this height, everything else needs the line more.
const ROOMY: u16 = 24;

/// From the longest to the shortest.
const TEXTS: [&str; 3] = [
    " No AGENTS.md: agents have to explore the code for each task. ",
    " No AGENTS.md: agents explore the code each time. ",
    " No AGENTS.md ",
];

fn buttons() -> [(Vec<Span<'static>>, Target); 2] {
    [
        (style::action("A", "ask the planner"), ASK),
        (style::action("D", "never show"), DISMISS),
    ]
    .map(|(button, key)| (button, Target::Key(key.into())))
}

/// The longest text that fits next to the buttons, if the hint has a place on this screen.
fn text(app: &App, screen: Rect) -> Option<&'static str> {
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
    TEXTS.into_iter().find(|text| text.len() <= room)
}

pub fn height(app: &App, screen: Rect) -> u16 {
    text(app, screen).is_some().into()
}

pub fn draw(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let Some(text) = text(app, frame.area()).filter(|_| !area.is_empty()) else {
        return;
    };
    frame.render_widget(Line::from(text.fg(theme::SECONDARY)), area);
    let mut x = area.x + text.len() as u16;
    for (button, target) in buttons() {
        let place = Rect::new(x, area.y, style::width(&button), 1).intersection(area);
        x = place.right() + 1;
        // The line appears by itself, maybe where the user was about to click.
        app.hits.borrow_mut().add_decision(place, target, text);
        frame.render_widget(Line::from(button), place);
    }
}
