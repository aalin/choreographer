//! How the times of work look: since when it is in its state, and how long it took. They are
//! secondary, so each is left out if its place has no room for it.

use super::{cut, usage, wrap_lines};
use crate::app::{App, Selection};
use crate::elapsed::counting;
use crate::theme;
use choreographer_core::assignment::Assignment;
use choreographer_core::times::{self, Time};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// The time of what a list or the board shows.
pub fn of(app: &App, selection: Selection) -> Option<Time> {
    let work = match selection {
        Selection::Task(task) => times::work_on(app.known(), task),
        Selection::Work(_) => app.work_of(selection),
    };
    Time::of_work(work?)
}

/// The time as a text, which counts up by itself if it has to.
pub fn span(app: &App, time: Time) -> Span<'static> {
    let now = (app.clock)();
    let text = time.words(now).fg(theme::SECONDARY);
    match time {
        Time::Since(since) => text.patch_style(counting(app, now - since)),
        Time::Took(_) => text,
    }
}

/// Adds the time at the end of a line, if it fits into `width` columns.
pub fn add(app: &App, line: &mut Line<'static>, time: Option<Time>, width: usize) {
    let Some(time) = time.map(|time| span(app, time)) else {
        return;
    };
    if line.width() + 1 + time.width() <= width {
        line.spans.extend([" ".into(), time]);
    }
}

/// Adds the time at the right edge of a line with `width` columns, if it fits.
pub fn add_right(app: &App, line: &mut Line<'static>, time: Option<Time>, width: usize) {
    let Some(time) = time.map(|time| span(app, time)) else {
        return;
    };
    let used = line.width() + time.width();
    if used + 2 <= width {
        line.spans.extend([" ".repeat(width - used).into(), time]);
    }
}

/// When the work started and ended, and how long it took. Empty if nothing is known. The line that
/// counts up never needs a second one, so that nothing below it moves.
pub fn lines(app: &App, work: &Assignment, width: usize) -> Vec<Line<'static>> {
    let Some(started) = times::started(work) else {
        return Vec::new();
    };
    let secondary = Style::new().fg(theme::SECONDARY);
    let mut text = format!("Started {}", usage::start_of(app, started));
    if let (Some(ending), Some(ended)) = (times::ending(work), times::ended(work)) {
        text += &format!(", {ending} {}", usage::start_of(app, ended));
    }
    let mut lines = wrap_lines(&text, width, secondary);

    let now = (app.clock)();
    let all = [times::sums(work, now), times::in_total(work, now)];
    let mut all = all.into_iter().flatten();
    let fits = |text: &String| Span::raw(text).width() <= width;
    let Some(text) = all.clone().find(fits).or_else(|| all.next_back()) else {
        return lines;
    };
    let mut style = secondary;
    if !work.state.is_finished() {
        // While an agent works, its time grows, too, and can change first.
        let agents = times::of_agents(work, now);
        let agents = agents.filter(|_| times::of_agents(work, now + 1) != agents);
        let durations = [Some(now - started), agents].into_iter().flatten();
        let first = durations.min_by_key(|one| times::until_next(*one));
        style = style.patch(counting(app, first.unwrap_or_default()));
    }
    lines.push(Span::styled(cut(&text, width), style).into());
    lines
}
