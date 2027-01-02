//! What the architect does with a decision that the user left to it, and what came of it.

use super::choice::labelled;
use super::wrap_lines;
use crate::app::App;
use crate::elapsed::counting;
use crate::markdown::Markdown;
use crate::theme;
use choreographer_core::graph::HandedOverState;
use choreographer_core::times;
use choreographer_texts::tui as texts;
use ratatui::style::Style;
use ratatui::text::Line;

/// What comes before its advice if it does not decide.
pub const ADVICE: &str = texts::question_pane::LEFT_TO_YOU;

/// Says that the architect decides, and since when. Nothing if it does not.
pub fn status(app: &App, state: Option<&HandedOverState>) -> Option<(String, Style)> {
    let since = state?.deciding_since()?;
    let duration = (app.clock)() - since;
    let what = match app.architect_thinks() {
        true => "The architect decides this",
        false => "Waiting for the architect",
    };
    let style = Style::new().fg(theme::ARCHITECT);
    let style = style.patch(counting(app, duration));
    Some((format!("{what}, {}", times::words(duration)), style))
}

/// Its whole advice, or why there is no decision. Empty while it decides.
pub fn outcome(
    markdown: &Markdown,
    state: Option<&HandedOverState>,
    width: usize,
) -> Vec<Line<'static>> {
    match state {
        Some(HandedOverState::LeftToUser { advice }) => {
            labelled(markdown, ADVICE, theme::ARCHITECT, Some(advice), width)
        }
        Some(HandedOverState::Failed { why }) => {
            wrap_lines(why, width, Style::new().fg(theme::WARNING))
        }
        Some(HandedOverState::Deciding { .. }) | None => Vec::new(),
    }
}
