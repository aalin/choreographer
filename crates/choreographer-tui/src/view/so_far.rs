//! What unfinished work has changed so far.

use super::review::{NEW, draw_changes, draw_place};
use super::{cut, draw_rows};
use crate::app::App;
use crate::review::Kind;
use crate::so_far::Shown;
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::diff;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use std::collections::BTreeMap;

pub fn draw_so_far(frame: &mut Frame<'_>, app: &App, work: &Assignment, area: Rect) {
    let width = area.width as usize;
    let shown = app.so_far.shown();
    let now = match work.state {
        _ if work.pause.is_some() => "The work is paused. It goes on only after you press H.",
        AssignmentState::Running if work.is_before_approval() => {
            "The worker prepares its approach and changes nothing yet."
        }
        AssignmentState::Running => "The worker is still working on it.",
        AssignmentState::NeedsInput if work.waiting_approach().is_some() => {
            "The worker waits for your decision about its approach."
        }
        AssignmentState::NeedsInput => "The worker waits for an answer.",
        AssignmentState::Reviewing => "The worker is done, and an agent reviews it.",
        AssignmentState::Failed => "The work has failed and does not go on by itself.",
        _ => "The worker goes on when it is its turn.",
    };
    let count = shown.map_or("Reading the changes...".into(), count);
    // Always two lines, so that an update does not move the text below.
    let more = shown.map_or(0, |shown| shown.more_files);
    let mut below = match &app.so_far.problem {
        Some(problem) => {
            let problem = format!("The newest changes are not known: {problem}");
            vec![cut(&problem, width).fg(theme::FAILED)]
        }
        None if more > 0 => {
            vec![cut(&format!("The last {more} files are not shown."), width).into()]
        }
        None => vec![cut(now, width).fg(theme::SECONDARY)],
    };
    if shown.is_some_and(|shown| !shown.reviewing.new.is_empty()) {
        below.extend(["  ".into(), NEW.fg(theme::WORKING)]);
        below.push(" new since you last looked".fg(theme::SECONDARY));
    }
    let top: Vec<Line<'_>> = vec![cut(&count, width).into(), below.into()];
    let Some(shown) = shown.filter(|shown| !shown.reviewing.rows.is_empty()) else {
        draw_rows(frame, top, area);
        return;
    };
    let reviewing = &shown.reviewing;
    let [about, file, changes] = Layout::vertical([
        Constraint::Length(top.len() as u16),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(top), about);
    // The file of the cursor stays visible, like in a review.
    draw_place(frame, app, reviewing, "", file);
    draw_changes(frame, app, reviewing, &BTreeMap::new(), changes);
}

/// How much was changed, also what is not shown.
fn count(shown: &Shown) -> String {
    let rows = shown.reviewing.rows.iter();
    let named = rows.filter(|row| row.kind == Kind::File).count();
    let files = match named + shown.more_files {
        0 => return "No changes yet.".into(),
        1 => "1 file".into(),
        files => format!("{files} files"),
    };
    format!("{files}, {}", diff::changed(shown.added, shown.removed))
}
