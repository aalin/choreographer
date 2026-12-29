//! Finished work, and the user's comments on it.

use super::{UNSENT, cut, draw_rows, draw_scrollbar, from_edge, wrap};
use crate::app::App;
use crate::form::Purpose;
use crate::mouse::Target;
use crate::review::{Kind, Reviewing};
use crate::theme;
use choreographer_core::assignment::Fit;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use std::collections::BTreeMap;

/// The columns for a line number and the sign of a change.
const MARGIN: usize = 8;

pub fn draw_review(frame: &mut Frame<'_>, app: &App, reviewing: &Reviewing, area: Rect) {
    // The file of the cursor stays visible, also in the middle of a long change.
    let about_fit = fit_lines(app, reviewing, area.width as usize);
    let [fit, top, inner] = Layout::vertical([
        Constraint::Length(about_fit.len() as u16),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(about_fit), fit);
    if let Some(file) = reviewing.file(reviewing.cursor) {
        let file = cut(file, area.width as usize);
        frame.render_widget(Line::from(file.fg(theme::HEADING)), top);
    }
    let (width, height) = (inner.width as usize, inner.height as usize);

    // Only what can be visible is wrapped, because a diff can be very long.
    let cursor = reviewing.cursor;
    let drafts = app.unsent_about(reviewing.review.assignment);
    let drafts = drafts.filter_map(|draft| match draft.purpose {
        Purpose::Comment { row, .. } => Some((row, draft.text())),
        _ => None,
    });
    let drafts: BTreeMap<_, _> = drafts.collect();
    let row_with_comment = |index| row_with_comment(app, reviewing, &drafts, index, width);
    let mut top = reviewing.top.get().min(cursor);
    let mut used = 0;
    for index in (top..=cursor).rev() {
        used += row_with_comment(index).len();
        if used > height && index < cursor {
            top = index + 1;
            break;
        }
    }
    // Do not leave space below the last row if there is something above.
    let mut lines = Vec::new();
    for index in top..reviewing.rows.len() {
        if lines.len() >= height {
            break;
        }
        let row = row_with_comment(index);
        lines.extend(row.into_iter().map(|line| (index, line)));
    }
    while top > 0 && lines.len() < height {
        let row = row_with_comment(top - 1);
        if row.len() + lines.len() > height {
            break;
        }
        top -= 1;
        lines.splice(0..0, row.into_iter().map(|line| (top, line)));
    }
    reviewing.top.set(top);

    let wide = from_edge(inner);
    for (row, (index, _)) in wide.rows().zip(&lines) {
        let row = Rect::new(row.x, row.y, row.width + 1, 1);
        app.hits.borrow_mut().add(row, Target::Row(*index));
    }
    // A row can be too long to be visible completely.
    let cut = lines.get(height).map(|(index, _)| *index);
    let end = cut.or_else(|| lines.last().map(|(index, _)| index + 1));
    let end = end.unwrap_or(reviewing.rows.len());
    let visible = (end - top).max(1);
    let lines = lines.into_iter().map(|(_, line)| {
        let mut line = line;
        line.spans.insert(0, " ".into());
        line
    });
    draw_rows(frame, lines.collect(), wide);
    draw_scrollbar(frame, inner, top, visible, reviewing.rows.len());
}

/// Says if other work was merged since, and it is not sure that this work still fits.
fn fit_lines(app: &App, reviewing: &Reviewing, width: usize) -> Vec<Line<'static>> {
    /// The changes matter more.
    const MOST: usize = 3;
    let mut assignments = app.assignments.iter();
    let work = assignments.find(|work| work.id == reviewing.review.assignment);
    let Some(work) = work else {
        return Vec::new();
    };
    let (text, color) = match (&*work.fit, &work.problem) {
        (Fit::Fits | Fit::Misfit(_), None) => return Vec::new(),
        (Fit::Unknown, _) => (
            "Other work was merged since. Whether this still fits is not checked yet.".into(),
            theme::SECONDARY,
        ),
        (Fit::Unchecked(problem), _) => (
            format!(
                "Other work was merged since. Whether this still fits could not be checked: \
                 {problem}"
            ),
            theme::NEEDS_YOU,
        ),
        (Fit::Fits | Fit::Misfit(_), Some(problem)) => (problem.clone(), theme::FAILED),
    };
    // Why the user has to look at it, maybe not for the first time, comes before everything else.
    let (text, most) = match (&*work.fit, &work.problem) {
        (Fit::Unknown | Fit::Unchecked(_), Some(problem)) => (format!("{problem} {text}"), 5),
        (_, Some(_)) => (text, 5),
        (_, None) => (text, MOST),
    };
    let mut lines = wrap(&text, width);
    if lines.len() > most {
        let last = lines.split_off(most - 1).join(" ");
        lines.push(cut(&last, width));
    }
    let lines = lines.into_iter();
    lines.map(|line| Line::from(line.fg(color))).collect()
}

