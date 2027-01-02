//! Finished work, and the user's comments on it.

use super::code::mark;
use super::seen::Section;
use super::{
    UNSENT, cut, details, draw_recorded, draw_scrollbar, from_edge, reviewed, steer, style, wrap,
    wrap_lines,
};
use crate::app::scrollbars::Scrolled;
use crate::app::{App, View};
use crate::form::Purpose;
use crate::mouse::Target;
use crate::review::{Kind, Reviewing};
use crate::selection::{Region, decoration, left_out};
use crate::theme;
use choreographer_core::assignment::Weight;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use std::collections::BTreeMap;
use std::ops::Range;

/// The columns for a line number and the sign of a change.
const MARGIN: usize = 8;
/// How many rows above and below the cursor are checked for their height. It is more than a page.
const NEAR: usize = 12;
/// Below this width, the name of the file needs all of the line.
const MIN_WITH_BUTTON: u16 = 30;
/// The columns that stay for the names beside the button for the whole width.
const NAMES: u16 = 16;
/// Marks what the user has not seen before.
pub const NEW: &str = "\u{258c}";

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
    draw_changes(frame, app, reviewing, &drafts(app, reviewing), inner);
    // Always a line, so that the text does not jump at the first file. It depends on what is
    // visible of the changes.
    draw_place(frame, app, reviewing, texts::review::TOP, top);
}

/// The unsent comments by row.
fn drafts(app: &App, reviewing: &Reviewing) -> BTreeMap<usize, String> {
    let drafts = app.unsent_about(reviewing.review.assignment);
    let drafts = drafts.filter_map(|draft| match draft.purpose {
        Purpose::Comment { row, .. } => Some((row, draft.text())),
        _ => None,
    });
    drafts.collect()
}

/// Finds the high rows near the cursor of the changes in the middle, as drawing does. Without it,
/// several steps without a drawing would pass such a row without showing it. Those near the
/// cursor `before` are known.
pub fn look_around(app: &App, before: usize) {
    let Some(reviewing) = app.diff().filter(|one| one.cursor != before) else {
        return;
    };
    let drafts = match app.view() {
        View::Review => drafts(app, reviewing),
        _ => BTreeMap::new(),
    };
    let size = (reviewing.width.get(), reviewing.height.get());
    let known = near(reviewing, before);
    let new = near(reviewing, reviewing.cursor).filter(|index| !known.contains(index));
    let hidden = |index| Some((index, hidden_lines(app, reviewing, &drafts, index, size)?));
    let high: Vec<_> = new.filter_map(hidden).collect();
    reviewing.high.borrow_mut().extend(high);
}

/// The rows whose height is known when the cursor is here. No key moves over more at once.
fn near(reviewing: &Reviewing, cursor: usize) -> Range<usize> {
    cursor.saturating_sub(NEAR)..(cursor + NEAR + 1).min(reviewing.rows.len())
}

/// How many lines of a row are left out, if it needs more than there are.
fn hidden_lines(
    app: &App,
    reviewing: &Reviewing,
    drafts: &BTreeMap<usize, String>,
    index: usize,
    (width, height): (usize, usize),
) -> Option<usize> {
    // Every line has at least one character, apart from a few empty ones.
    let comments = [reviewing.comments.get(&index), drafts.get(&index)];
    let comments = comments.into_iter().flatten().map(String::len);
    let length = reviewing.rows[index].text.len() + comments.sum::<usize>();
    let is_formatted = matches!(
        reviewing.rows[index].kind,
        Kind::Summary | Kind::Suggestion | Kind::Told
    );
    let has_images = reviewing.below_images == Some(index);
    let is_below_others = index == 0 && !reviewed::lines(app, reviewing, width).is_empty();
    let is_simple = !is_formatted && !has_images && !is_below_others;
    if height == 0 || length + 4 < height && is_simple {
        return None;
    }
    let lines = row_with_comment(app, reviewing, drafts, index, width);
    let hidden = lines.len().saturating_sub(height);
    (hidden > 0).then_some(hidden)
}

