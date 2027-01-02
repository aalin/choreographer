//! What connected agents say about finished work, for its review: what they recommend now, and why
//! they sent an earlier version back. Then what the worker decided. It is above the summary and scrolls away with it, so that the
//! changes have their room.

use super::choice::labelled;
use super::{advice, details, who, with_bar, wrap_lines};
use crate::app::{App, View};
use crate::review::Reviewing;
use crate::theme;
use choreographer_core::assignment::Assignment;
use choreographer_core::recommended::Recommendation;
use choreographer_texts::tui as texts;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// How many of the earlier decisions are shown, and how many lines of each.
const EARLIER: usize = 3;
const EARLIER_LINES: usize = 5;

/// The work under review. Nothing for other changes, such as those so far.
fn work<'a>(app: &'a App, reviewing: &Reviewing) -> Option<&'a Assignment> {
    let mut assignments = app.assignments.iter();
    let work = assignments.find(|work| work.id == reviewing.review.assignment);
    work.filter(|_| app.view() == View::Review)
}

/// What is recommended about the version that the user sees.
fn current<'a>(
    work: &'a Assignment,
    reviewing: &'a Reviewing,
) -> impl Iterator<Item = &'a Recommendation> {
    let all = work.work_advice.iter();
    let current = all.filter(|one| one.is_current && one.commit == reviewing.review.commit);
    current.map(|one| &one.recommendation)
}

/// Everything that belongs above the first row. Empty if there is nothing.
pub fn lines(app: &App, reviewing: &Reviewing, width: usize) -> Vec<Line<'static>> {
    let Some(work) = work(app, reviewing) else {
        return Vec::new();
    };
    let mut lines = advice::about_whole(&app.markdown, current(work, reviewing), width);
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    let earlier = sent_back(app, work, width);
    if !earlier.is_empty() {
        lines.extend(earlier);
        lines.push(Line::default());
    }
    lines.extend(details::decision_lines(app, work, width));
    lines
}

/// What agents asked for when they sent this work back, in short and the newest first.
fn sent_back(app: &App, work: &Assignment, width: usize) -> Vec<Line<'static>> {
    let width = width.saturating_sub(2);
    let quiet = Style::new().fg(theme::SECONDARY);
    let decisions = work.work_decisions.iter().rev();
    let all: Vec<_> = decisions.filter(|one| !one.is_approved).collect();
    let mut lines = Vec::new();
    let mut is_short = all.len() > EARLIER;
    for one in all.into_iter().take(EARLIER) {
        let who = who::connected_first(Some(&one.by)).unwrap_or_default();
        let label = format!("{who}, sent this work back before");
        let color = theme::AGENT;
        let mut block = labelled(&app.markdown, &label, color, Some(&one.changes), width);
        is_short |= block.len() > EARLIER_LINES;
        block.truncate(EARLIER_LINES);
        lines.extend(block);
    }
    if is_short {
        lines.extend(wrap_lines(texts::review::MORE_IN_OUTPUT, width, quiet));
    }
    with_bar(lines, theme::AGENT)
}

/// Says that there are recommendations while they are scrolled away, in at most `room` columns.
pub fn note(app: &App, reviewing: &Reviewing, room: usize) -> Option<Line<'static>> {
    let is_visible = reviewing.top.get() == 0 && reviewing.inside.get() == 0;
    let work = work(app, reviewing).filter(|_| !is_visible)?;
    let long = match current(work, reviewing).count() {
        0 => return None,
        1 => "recommendation at the top".into(),
        count => format!("{count} recommendations at the top"),
    };
    let texts = [format!("{} {long}", advice::SIGN), advice::SIGN.into()];
    let mut texts = texts.into_iter();
    let text = texts.find(|text| Span::raw(text).width() <= room)?;
    Some(text.fg(theme::AGENT).into())
}

/// Keeps the cursor and the text around it where they are on the screen when something arrives
/// above the first row, or goes.
pub fn keep_place(app: &App, reviewing: &Reviewing, width: usize) {
    let now = (width, lines(app, reviewing, width).len());
    let Some(before) = reviewing.reviewed.replace(Some(now)) else {
        return;
    };
    if before == now || before.0 != width {
        return;
    }
    if reviewing.cursor > 0 {
        // What is above the screen does not matter.
        let is_near = reviewing.top.get() == 0;
        reviewing.holds.set(reviewing.holds.get() || is_near);
    } else if reviewing.inside.get() > 0 {
        let inside = reviewing.inside.get().saturating_add(now.1);
        reviewing.inside.set(inside.saturating_sub(before.1));
    }
}

#[cfg(test)]
mod tests;