/// `drafts` are the unsent comments by row.
fn row_with_comment(
    app: &App,
    reviewing: &Reviewing,
    drafts: &BTreeMap<usize, String>,
    index: usize,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = row_lines(app, reviewing, index, width);
    if index == reviewing.cursor {
        lines = lines
            .into_iter()
            .map(|line| line.bg(theme::CURSOR))
            .collect();
    }
    let mut add = |comment: &str, style: Style| {
        let comment = wrap(comment, width.saturating_sub(MARGIN + 2)).into_iter();
        lines.extend(comment.map(|line| {
            let bar = "\u{2503}";
            Line::from(format!("{:MARGIN$}{bar} {line}", "")).style(style)
        }));
    };
    if let Some(comment) = reviewing.comments.get(&index) {
        add(
            comment,
            Style::new().fg(theme::USER).bg(theme::USER_MESSAGE),
        );
    }
    if let Some(draft) = drafts.get(&index) {
        let draft = format!("{UNSENT} Not finished: {draft}");
        add(&draft, Style::new().fg(theme::NEEDS_YOU).bg(theme::RAISED));
    }
    lines
}

/// The part of the formatted summary that belongs to a row.
fn summary_lines(
    app: &App,
    reviewing: &Reviewing,
    index: usize,
    width: usize,
) -> Vec<Line<'static>> {
    let (lines, origins) = (app.markdown).format_with_origins(&reviewing.summary, width);
    let start = |index: usize| match reviewing.summary_lines.get(index) {
        Some(line) => origins.partition_point(|origin| origin < line),
        None => lines.len(),
    };
    lines[start(index)..start(index + 1)].to_vec()
}

fn row_lines(app: &App, reviewing: &Reviewing, index: usize, width: usize) -> Vec<Line<'static>> {
    let row = &reviewing.rows[index];
    let (sign, color, style) = match row.kind {
        Kind::Summary => return summary_lines(app, reviewing, index, width),
        Kind::Text => return plain(&row.text, width, Style::new()),
        Kind::Passed => return plain(&row.text, width, Style::new().fg(theme::DONE)),
        Kind::Failed => return plain(&row.text, width, Style::new().fg(theme::FAILED)),
        Kind::File => {
            let style = Style::new().fg(theme::HEADING).bg(theme::SECTION).bold();
            let mut lines = plain(&row.text, width, style);
            lines.insert(0, Line::default());
            return lines;
        }
        Kind::Hunk => return plain(&row.text, width, Style::new().fg(theme::LOCATION)),
        Kind::Note => return plain(&row.text, width, Style::new().fg(theme::SECONDARY)),
        Kind::Added => ('+', theme::ADDED, Style::new().bg(theme::ADDED_LINE)),
        Kind::Removed => ('-', theme::REMOVED, Style::new().bg(theme::REMOVED_LINE)),
        Kind::Context => (' ', theme::TEXT, Style::new()),
    };
    let number = row.number.map(|number| number.to_string());
    let mut number = format!("{:>5} ", number.unwrap_or_default());
    let mut sign = format!("{sign} ");
    let text = plain(&row.text, width.saturating_sub(MARGIN), style);
    let text = text.into_iter().map(|line| {
        let mut line = line;
        let margin = |text: &mut String| {
            let empty = " ".repeat(text.len());
            std::mem::replace(text, empty)
        };
        let number = margin(&mut number).fg(theme::SECONDARY);
        let sign = margin(&mut sign).fg(color).bold();
        line.spans.splice(0..0, [number, sign]);
        line
    });
    text.collect()
}

/// An empty text is still a line.
fn plain(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    let mut lines = wrap(text, width);
    if lines.is_empty() {
        lines.push(String::new());
    }
    let lines = lines.into_iter();
    lines.map(|line| Line::styled(line, style)).collect()
}

#[cfg(test)]
mod tests {
    use crate::app::tests::reviewing;
    use crate::view::tests::sized;
    use choreographer_core::assignment::{Fit, Misfit};

    #[test]
    fn the_review_says_if_it_is_not_sure_that_the_work_fits() {
        let mut app = reviewing();
        assert!(!sized(&app, 80, 24).contains("Other work was merged"));
        app.assignments[0].problem = Some("You approved this work before.".into());
        for fit in [Fit::Fits, Fit::Unknown] {
            *app.assignments[0].fit = fit;
            assert!(sized(&app, 80, 24).contains("You approved this work before."));
        }
        app.assignments[0].problem = None;
        *app.assignments[0].fit = Fit::Unknown;
        assert!(sized(&app, 80, 24).contains("Other work was merged since."));
        *app.assignments[0].fit = Fit::Unchecked("word ".repeat(200));
        let shown = sized(&app, 80, 24);
        assert!(shown.contains("could not be"), "{shown}");
        assert!(
            shown.contains("src/a.rs"),
            "the changes stay visible: {shown}"
        );

        *app.assignments[0].fit = Fit::Misfit(Misfit::Conflicts(vec!["src/a.rs".into()]));
        app.assignments[0].problem = Some("It did not fit 3 times.".into());
        assert!(sized(&app, 80, 24).contains("It did not fit 3 times."));
    }
}