/// Names the file and the function of the cursor, with the button that lists all of them. A review
/// has one for its width, too.
pub fn draw_place(
    frame: &mut Frame<'_>,
    app: &App,
    reviewing: &Reviewing,
    before_files: &str,
    area: Rect,
) {
    let files = Line::from(style::action("f", texts::review::FILES_BUTTON));
    let has_files = reviewing.rows.iter().any(|row| row.kind == Kind::File);
    let size = match area.width >= MIN_WITH_BUTTON && has_files {
        true => files.width() as u16,
        false => 0,
    };
    let wide = app.wide_hint().filter(|_| app.view() == View::Review);
    let wide = wide.map(|text| Line::from(style::action("z", text)));
    let wide = wide.filter(|wide| area.width >= NAMES + wide.width() as u16 + 1 + size);
    let gap = u16::from(wide.is_some() && size > 0);
    let buttons = wide.as_ref().map_or(0, |wide| wide.width() as u16) + gap + size;
    let room = area.width.saturating_sub(NAMES + buttons + 2);
    let note = reviewed::note(app, reviewing, room.into());
    let note_width = note.as_ref().map_or(0, |note| note.width() as u16 + 2);
    let [names, note_place, wide_place, _, place] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(note_width),
        Constraint::Length(wide.as_ref().map_or(0, |wide| wide.width() as u16)),
        Constraint::Length(gap),
        Constraint::Length(size),
    ])
    .areas(area);
    let width = usize::from(names.width);
    let file = reviewing.file(reviewing.cursor).unwrap_or(before_files);
    let mut line = vec![cut(file, width).fg(theme::HEADING)];
    if let Some(function) = reviewing.function(reviewing.cursor) {
        let left = width.saturating_sub(line[0].width());
        line.push(cut(&format!("  {function}"), left).fg(theme::TEXT));
    }
    frame.render_widget(Line::from(line), names);
    if let Some(note) = note {
        frame.render_widget(note.centered(), note_place);
    }
    if let Some(wide) = wide {
        frame.render_widget(wide, wide_place);
        let key = KeyCode::Char('z').into();
        app.hits.borrow_mut().add(wide_place, Target::Key(key));
    }
    if !place.is_empty() {
        frame.render_widget(files, place);
        let key = KeyCode::Char('f').into();
        app.hits.borrow_mut().add(place, Target::Key(key));
    }
}

/// Draws the rows. `drafts` are the unsent comments by row.
pub fn draw_changes(
    frame: &mut Frame<'_>,
    app: &App,
    reviewing: &Reviewing,
    drafts: &BTreeMap<usize, String>,
    inner: Rect,
) {
    let (width, height) = (inner.width as usize, inner.height as usize);
    // The images need to know it.
    reviewing.width.set(width);
    reviewing.height.set(height);
    reviewed::keep_place(app, reviewing, width);
    // Only what can be visible is wrapped, because a diff can be very long.
    let cursor = reviewing.cursor;
    let row_with_comment = |index| row_with_comment(app, reviewing, drafts, index, width);
    let hidden = |index| {
        let hidden = hidden_lines(app, reviewing, drafts, index, (width, height));
        Some((index, hidden?))
    };
    // Rows that need more lines than there are.
    let mut high: BTreeMap<_, _> = near(reviewing, cursor).filter_map(hidden).collect();
    let inside = high.get(&cursor).copied().unwrap_or(0);
    let inside = inside.min(reviewing.inside.get());
    reviewing.inside.set(inside);
    if reviewing.holds.take() {
        let mut above = 0;
        let fits = |index: &usize| {
            above += row_with_comment(*index).len();
            above <= reviewing.above.get()
        };
        let top = (0..cursor).rev().take_while(fits).last();
        reviewing.top.set(top.unwrap_or(cursor));
    }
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
    let above = lines.iter().take_while(|(index, _)| *index < cursor);
    reviewing.above.set(above.count());

    let wide = from_edge(inner);
    for (row, (index, _)) in wide.rows().zip(lines.iter().skip(inside)) {
        let row = Rect::new(row.x, row.y, row.width + 1, 1);
        app.hits.borrow_mut().add(row, Target::Row(*index));
    }
    // A row can be too long to be visible completely.
    let cut = lines.get(inside + height).map(|(index, _)| *index);
    let rest = cut.and_then(hidden);
    high.extend(rest);
    reviewing.high.replace(high);
    reviewing.cut.set(rest.map(|(index, _)| index));
    let end = cut.or_else(|| lines.last().map(|(index, _)| index + 1));
    let end = end.unwrap_or(reviewing.rows.len());
    let visible = (end - top).max(1);
    // The rows up to the start of a selection, which can be far away.
    let anchor = app.selecting.borrow().anchor(Region::Details);
    let last = lines.last().map_or(top, |(index, _)| *index);
    let anchor = anchor.map_or(top, |(row, _)| row as usize);
    let with_index = |index| row_with_comment(index).into_iter().map(move |l| (index, l));
    let before: Vec<_> = (anchor.min(top)..top).flat_map(with_index).collect();
    let after = last + 1..(anchor + 1).min(reviewing.rows.len());
    let first = before.len() + inside;
    let lines = before
        .into_iter()
        .chain(lines)
        .chain(after.flat_map(with_index));
    let mut previous = (usize::MAX, 0);
    let lines = lines.map(|(index, mut line)| {
        let same = previous.0 == index;
        previous = (index, if same { previous.1 + 1 } else { 0 });
        // The first line of a file is empty.
        let is_title = reviewing.rows[index].kind != Kind::File || previous.1 > 0;
        let edge = match reviewing.new.contains(&index) && is_title {
            true => decoration(NEW.fg(theme::WORKING)),
            false => decoration(" "),
        };
        line.spans.insert(0, edge);
        ((index as i64, previous.1), line)
    });
    let lines: Vec<_> = lines.collect();
    draw_recorded(frame, app, Region::Details, &lines, first, wide);
    app.seen.can_fold.set(false);
    let start = reviewing.below_images.map(|index| {
        let others = if index == 0 {
            reviewed::lines(app, reviewing, width).len()
        } else {
            0
        };
        (index as i64, others)
    });
    let is_start = |(key, _): &(_, _)| Some(*key) == start;
    if let Some(start) = lines.iter().position(is_start)
        && let Some(images) = Section::new(app, reviewing, width)
    {
        images.place(app, start, &(first..first + height), inner);
    }
    // A line that goes on beyond an edge says so there.
    let goes_on = |line: usize| {
        let pair = lines.get(line.wrapping_sub(1)).zip(lines.get(line));
        pair.is_some_and(|((above, _), (below, _))| above.0 == below.0)
    };
    for (line, y, symbol) in [
        (first, wide.y, "\u{2191}"),
        (first + height, wide.bottom().wrapping_sub(1), "\u{2193}"),
    ] {
        if height > 0 && goes_on(line) {
            let cell = &mut frame.buffer_mut()[(wide.x, y)];
            cell.set_symbol(symbol).set_fg(theme::HEADING);
        }
    }
    // The handle only touches an end if there is nothing more in that direction.
    let above = usize::from(inside > 0);
    let below = usize::from(cut == Some(top) && top + 1 == reviewing.rows.len());
    let count = above + reviewing.rows.len() + below;
    let part = [above + top, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Changes, inner, part);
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
    let Some((text, weight)) = work.why_to_look() else {
        return Vec::new();
    };
    let color = match weight {
        Weight::Note => theme::SECONDARY,
        Weight::Warning => theme::NEEDS_YOU,
        Weight::Problem => theme::FAILED,
    };
    let most = if work.problem.is_some() { 5 } else { MOST };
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
        for line in &mut lines {
            line.style.bg = Some(theme::CURSOR);
            for span in line.spans.iter_mut().filter(|span| is_changed(span)) {
                span.style.bg = Some(theme::CURSOR_WORD);
            }
        }
    }
    let mut add = |comment: &str, style: Style| {
        let width = width.saturating_sub(MARGIN + 2);
        let comment = wrap_lines(comment, width, Style::new()).into_iter();
        lines.extend(comment.map(|mut line| {
            let bar = decoration(format!("{:MARGIN$}\u{2503} ", ""));
            line.spans.insert(0, bar);
            line.style(style)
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
    if reviewing.below_images == Some(index)
        && let Some(images) = Section::new(app, reviewing, width)
    {
        lines.splice(0..0, images.lines(app));
    }
    if index == 0 {
        lines.splice(0..0, reviewed::lines(app, reviewing, width));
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

/// A suggestion for the documentation. The first has the heading above it.
fn suggestion_lines(
    app: &App,
    reviewing: &Reviewing,
    index: usize,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = details::suggestion(app, &reviewing.suggestions[&index], width);
    if reviewing.suggestions.keys().next() == Some(&index) {
        lines.insert(0, details::suggestions_heading(width));
    }
    lines
}

fn row_lines(app: &App, reviewing: &Reviewing, index: usize, width: usize) -> Vec<Line<'static>> {
    let row = &reviewing.rows[index];
    let (sign, color, style, changed) = match row.kind {
        Kind::Summary => return summary_lines(app, reviewing, index, width),
        Kind::Suggestion => return suggestion_lines(app, reviewing, index, width),
        Kind::Told => return steer::message(app, &reviewing.told[&index], width),
        Kind::Text => return plain(&row.text, width, Style::new()),
        Kind::Passed => return plain(&row.text, width, Style::new().fg(theme::DONE)),
        Kind::Failed => return plain(&row.text, width, Style::new().fg(theme::FAILED)),
        Kind::File => {
            let mut lines = plain(&row.text, width, style::SECTION);
            lines.insert(0, left_out().into());
            return lines;
        }
        Kind::Hunk => return plain(&row.text, width, Style::new().fg(theme::LOCATION)),
        Kind::Note => return plain(&row.text, width, Style::new().fg(theme::SECONDARY)),
        Kind::Added => {
            let style = Style::new().bg(theme::ADDED_LINE);
            ('+', theme::ADDED, style, theme::ADDED_WORD)
        }
        Kind::Removed => {
            let style = Style::new().bg(theme::REMOVED_LINE);
            ('-', theme::REMOVED, style, theme::REMOVED_WORD)
        }
        Kind::Context => (' ', theme::TEXT, Style::new(), theme::PANE),
    };
    let number = row.number.map(|number| number.to_string());
    let mut number = format!("{:>5} ", number.unwrap_or_default());
    let mut sign = format!("{sign} ");
    let mut text = plain(&row.text, width.saturating_sub(MARGIN), style);
    if let Some(marks) = reviewing.marks(index) {
        mark(&mut text, &row.text, marks, changed);
    }
    let text = text.into_iter().map(|line| {
        let mut line = line;
        let margin = |text: &mut String| {
            let empty = " ".repeat(text.len());
            std::mem::replace(text, empty)
        };
        let number = margin(&mut number).fg(theme::SECONDARY);
        let sign = margin(&mut sign).fg(color).bold();
        line.spans
            .splice(0..0, [decoration(number), decoration(sign)]);
        line
    });
    text.collect()
}

/// An empty text is still a line.
fn plain(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    let mut lines = wrap_lines(text, width, Style::new());
    if lines.is_empty() {
        lines.push(Line::default());
    }
    lines.into_iter().map(|line| line.style(style)).collect()
}

/// Whether these are words that changed within a line.
fn is_changed(span: &Span<'_>) -> bool {
    [Some(theme::ADDED_WORD), Some(theme::REMOVED_WORD)].contains(&span.style.bg)
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::app::tests::reviewing;
    use crate::review::{Kind, Reviewing};
    use crate::theme::{self, Color, Mode};
    use crate::view::tests::sized;
    use choreographer_core::assignment::{Fit, Misfit};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::{Buffer, Cell};
    use ratatui::style::Modifier;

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

    /// A review of this change, with the cursor on the file.
    fn changing(file: &str, hunk: &str) -> App {
        let mut app = reviewing();
        let id = app.assignments[0].id;
        let mut review = app.reviews[&id].review.clone();
        review.diff = format!("diff --git a/{file} b/{file}\n{hunk}");
        let mut reviewing = Reviewing::new(review, "Done", &[], &[]);
        reviewing.move_to_file(true);
        app.reviews.insert(id, reviewing);
        app
    }

    fn drawn(app: &App, width: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, 40)).unwrap();
        terminal
            .draw(|frame| crate::view::draw(frame, app))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    /// The cells of the first place with this text.
    fn cells<'a>(buffer: &'a Buffer, text: &str) -> &'a [Cell] {
        let symbols: Vec<_> = text.chars().map(String::from).collect();
        let mut places = buffer.content.windows(symbols.len());
        let place = places.find(|cells| cells.iter().zip(&symbols).all(|(c, s)| c.symbol() == s));
        place.unwrap_or_else(|| panic!("{text} is not in {buffer:?}"))
    }

    fn colors(buffer: &Buffer, text: &str) -> (Color, Color) {
        let cells = cells(buffer, text);
        let colors = (cells[0].fg, cells[0].bg);
        let same = cells.iter().all(|cell| (cell.fg, cell.bg) == colors);
        assert!(same, "{text} has several colors: {cells:?}");
        colors
    }

    const SAVE: &str = "@@ -4,3 +4,3 @@\n fn other() {\n-\tsave(\"größe\", 12);\n+\tsave(\"größe\", 345);\n+\tlet all = 6;";

    #[test]
    fn code_has_colors_on_the_background_of_its_change() {
        let app = changing("src/a.rs", SAVE);
        let buffer = drawn(&app, 160);
        let color = |kind| theme::syntax(kind);
        use choreographer_syntax::Kind::{Function, Keyword, Literal, String};
        assert_eq!(colors(&buffer, "fn").0, color(Keyword));
        for (text, expected) in [
            ("save", (color(Function), theme::REMOVED_LINE)),
            ("\"größe\"", (color(String), theme::REMOVED_LINE)),
            ("12", (color(Literal), theme::REMOVED_WORD)),
            ("345", (color(Literal), theme::ADDED_WORD)),
            ("let", (color(Keyword), theme::ADDED_LINE)),
            ("- ", (theme::REMOVED, theme::REMOVED_LINE)),
        ] {
            assert_eq!(colors(&buffer, text), expected, "{text}");
        }
        // Without a known language, only the change has colors.
        let buffer = drawn(&changing("src/a.txt", SAVE), 160);
        assert_eq!(colors(&buffer, "save"), (theme::TEXT, theme::REMOVED_LINE));
        assert_eq!(colors(&buffer, "345"), (theme::TEXT, theme::ADDED_WORD));
    }

    #[test]
    fn the_cursor_is_visible_on_the_whole_line() {
        let mut app = changing("src/a.rs", SAVE);
        let id = app.assignments[0].id;
        app.reviews.get_mut(&id).unwrap().move_by(3);
        for (mode, marks) in [(Mode::Full, 0), (Mode::Basic, 1), (Mode::None, 1)] {
            let mut buffer = drawn(&app, 160);
            assert_eq!(colors(&buffer, "save").1, theme::CURSOR);
            assert_eq!(colors(&buffer, "12").1, theme::CURSOR_WORD);
            mode.apply(&mut buffer);
            for text in ["save(\"größe\", ", "12", ");      "] {
                let cells = cells(&buffer, text).iter();
                let marked = cells.filter(|c| c.modifier.contains(Modifier::REVERSED));
                assert_eq!(marked.count(), marks * text.chars().count(), "{text}");
            }
        }
    }

    #[test]
    fn with_few_colors_only_the_change_is_visible() {
        for mode in [Mode::Basic, Mode::None] {
            // The same without colors for the code.
            let [mut code, mut text] =
                ["src/a.rs", "src/a.zz"].map(|file| drawn(&changing(file, SAVE), 160));
            mode.apply(&mut code);
            mode.apply(&mut text);
            for (code, text) in code.content.iter().zip(&text.content) {
                assert_eq!((code.fg, code.bg), (text.fg, text.bg));
                assert_eq!(code.modifier, text.modifier);
            }
            let is_bold = |text| {
                let modifier = cells(&code, text)[0].modifier;
                modifier.contains(Modifier::BOLD)
            };
            assert!(is_bold("345") && is_bold("+ ") && !is_bold("save"));
        }
        let mut buffer = drawn(&changing("src/a.rs", SAVE), 160);
        Mode::Basic.apply(&mut buffer);
        let [removed, added] = ["save", "let"].map(|text| colors(&buffer, text));
        assert_ne!(removed, added);
    }

    #[test]
    fn a_long_line_keeps_its_colors_when_it_wraps() {
        let string = format!("\"{}\"", "\t日本 größe".repeat(12));
        let hunk = format!("@@ -4 +4 @@\n+\tlet name = {string};\n+\tlet z = 1;");
        for file in ["src/a.rs", "src/a.zz"] {
            let app = changing(file, &hunk);
            let reviewing = &app.reviews[&app.assignments[0].id];
            let is_added = |index: &usize| reviewing.rows[*index].kind == Kind::Added;
            let index = (0..reviewing.rows.len()).find(is_added).unwrap();
            let text = &reviewing.rows[index].text;
            for width in [9, 20, 33, 60, 500] {
                let lines = super::row_lines(&app, reviewing, index, width);
                let wrapped = super::wrap(text, width - super::MARGIN);
                assert_eq!(lines.len(), wrapped.len());
                let mut colored = String::new();
                for (line, wrapped) in lines.iter().zip(&wrapped) {
                    let spans = &line.spans[2..];
                    let shown: String = spans.iter().map(|span| &*span.content).collect();
                    assert_eq!(shown, *wrapped, "the text is the same as before");
                    let color = theme::syntax(choreographer_syntax::Kind::String);
                    let strings = spans.iter().filter(|span| span.style.fg == Some(color));
                    colored.extend(strings.map(|span| &*span.content));
                }
                let expected = if file.ends_with("rs") { &*string } else { "" };
                assert_eq!(colored, expected.replace('\t', "    "));
            }
        }
    }

    #[test]
    fn code_sends_nothing_to_the_terminal() {
        let hunk = "@@ -4 +4 @@\n+let a = \"\u{1b}[31m\u{7}\u{202e}x\u{9b}\";\u{0}";
        let buffer = drawn(&changing("src/a.rs", hunk), 160);
        let mut symbols = buffer.content.iter().flat_map(|cell| cell.symbol().chars());
        assert!(!symbols.any(choreographer_core::text::is_unsafe));
    }
}
