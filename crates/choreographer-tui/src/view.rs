//! Drawing the TUI.

mod advice;
mod approach;
mod attached;
mod board;
mod borders;
mod chat;
mod choice;
mod code;
mod decision;
mod details;
mod dimmed;
mod draft;
mod elapsed;
mod files;
pub mod find;
mod glide;
mod graph;
mod handed_over;
mod help;
mod ideas;
mod idle;
mod instructions;
mod model;
mod models;
mod opening;
pub mod output;
mod paused;
mod permissions;
mod picture;
mod plan;
mod pointed;
mod preview;
mod progress;
mod question;
mod ready;
mod related;
pub mod review;
mod reviewed;
mod seen;
mod sentence;
mod settled;
mod slide;
mod so_far;
pub mod state;
mod status;
mod steer;
mod style;
mod themes;
mod usage;
mod who;

use self::question::question_lines;
use crate::app::architect::is_for_architect;
use crate::app::choosing::Asked;
use crate::app::focus_mode;
use crate::app::help::Help;
use crate::app::related::Row;
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Connection, Selection, View};
use crate::choice::Writing;
use crate::form::{Form, Purpose};
use crate::mouse::{Area, Hits, Target};
use crate::panes::{self, Columns, Pane, Place};
use crate::scroll::Follow;
use crate::selection::{Key, Region, decoration, is_decoration, line_break};
use crate::signs;
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::graph::listed;
use choreographer_core::search;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use std::cell::RefCell;

/// Tasks and work are marked with this symbol when they are selected.
const SELECTED: &str = "\u{258c}";

/// Marks a text that the user has not sent.
const UNSENT: &str = "\u{270e}";

/// The activity matters more than a long list of runs.
const USAGE_RUNS: usize = 8;

/// Shown if a text has more lines than fit.
const MORE: Hint = ("page up/down", texts::key_hints::SCROLL);

pub fn draw(frame: &mut Frame<'_>, app: &App) {
    theme::draw_with(app.shown_theme().clone());
    app.elapsed.start_frame();
    draw_screen(frame, app);
    signs::draw(frame.buffer_mut(), app);
    crate::elapsed::settle(frame.buffer_mut(), app);
    pointed::draw_linked(frame, app);
    pointed::draw_pointed(frame, app);
}

fn draw_screen(frame: &mut Frame<'_>, app: &App) {
    app.hits.borrow_mut().clear();
    app.selecting.borrow_mut().start_frame();
    app.trail.is_drawn.set(false);
    let tasks = app.plan.graph.tasks.iter();
    app.markdown.know_tasks(tasks.map(|task| task.id));
    app.markdown.start_frame();
    app.previews.start_frame();
    app.picture.start_frame();
    app.animations.start_frame();
    app.focus_mode.start_frame();
    app.bars.start_frame();
    app.talks().for_each(|talk| talk.appearing.start_frame());
    let base = Style::new().fg(theme::TEXT).bg(theme::BACKGROUND);
    let area = frame.area();
    frame.buffer_mut().set_style(area, base);
    app.panes.columns.set(Columns::of(frame.area().width));
    let (message, _) = footer_message(app, area);
    let footer_height = message.len().max(1) as u16;
    let is_complete = app.help == Help::Complete;
    if is_complete || app.covers_panes() {
        app.slides.stop(&app.panes);
    }
    if is_complete || !app.board.is_open() {
        app.glides.stop();
        app.hits.borrow_mut().forget_cards();
    }
    if is_complete {
        let [header, paused, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(paused::height(app)),
            Constraint::Fill(1),
            Constraint::Length(footer_height),
        ])
        .areas(frame.area());
        status::draw_header(frame, app, header);
        paused::draw(frame, app, paused);
        help::draw_help(frame, app, body);
        draw_footer(frame, app, footer);
        find::draw_find(frame, app);
        decision::draw_box(frame, app);
        return;
    }
    if let Some(failed) = &app.opening.failed {
        app.slides.stop(&app.panes);
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(footer_height),
        ])
        .areas(area);
        status::draw_header(frame, app, header);
        opening::draw_failed(frame, app, failed, body);
        draw_footer(frame, app, footer);
        help::current::draw_current(frame, app);
        themes::draw_themes(frame, app);
        decision::draw_box(frame, app);
        return;
    }
    let status = status::Status::new(app, frame.area());
    // With three panes, the box for messages is part of the conversation.
    let message_height = match message_form(app) {
        _ if app.panes.columns.get() == Columns::Three && !app.covers_panes() => 0,
        // It is below the conversation about the idea.
        _ if app.ideas.is_open() => 0,
        None => 1,
        Some((form, has_focus)) => {
            let above = paused::height_above(app, frame.area().width);
            form_height(app, form, has_focus, frame.area()) + above
        }
    };
    // Usually they are in the middle pane.
    let notes = if app.shows_details() {
        Vec::new()
    } else {
        notes(app)
    };
    let [
        header,
        paused,
        needs,
        notices,
        now,
        hint,
        panes,
        unsent,
        line,
        footer,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(paused::height(app)),
        Constraint::Length(status.needs.height),
        Constraint::Length(status.notice_height),
        Constraint::Length(status.now.height),
        Constraint::Length(match permissions::has_hint(app, frame.area()) {
            true => 1,
            false => instructions::height(app, frame.area()),
        }),
        Constraint::Fill(1),
        Constraint::Length(notes.len() as u16),
        Constraint::Length(message_height),
        Constraint::Length(footer_height),
    ])
    .areas(frame.area());

    status::draw_header(frame, app, header);
    paused::draw(frame, app, paused);
    status::draw_status(frame, app, &status, [needs, notices, now]);
    instructions::draw(frame, app, hint);
    permissions::draw_hint(frame, app, hint);
    if app.board.is_open() {
        board::draw_board(frame, app, panes);
    } else if app.spent.is_open() {
        usage::draw_usage(frame, app, panes);
    } else if app.ideas.is_open() {
        ideas::draw_ideas(frame, app, panes);
    } else {
        draw_panes(frame, app, panes);
    }
    draw_notes(frame, app, notes, unsent);
    // With three panes, it is below the conversation.
    if message_height > 0 {
        draw_message(frame, app, line);
    }
    draw_footer(frame, app, footer);
    help::current::draw_current(frame, app);
    ready::draw_ready(frame, app);
    find::draw_find(frame, app);
    themes::draw_themes(frame, app);
    permissions::draw_list(frame, app);
    files::draw_files(frame, app);
    decision::draw_box(frame, app);
    app.hits.borrow_mut().add_links(frame.buffer_mut());
}

fn draw_panes(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.slides
        .advance(&app.panes, frame.area().as_size(), &app.animations);
    let sheets = slide::draw_sheets(frame, app, area);
    let places = app.panes.places();
    let columns = app.panes.columns.get();
    let (tasks, planner) = app.panes.settled_widths();
    let widths = places.iter().map(|place| match (place.shown, columns) {
        (Pane::Tasks, Columns::Two | Columns::Three) => Constraint::Length(tasks),
        (Pane::Planner, Columns::Three) => Constraint::Length(planner),
        _ => Constraint::Fill(1),
    });
    let areas = Layout::horizontal(widths).spacing(panes::GAP).split(area);
    let mut all_keys = Vec::new();
    for (place, area) in places.iter().zip(areas.iter()) {
        let inner = draw_frame(frame, app, place, *area);
        let hint = match place.shown {
            Pane::Tasks => plan::draw_tasks(frame, app, inner),
            Pane::Details => details::draw_details(frame, app, inner),
            Pane::Planner => chat::draw_planner(frame, app, inner),
        };
        all_keys.push((place, *area, hint.is_some()));
    }
    // Some keys depend on what is visible, so everything else is drawn before.
    for (place, area, has_more) in all_keys {
        let mut room = area.width;
        if place.tabs.contains(&Pane::Details) {
            room -= draw_usage(frame, app, area).min(room);
        }
        draw_keys(
            frame,
            app,
            area,
            room,
            &pane_hints(app, place.shown, has_more),
        );
    }
    borders::draw_borders(frame, app, &areas);
    let sheets = slide::lay_over(frame, app, area, sheets);
    let shown = places.iter().map(|place| place.shown);
    let panes: Vec<_> = shown.zip(areas.iter().copied()).collect();
    dimmed::draw(frame, app, &panes, &sheets);
}

/// Draws the background and the title of a pane, and returns what is inside.
fn draw_frame(frame: &mut Frame<'_>, app: &App, place: &Place, area: Rect) -> Rect {
    let has_focus = app.active_pane() == place.shown;
    let inner = draw_background(frame, area, has_focus);
    let mut hits = app.hits.borrow_mut();
    hits.add_area(area, Area::Pane(place.shown));
    // The last column stays free.
    let line = Rect::new(area.x, area.y, area.width.saturating_sub(1), 1);
    let line = borders::draw_toggles(frame, app, &mut hits, place.shown, line);
    let mut x = line.x + 1;
    for pane in &place.tabs {
        let name = format!("{} {pane:?}", pane.number());
        let is_shown = *pane == place.shown;
        // A pane of its own needs no switch, only a title.
        let tab = match (place.tabs.len(), has_focus) {
            (1, true) => vec![style::focused_title(&name)],
            (1, false) => vec![format!(" {name} ").fg(theme::TEXT).bold()],
            _ => style::switch(None, &name, is_shown),
        };
        let button = Rect::new(x, area.y, style::width(&tab), 1).intersection(line);
        x += style::width(&tab) + 1;
        if !button.is_empty() {
            hits.add(button, Target::Pane(*pane));
            frame.render_widget(Line::from(tab), button);
        }
    }
    let mut end = line.right();
    for (key, name) in [('b', texts::buttons::BOARD), ('u', texts::buttons::USAGE)] {
        let target = Target::Key(KeyCode::Char(key).into());
        // Both places are always there. The place does not depend on the panes that slide.
        let is_here = match key {
            'b' => area.x == frame.area().x,
            _ => place.tabs.contains(&Pane::Details),
        };
        let text = style::action(&key.to_string(), name);
        let width = style::width(&text);
        let start = end.saturating_sub(width);
        if is_here && x <= start {
            let button = Rect::new(start, area.y, width, 1);
            hits.add(button, target);
            frame.render_widget(Line::from(text), button);
            end = start.saturating_sub(1);
        }
    }
    let model = model::of_planner(app).filter(|_| place.shown == Pane::Planner);
    if let Some(model) = model.map(|model| format!(" {model} ").fg(theme::SECONDARY)) {
        let width = model.width() as u16;
        if x + width < end {
            frame.render_widget(model, Rect::new(x, area.y, width, 1));
            x += width + 1;
        }
    }
    // Everything else in the title is more important.
    if app.can_dim() && place.tabs.contains(&Pane::Details) {
        let text = style::toggle("Z", texts::buttons::FOCUS_MODE, app.focus_mode.is_on());
        let width = style::width(&text);
        let start = end.saturating_sub(width);
        if x <= start {
            let button = Rect::new(start, area.y, width, 1);
            hits.add(button, Target::Key(focus_mode::KEY.into()));
            frame.render_widget(Line::from(text), button);
        }
    }
    inner
}

/// Paints a pane with a band for its title, and returns the area for its content. The column on
/// the left and the one for the scrollbar on the right stay free, and a line below for hints.
fn draw_background(frame: &mut Frame<'_>, area: Rect, has_focus: bool) -> Rect {
    let (pane, title, line) = if has_focus {
        (theme::PANE_FOCUSED, theme::TITLE_FOCUSED, "\u{2501}")
    } else {
        (theme::PANE, theme::TITLE, "\u{2500}")
    };
    frame
        .buffer_mut()
        .set_style(area, Style::new().bg(pane).fg(theme::TEXT));
    // The line has the color of the band, so it is only visible in a terminal without shades.
    let band = Rect::new(area.x, area.y, area.width, area.height.min(1));
    let line = line.repeat(area.width.into());
    frame.render_widget(Line::styled(line, Style::new().fg(title).bg(title)), band);
    area.inner(Margin::new(1, 1))
}

/// An area with the free column on its left, for lines that fill the whole width of a pane.
fn from_edge(area: Rect) -> Rect {
    let left = area.x.min(1);
    Rect::new(area.x - left, area.y, area.width + left, area.height)
}

/// Draws lines. The background of a line also fills the rest of its row, up to the edge of the
/// pane. The band of a section title begins at the other edge, unless something is before the title.
fn draw_rows(frame: &mut Frame<'_>, lines: Vec<Line<'_>>, area: Rect) {
    let wide = Rect::new(area.x, area.y, area.width + 1, area.height);
    let wide = wide.intersection(frame.area());
    for (row, line) in wide.rows().zip(&lines) {
        if let Some(background) = line.style.bg {
            let has_lead = line.spans.first().is_some_and(is_decoration);
            let row = match background == theme::SECTION && !has_lead {
                true => from_edge(row),
                false => row,
            };
            frame
                .buffer_mut()
                .set_style(row, Style::new().bg(background));
        }
    }
    frame.render_widget(Paragraph::new(lines), area);
}

/// Shows which part of `count` lines is visible, in the free column next to an area, and records
/// it so that the mouse can move it. Draws nothing if everything is visible.
fn draw_scrollbar(
    frame: &mut Frame<'_>,
    hits: &RefCell<Hits>,
    scrolled: Scrolled,
    area: Rect,
    [first, visible, count]: [usize; 3],
) {
    let bar = Rect::new(area.right(), area.y, 1, area.height).intersection(frame.area());
    let mut hits = hits.borrow_mut();
    let handle = hits.scrollbars.add(scrolled, bar, first, visible, count);
    let Some((start, size, is_held)) = handle else {
        return;
    };
    hits.add(bar, Target::Scrollbar(scrolled));
    let handle = if is_held {
        theme::TEXT
    } else {
        theme::SCROLLBAR
    };
    for (index, position) in bar.positions().enumerate() {
        let (symbol, color) = if (start..start + size).contains(&index) {
            ("\u{2590}", handle)
        } else {
            ("\u{2595}", theme::LINE)
        };
        frame.buffer_mut()[position]
            .set_symbol(symbol)
            .set_fg(color);
    }
}

/// Shows the keys of a pane in the first `room` columns of its last line.
fn draw_keys(frame: &mut Frame<'_>, app: &App, area: Rect, room: u16, hints: &[Hint]) {
    if area.is_empty() {
        return;
    }
    let line = Rect::new(area.x + 1, area.bottom() - 1, room.saturating_sub(2), 1);
    draw_hints(frame, app, hints, line.intersection(area), Target::Key);
}

/// Draws as many hints as fit completely, as buttons.
fn draw_hints(
    frame: &mut Frame<'_>,
    app: &App,
    hints: &[Hint],
    area: Rect,
    target: fn(KeyEvent) -> Target,
) {
    let mut x = area.x;
    for (name, text) in hints {
        let keys = sentence::keys(name);
        let hint = match keys.as_slice() {
            [_] => style::action(name, text),
            // Each key is a button, and the text belongs to all of them.
            several => {
                let keys = several.iter();
                let keys =
                    keys.flat_map(|(name, _)| [style::key(name).bg(theme::BUTTON), " ".into()]);
                keys.chain([text.fg(theme::SECONDARY)]).collect()
            }
        };
        let width = style::width(&hint);
        // Half a hint is worse than none.
        if x + width > area.right() {
            continue;
        }
        let place = Rect::new(x, area.y, width, 1).intersection(area);
        let mut start = x;
        for (name, key) in &keys {
            let size = match keys.len() {
                1 => width,
                _ => style::width(&[style::key(name)]),
            };
            let button = Rect::new(start, area.y, size, 1).intersection(area);
            app.hits.borrow_mut().add(button, target(*key));
            start += size + 1;
        }
        frame.render_widget(Line::from(hint), place);
        x += width + 1;
    }
}

/// Shows what the whole project used if there are no limits of a subscription, in the last line of
/// the middle pane, where it takes no space from anything but keys. Returns how much it takes.
fn draw_usage(frame: &mut Frame<'_>, app: &App, area: Rect) -> u16 {
    let Some(usage) = app.project.as_ref().map(|project| project.usage) else {
        return 0;
    };
    if usage.total.is_empty() || app.limits.are_known() {
        return 0;
    }
    let mut text = format!(" usage {} ", usage.total);
    if !usage.planner.is_empty() {
        text = format!(" usage {}, planner {} ", usage.total, usage.planner);
    }
    let width = text.len() as u16;
    // The most important key needs some room, too.
    if area.height < 2 || area.width < width + 17 {
        return 0;
    }
    let place = Rect::new(area.right() - width - 1, area.bottom() - 1, width, 1);
    frame.render_widget(Line::from(text.fg(theme::SECONDARY)), place);
    width
}

/// Draws the end of a text that grows, or what the user scrolled back to. Every entry has a
/// number that grows and never changes.
fn draw_growing(
    frame: &mut Frame<'_>,
    app: &App,
    entries: Vec<(i64, Vec<Line<'static>>)>,
    follow: &Follow,
    area: Rect,
) -> Option<&'static str> {
    let sizes: Vec<_> = entries
        .iter()
        .map(|(id, lines)| (*id, lines.len()))
        .collect();
    let first = follow.first(&sizes, area.height as usize);
    let lines: Vec<_> = entries.into_iter().flat_map(|(_, lines)| lines).collect();
    let place = (Region::Details, Scrolled::Output);
    draw_text(frame, app, place, &sizes, first, area, |range| {
        lines[range].to_vec()
    })
}

/// Like [`draw_lines`], for a text that the mouse can select.
fn draw_selectable(
    frame: &mut Frame<'_>,
    app: &App,
    region: Region,
    lines: &[Line<'static>],
    first: usize,
    area: Rect,
) -> Option<&'static str> {
    draw_text(
        frame,
        app,
        (region, Scrolled::Details),
        &[(0, lines.len())],
        first,
        area,
        |range| lines[range].to_vec(),
    )
}

/// Draws a text that the mouse can select. `entries` have a number that never changes and a count
/// of lines, and `lines` builds the lines that are needed.
fn draw_text(
    frame: &mut Frame<'_>,
    app: &App,
    (region, scrolled): (Region, Scrolled),
    entries: &[(i64, usize)],
    first: usize,
    area: Rect,
    lines: impl FnOnce(std::ops::Range<usize>) -> Vec<Line<'static>>,
) -> Option<&'static str> {
    let height = area.height as usize;
    let count: usize = entries.iter().map(|(_, lines)| lines).sum();
    let range = (app.selecting.borrow()).window(region, entries, first, height);
    let start = range.start;
    let keys = entries
        .iter()
        .flat_map(|(id, lines)| (0..*lines).map(|line| (*id, line)));
    let keys = keys.skip(start);
    let lines: Vec<_> = keys.zip(lines(range)).collect();
    draw_recorded(frame, app, region, &lines, first - start, area);
    draw_scrollbar(frame, &app.hits, scrolled, area, [first, height, count]);
    (count > height).then_some(MORE.0)
}

/// Draws lines from `first` on, and records all of them for the mouse.
fn draw_recorded(
    frame: &mut Frame<'_>,
    app: &App,
    region: Region,
    lines: &[(Key, Line<'static>)],
    first: usize,
    area: Rect,
) {
    let visible = lines.iter().skip(first).take(area.height.into());
    draw_rows(frame, visible.map(|(_, line)| line.clone()).collect(), area);
    let mut selecting = app.selecting.borrow_mut();
    selecting.record(frame.buffer_mut(), region, area, lines, first);
}

/// Where a text starts that is read from its start. This also limits how far one can scroll.
fn from_top(lines: usize, scroll: &std::cell::Cell<usize>, area: Rect) -> usize {
    let hidden = lines.saturating_sub(area.height as usize);
    scroll.set(scroll.get().min(hidden));
    scroll.get()
}

/// Shows for a moment that a line is what the user has opened from the search.
fn mark(line: &mut Line<'static>) {
    let spans = std::mem::take(&mut line.spans).into_iter();
    line.spans = spans.map(|span| span.bg(theme::SELECTED)).collect();
    line.style = line.style.bg(theme::SELECTED);
}

/// Marks the line that the user has opened from the search, if it is one of these kinds. Returns
/// it when the text has to be scrolled there.
fn mark_place(app: &App, lines: &mut [Line<'static>], kinds: &[search::Kind]) -> Option<usize> {
    let place = app.place.as_ref()?;
    let place = Some(place).filter(|place| kinds.contains(&place.kind))?;
    let index = place.line(lines)?;
    let is_new = place.arrive((app.clock)());
    if place.is_marked((app.clock)()) {
        mark(&mut lines[index]);
    }
    is_new.then_some(index)
}

/// What the runs of an assignment used, once one has ended. With a subscription, an amount would
/// look like a bill.
fn usage(app: &App, assignment: &Assignment) -> Option<String> {
    if assignment.usage.is_empty() || app.limits.are_known() {
        return None;
    }
    let hidden = assignment.runs.len().saturating_sub(USAGE_RUNS);
    let runs = assignment.runs[hidden..].iter().map(ToString::to_string);
    let mut runs: Vec<_> = runs.collect();
    if hidden > 0 {
        runs.insert(0, format!("{hidden} earlier"));
    }
    let tasks = assignment.group.iter().map(|member| &member.task);
    // Nobody knows the share of a single one.
    let together = match assignment.group.is_empty() {
        true => String::new(),
        false => format!(" for tasks {} together", listed(tasks)),
    };
    Some(format!(
        "{}{together} ({})",
        assignment.usage,
        runs.join(", ")
    ))
}

/// Marks all lines of a text with a bar, whose color has a meaning. It takes two columns.
fn with_bar(mut lines: Vec<Line<'static>>, color: theme::Color) -> Vec<Line<'static>> {
    for line in &mut lines {
        line.spans.insert(0, decoration("\u{258e} ".fg(color)));
    }
    lines
}

/// Puts something before the first line of a text, and moves the others as far to the right.
fn with_lead(mut lines: Vec<Line<'static>>, lead: Span<'static>) -> Vec<Line<'static>> {
    let empty = " ".repeat(lead.width());
    let mut lead = Some(lead);
    for line in &mut lines {
        let lead = lead.take().unwrap_or_else(|| empty.clone().into());
        line.spans.insert(0, decoration(lead));
    }
    lines
}

fn is_to_agent(purpose: &Purpose) -> bool {
    matches!(purpose, Purpose::Message | Purpose::Idea(_))
}

/// What the user can write in an empty box for messages. It fits into the pane of the planner in a
/// terminal with 120 columns.
fn invitation(app: &App, purpose: &Purpose) -> &'static str {
    match (purpose, app.has_architect()) {
        (Purpose::Idea(None), true) => texts::text_boxes::INVITE_IDEA_OR_ARCHITECT,
        (Purpose::Idea(None), false) => texts::text_boxes::INVITE_IDEA,
        (Purpose::Idea(Some(_)), true) => texts::text_boxes::INVITE_ABOUT_IDEA_OR_ARCHITECT,
        (Purpose::Idea(Some(_)), false) => texts::text_boxes::INVITE_ABOUT_IDEA,
        (_, true) => texts::text_boxes::INVITE_PLANNER_OR_ARCHITECT,
        (_, false) => texts::text_boxes::INVITE_PLANNER,
    }
}

fn form_title(app: &App, form: &Form) -> String {
    if is_for_architect(form) {
        return texts::text_boxes::TITLE_FOR_ARCHITECT.into();
    }
    // What is written already says who gets it.
    if app.has_architect() && form.is_empty() && is_to_agent(&form.purpose) {
        return format!(" {} ", invitation(app, &form.purpose));
    }
    match &form.purpose {
        Purpose::Message => texts::text_boxes::INVITE_PLANNER.into(),
        Purpose::Idea(None) => texts::text_boxes::INVITE_IDEA.into(),
        Purpose::Idea(Some(_)) => texts::text_boxes::INVITE_ABOUT_IDEA.into(),
        Purpose::Comment {
            assignment,
            row,
            place,
            ..
        } => {
            let reviewing = app.reviews.get(assignment);
            let has_comment = reviewing.is_some_and(|r| r.comments.contains_key(row));
            let or = if has_comment {
                ", or nothing to remove it"
            } else {
                ""
            };
            format!(" Your comment on {place}{or} ")
        }
        Purpose::Changes { assignment, .. } => {
            let name = app.name(*assignment);
            format!(" What must change in {name}? Comments are sent too ")
        }
        Purpose::Approach { assignment, .. } => {
            let name = app.name(*assignment);
            format!(" What has to be different in {name}? ")
        }
        Purpose::Rejection { .. } => texts::text_boxes::TITLE_REJECTION.into(),
        Purpose::RejectWork { assignment } => {
            let name = app.name(*assignment);
            format!(" Why reject {name}? You can leave it empty ")
        }
        Purpose::Hold { task } => {
            format!(" Why put task {} on hold? You can leave it empty ", task.0)
        }
        Purpose::Pause { assignment } => {
            let name = app.name(*assignment);
            format!(" Why pause {name}? You can leave it empty ")
        }
        Purpose::Worker { assignment } => {
            format!(" Write to the worker of {} ", app.name(*assignment))
        }
        Purpose::Title => texts::text_boxes::TITLE_NEW_TASK.into(),
        Purpose::Description { title } => format!(" {title}: what has to be done? "),
        Purpose::Answer {
            asked,
            topic,
            writing,
        } => {
            let what = match writing {
                Writing::Own => "answer",
                Writing::Comment => "comment",
            };
            let count = app.choosing().map_or(1, |kept| kept.choice.topics().len());
            let which = match count {
                1 => String::new(),
                _ => format!(", question {} of {count}", topic + 1),
            };
            let planner = match asked {
                Asked::Idea(..) => "the agent",
                _ => "the planner",
            };
            let whom = asked.work().map_or(planner.into(), |work| app.name(work));
            let also = match (asked, count, writing) {
                (Asked::Approach(..), 1, Writing::Own) => ". It approves the approach",
                _ => "",
            };
            format!(" Your {what} for {whom}{which}{also} ")
        }
    }
}

/// How much of an area a form needs. What it is about stays visible, if there is room.
fn form_height(app: &App, form: &Form, has_focus: bool, area: Rect) -> u16 {
    let width = area.width.saturating_sub(2);
    // The box in which the user writes needs the space more.
    let most = if has_focus || app.form.is_none() {
        area.height * 2 / 5
    } else {
        0
    };
    let most = most.max(3).min(area.height);
    let text = form.editor.height(width);
    let rows = attached::height(app, form, width, most.saturating_sub(2), text) as u16;
    let about = steer::outlook(app, form, width).len() as u16;
    rows.saturating_add(about + 2).min(most)
}

/// Draws a text box. Only the one with the focus has a cursor and a strong edge and title.
fn draw_form(frame: &mut Frame<'_>, app: &App, form: &Form, has_focus: bool, area: Rect) {
    let (background, edge) = match has_focus {
        true => (theme::INPUT, form_color(form)),
        false => (theme::RAISED, theme::LINE),
    };
    frame
        .buffer_mut()
        .set_style(area, Style::new().bg(background).fg(theme::TEXT));
    for row in area.rows() {
        frame.render_widget(
            SELECTED.fg(edge),
            Rect { width: 1, ..row }.intersection(row),
        );
    }
    let inner = area.inner(Margin::new(1, 1));
    let title = Rect {
        height: area.height.min(1),
        y: area.y,
        ..inner
    };
    let width = usize::from(title.width);
    let spans = match form.over {
        _ if !has_focus => {
            let mut spans = vec![
                format!(" {} ", texts::text_boxes::TITLE_UNSENT)
                    .fg(theme::HEADING)
                    .bold(),
            ];
            let start = style::width(&spans);
            let button = style::action("m", texts::key_hints::CONTINUE);
            let place = Rect::new(title.x + start, title.y, style::width(&button), 1);
            let key = KeyCode::Char('m').into();
            let mut hits = app.hits.borrow_mut();
            hits.add(place.intersection(title), Target::Key(key));
            spans.extend(button);
            spans
        }
        Some(reason) => vec![cut(&format!(" {reason} "), width).fg(theme::FAILED).bold()],
        None => {
            let title = cut(form_title(app, form).trim(), width.saturating_sub(2));
            let title = Span::styled(format!(" {title} "), style::title(form_color(form)));
            vec![title]
        }
    };
    let used = style::width(&spans);
    frame.render_widget(Line::from(spans), title);
    // An open question gets the keys.
    let has_cursor = has_focus && app.confirming.is_none();
    let mut hints = form_hints(app, form);
    // The keys below mostly have no room for another one, but the title has.
    if let Some(index) = hints.iter().position(|hint| *hint == OWN_EDITOR) {
        let (name, long) = OWN_EDITOR;
        let width = |text| style::width(&style::action(name, text));
        // It may cover the space behind the title.
        let room = (area.right() + 1).saturating_sub(title.x + used);
        let text = [long, texts::key_hints::OWN_EDITOR_SHORT]
            .into_iter()
            .find(|text| width(text) <= room);
        if let Some(text) = text.filter(|_| has_cursor) {
            hints.remove(index);
            let place = Rect::new(
                area.right() - width(text),
                title.y,
                width(text),
                title.height,
            );
            draw_hints(frame, app, &[(name, text)], place, Target::Typed);
        }
    }
    // The cursor cannot be cut off at the edge of the screen.
    let is_moving = form.purpose == Purpose::Message && app.panes.is_moving(Pane::Planner);
    let inner = steer::draw_outlook(frame, app, form, inner);
    let inner = attached::draw(frame, app, form, has_focus, inner);
    let (first, count) = form.editor.draw(frame, inner, has_cursor && !is_moving);
    let (kind, scrolled) = match has_focus {
        true => (Area::Form, Scrolled::Form),
        false => (Area::Draft, Scrolled::Draft),
    };
    let lines = [first, inner.height.into(), count];
    draw_scrollbar(frame, &app.hits, scrolled, inner, lines);
    app.hits.borrow_mut().add_area(area, kind);
    if has_cursor && area.height >= 3 {
        let line = Rect::new(inner.x, area.bottom() - 1, inner.width, 1);
        draw_hints(frame, app, &hints, line, Target::Typed);
    }
}

/// A text that decides about something has the color of the place for decisions, and one for the
/// architect that of the architect.
fn form_color(form: &Form) -> theme::Color {
    match form.purpose {
        _ if is_for_architect(form) => theme::ARCHITECT,
        Purpose::Answer { .. }
        | Purpose::Changes { .. }
        | Purpose::Approach { .. }
        | Purpose::Rejection { .. }
        | Purpose::RejectWork { .. } => theme::NEEDS_YOU,
        _ => theme::ACCENT,
    }
}

/// What is in the place for messages, and whether the user writes there now.
fn message_form(app: &App) -> Option<(&Form, bool)> {
    let form = app.form.as_ref().filter(|form| {
        // Other forms are only there if they have no place of their own.
        let is_beside = app.ideas.is_open() && matches!(form.purpose, Purpose::Answer { .. });
        form.purpose == Purpose::Message || !app.shows_details() && !is_beside
    });
    let draft = || Some((app.draft(&app.message_purpose())?, false));
    form.map(|form| (form, true)).or_else(draft)
}

/// The place for messages to the planner: a line, or a box if there is room.
fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let area = paused::draw_above(frame, app, area);
    if let Some((form, has_focus)) = message_form(app) {
        return draw_form(frame, app, form, has_focus, area);
    }
    let key = KeyCode::Char('m').into();
    app.hits.borrow_mut().add(area, Target::Key(key));
    frame
        .buffer_mut()
        .set_style(area, Style::new().bg(theme::RAISED));
    let mut text = Line::from(vec![
        style::key("m"),
        format!("{}\u{2026}", invitation(app, &app.message_purpose())).fg(theme::SECONDARY),
    ]);
    let place = if area.height >= 3 {
        area.inner(Margin::new(1, 1))
    } else {
        let room = usize::from(area.width).saturating_sub(text.width());
        text.extend(paused::beside(app, room));
        area
    };
    frame.render_widget(text, place);
}

/// An unsent text, and how to continue with it.
struct Note {
    text: String,
    button: Vec<Span<'static>>,
    target: Target,
}

const TO_WORKER: &str = "message to the worker";

/// The unsent texts that belong to what is visible. The message to the planner has a box.
fn notes(app: &App) -> Vec<Note> {
    // Their place is used.
    if app.writes_beside_details() || app.choosing().is_some() {
        return Vec::new();
    }
    let note = |what: &str, form: &Form, key: char| {
        let text = match &form.purpose {
            Purpose::Description { title } => title.clone(),
            _ => form.text(),
        };
        let text = text.trim().lines().next().unwrap_or_default().to_owned();
        Note {
            text: format!("Unsent {what}: {text}"),
            button: style::action(&key.to_string(), texts::key_hints::CONTINUE),
            target: Target::Key(KeyCode::Char(key).into()),
        }
    };
    let mut notes = Vec::new();
    if app.shows_details() {
        if let Some(form) = app.unsent_rejection() {
            let mut note = note("reason to reject", form, 'x');
            note.target = Target::Reject;
            notes.push(note);
        }
        if let Some(reviewing) = app.reviewing() {
            for form in app.unsent_about(reviewing.review.assignment) {
                notes.push(match &form.purpose {
                    // Its note is the same in all views.
                    Purpose::RejectWork { .. } => continue,
                    Purpose::Comment { row, place, .. } => {
                        let what = format!("comment on {place}");
                        let mut note = note(&what, form, 'c');
                        note.target = Target::Row(*row);
                        if *row != reviewing.cursor {
                            note.button = style::button(texts::buttons::GO_TO_COMMENT);
                        }
                        note
                    }
                    Purpose::Worker { .. } => note(TO_WORKER, form, 'w'),
                    _ => note("request for changes", form, 'r'),
                });
            }
        } else if let Some(proposal) = app.shown_proposal() {
            let proposal = proposal.id;
            let form = app.draft(&Purpose::Rejection { proposal });
            notes.extend(form.map(|form| note("reason to reject", form, 'x')));
        } else if let Some(question) = app.shown_question() {
            let id = question.id;
            let mut drafts = app.drafts.iter();
            let form = drafts.find(|draft| {
                matches!(draft.purpose, Purpose::Answer { asked, .. } if asked == Asked::Planner(id))
            });
            let note = form.map(|form| note("answer", form, 'a'));
            notes.extend(
                note.or_else(|| app.has_choice_for(Asked::Planner(id)).then(unsent_choice)),
            );
        } else if matches!(
            app.view(),
            View::Output | View::SoFar | View::Progress | View::Approach | View::Instructions
        ) {
            if let Some(work) = app.work() {
                let assignment = work.id;
                let form = app.draft(&Purpose::Pause { assignment });
                notes.extend(form.map(|form| note("reason to pause", form, 'H')));
                let mut forms = app.unsent_about(work.id);
                let form = forms.find(|form| matches!(form.purpose, Purpose::Approach { .. }));
                notes.extend(form.map(|form| note("comment", form, 'r')));
                let mut forms = app.unsent_about(work.id);
                let form = forms.find(|form| matches!(form.purpose, Purpose::Answer { .. }));
                let note = form.map(|form| note("answer", form, 'a'));
                notes.extend(note.or_else(|| app.has_choice(work.id).then(unsent_choice)));
            }
            notes.extend(
                app.unsent_to_worker()
                    .map(|form| note(TO_WORKER, form, 'w')),
            );
            let hold = app.selected_id().map(|task| Purpose::Hold { task });
            let form = hold.and_then(|purpose| app.draft(&purpose));
            notes.extend(form.map(|form| note("reason to hold", form, 'H')));
        }
    }
    let task = app.draft(&Purpose::Title);
    notes.extend(task.map(|form| note("new task", form, 'n')));
    notes
}

fn unsent_choice() -> Note {
    Note {
        text: texts::text_boxes::UNSENT_CHOICE.into(),
        button: style::action("a", texts::key_hints::CONTINUE),
        target: Target::Key(KeyCode::Char('a').into()),
    }
}

fn draw_notes(frame: &mut Frame<'_>, app: &App, notes: Vec<Note>, area: Rect) {
    for (row, note) in area.rows().zip(notes) {
        let style = Style::new().bg(theme::RAISED).fg(theme::TEXT);
        frame.buffer_mut().set_style(row, style);
        let width = style::width(&note.button);
        let room = usize::from(row.width.saturating_sub(width + 1));
        let text = cut(&format!("{UNSENT} {}", note.text), room);
        let start = Span::raw(&text).width() as u16 + 1;
        let button = Rect::new(row.x + start, row.y, width, 1).intersection(row);
        app.hits.borrow_mut().add(button, note.target);
        frame.render_widget(Line::from(text.fg(theme::NEEDS_YOU)), row);
        frame.render_widget(Line::from(note.button), button);
    }
}

/// Whether the user has left a text about this without sending it.
fn is_unsent(app: &App, selection: Selection) -> bool {
    let work = match selection {
        Selection::Task(task) if app.draft(&Purpose::Hold { task }).is_some() => return true,
        Selection::Task(task) => app.work_on(task).map(|work| work.id),
        Selection::Work(work) => Some(work),
    };
    work.is_some_and(|work| app.unsent_about(work).next().is_some() || app.has_choice(work))
}

/// Breaks text into lines of at most `width` columns, between words if possible.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let lines = wrap_marked(text, width).into_iter();
    lines.map(|(line, _)| line).collect()
}

/// Like [`wrap`], for a text that the mouse can select.
fn wrap_lines(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    let lines = wrap_marked(text, width).into_iter();
    let lines = lines.map(|(line, goes_on)| {
        let mut line = Line::from(Span::styled(line, style));
        // The space at which it was broken is still there.
        line.spans.extend(goes_on.then(|| line_break(false)));
        line
    });
    lines.collect()
}

/// The lines, and whether each goes on in the next one.
fn wrap_marked(text: &str, width: usize) -> Vec<(String, bool)> {
    let columns = |text: &str| Span::raw(text).width();
    let mut lines = Vec::new();
    for line in text.replace('\t', "    ").lines() {
        let mut current = String::new();
        // The columns of `current`. Measuring it again for each word would take long.
        let mut used = 0;
        for word in line.split_inclusive(' ') {
            let needed = columns(word.trim_end());
            if !current.is_empty() && used + needed > width {
                lines.push((std::mem::take(&mut current), true));
                used = 0;
            }
            if used + needed <= width {
                current.push_str(word);
                used += columns(word);
                continue;
            }
            for character in word.chars() {
                let next = columns(character.encode_utf8(&mut [0; 4]));
                let is_full = used + next > width && !current.is_empty();
                if is_full && character != ' ' {
                    lines.push((std::mem::take(&mut current), true));
                }
                current.push(character);
                // Several characters can be one symbol.
                used = columns(&current);
            }
        }
        lines.push((current, false));
    }
    lines
}

/// Cuts a text that has more than `width` columns.
fn cut(text: &str, width: usize) -> String {
    let columns = |text: &str| Span::raw(text).width();
    let mut text = text.replace(char::is_control, " ");
    if columns(&text) > width {
        while !text.is_empty() && columns(&text) >= width {
            text.pop();
        }
        if width > 0 {
            text.push('\u{2026}');
        }
    }
    text
}

/// A key with what it does, such as `("a", "accept")`.
type Hint = (&'static str, &'static str);

/// Opens the text of a box in the user's own editor.
const OWN_EDITOR: Hint = ("ctrl+g", texts::key_hints::OWN_EDITOR);

/// The key with this name, which a click on it presses. See [`sentence::keys`] for several.
fn key(name: &str) -> Option<KeyEvent> {
    let mut characters = name.chars();
    if let (Some(character), None) = (characters.next(), characters.next()) {
        return Some(KeyCode::Char(character).into());
    }
    match name {
        "enter" => Some(KeyCode::Enter.into()),
        "ctrl+g" => Some(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL)),
        "ctrl+j" => Some(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL)),
        "ctrl+u" => Some(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL)),
        "ctrl+v" => Some(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL)),
        "esc" => Some(KeyCode::Esc.into()),
        "tab" => Some(KeyCode::Tab.into()),
        _ => None,
    }
}

/// Whether something above everything else gets the keys.
fn is_covered(app: &App) -> bool {
    let is_list = app.find.is_some()
        || app.ready.is_some()
        || app.theme_list.is_some()
        || app.permission_list.is_some()
        || app.files.is_some()
        || app.help == Help::Short;
    app.confirming.is_some() || is_list
}

/// Shows a message, or the keys that work everywhere. They are buttons, too.
fn draw_footer(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let (lines, hints) = footer_message(app, frame.area());
    if !lines.is_empty() {
        sentence::add_buttons(app, &lines, area);
        frame.render_widget(Paragraph::new(lines), area);
    }
    // The help explains all other keys, so it is always there.
    let is_covered = is_covered(app);
    let has_help = app.form.is_none() && !is_covered && !app.help.is_open();
    let help_width = if has_help { 8 } else { 0 };
    let line = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
    let line = line.intersection(area);
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(help_width)]).areas(line);
    draw_hints(frame, app, &hints, left, Target::Key);
    if has_help {
        frame.render_widget(
            Line::from(style::action("?", texts::key_hints::HELP)),
            right,
        );
        let key = KeyCode::Char('?').into();
        app.hits.borrow_mut().add(right, Target::Key(key));
    }
}

/// The lines at the bottom of a screen, or the keys that are there instead. A notice must be
/// readable, so it can take several lines.
fn footer_message(app: &App, screen: Rect) -> (Vec<Line<'static>>, Vec<Hint>) {
    let quiet = |text: &str| {
        let text = cut(&format!(" {text}"), screen.width.into());
        (vec![Line::from(text.fg(theme::SECONDARY))], Vec::new())
    };
    if app.confirming.is_some() {
        return quiet(texts::notices::ANSWER_FIRST);
    }
    if let Some(copied) = &app.copied {
        let text = cut(&format!(" {copied}"), screen.width.into());
        return (vec![text.fg(theme::DONE).bold().into()], Vec::new());
    }
    if app.notice.is_none()
        && let Some(held) = app.dragging.held()
    {
        // The help keeps its button at the right edge.
        let room = usize::from(screen.width).saturating_sub(9);
        let (text, color) = match held.landing.map(|landing| landing.reason) {
            Some(Some(reason)) => (reason, theme::NEEDS_YOU),
            Some(None) => (texts::notices::RELEASE_TO_MOVE.into(), theme::SECONDARY),
            None => (texts::notices::RELEASE_FOR_NOTHING.into(), theme::SECONDARY),
        };
        let text = cut(&format!(" {text}"), room);
        return (vec![Line::from(text.fg(color))], Vec::new());
    }
    let (message, color) = match &app.notice {
        Some(notice) => (notice.as_str(), theme::FAILED),
        None if app.stop_request.is_some() => (texts::notices::STOPPING, theme::NEEDS_YOU),
        None if app.find.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_SEARCH);
        }
        None if app.ready.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_LIST);
        }
        None if app.theme_list.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_THEMES);
        }
        None if app
            .permission_list
            .as_ref()
            .is_some_and(|list| list.asks.is_some()) =>
        {
            return quiet(texts::notices::ANSWER_FIRST);
        }
        None if app.permission_list.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_LIST);
        }
        None if app.files.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_LIST);
        }
        None if app.form.is_some() => {
            return quiet(texts::notices::KEYS_GO_TO_TEXT_BOX);
        }
        None if app.help == Help::Short => {
            return quiet(texts::notices::KEYS_GO_TO_HELP);
        }
        None if app.help == Help::Complete => return (vec![Line::default()], Vec::new()),
        None => return (Vec::new(), hints(app)),
    };
    let has_help = app.form.is_none() && !app.help.is_open();
    let width = usize::from(screen.width).saturating_sub(if has_help { 10 } else { 1 });
    let mut lines = wrap(message, width);
    let most = usize::from(screen.height / 2).max(2);
    if lines.len() > most {
        let hidden = lines.drain(most - 1..);
        let hidden: usize = hidden.map(|line| line.chars().count()).sum();
        lines.push(format!("... {hidden} more characters"));
    }
    let lines: Vec<_> = lines.iter().map(|line| format!(" {line}")).collect();
    let style = Style::new().fg(color).bold();
    (sentence::lines(app, &lines, style), Vec::new())
}

/// The keys of the text box in which the user writes.
fn form_hints(app: &App, form: &Form) -> Vec<Hint> {
    let list = app.choosing().map(|kept| &kept.choice);
    let is_multiple = list
        .and_then(|list| list.topic())
        .is_some_and(|topic| topic.multiple);
    let enter = match form.purpose {
        Purpose::Answer {
            writing: Writing::Comment,
            ..
        } => texts::key_hints::ADD,
        Purpose::Answer { .. } if is_multiple => texts::key_hints::ADD,
        Purpose::Answer { .. } if list.is_some_and(|list| list.topics().len() > 1) => {
            texts::key_hints::CONTINUE
        }
        Purpose::Answer {
            asked: Asked::Approach(..),
            ..
        } => texts::key_hints::APPROVE,
        Purpose::Title => texts::key_hints::CONTINUE,
        Purpose::Hold { .. } => texts::key_hints::PUT_ON_HOLD,
        Purpose::Pause { .. } => texts::key_hints::PAUSE,
        Purpose::RejectWork { .. } => texts::key_hints::REJECT,
        Purpose::Comment { .. } => texts::key_hints::ADD,
        _ => texts::key_hints::SEND,
    };
    let mut hints = vec![("enter", enter), ("esc", texts::key_hints::LEAVE)];
    if !form.purpose.is_one_line() {
        hints.push(("ctrl+j", texts::key_hints::NEW_LINE));
        hints.push(OWN_EDITOR);
    }
    hints.push(("ctrl+u", texts::key_hints::EMPTY));
    if is_to_agent(&form.purpose) {
        hints.push(("ctrl+v", texts::key_hints::ADD_IMAGE));
    }
    hints
}

/// The keys that work everywhere, the most important first.
fn hints(app: &App) -> Vec<Hint> {
    if let Some(failed) = &app.opening.failed {
        return opening::hints(app, failed);
    }
    let mut hints = Vec::new();
    if app.connection == Connection::DaemonStopped {
        hints.push(("r", texts::key_hints::START_DAEMON));
    }
    if app.decisions().iter().any(|one| !one.is_open) {
        hints.push(("o", texts::key_hints::DECIDE));
    }
    let is_connected = app.connection == Connection::Connected;
    let has_panes = !app.covers_panes();
    // Otherwise the box for messages is visible anyway.
    if is_connected && app.panes.columns.get() == Columns::Three && has_panes {
        hints.push(match app.draft(&Purpose::Message) {
            Some(_) => ("m", texts::key_hints::CONTINUE_MESSAGE),
            None => ("m", texts::key_hints::MESSAGE),
        });
    }
    if has_panes {
        hints.push(("b", texts::key_hints::BOARD));
        hints.push(("u", texts::key_hints::USAGE));
    }
    if !app.ideas.is_open() {
        let name = match app.ideas.waiting() {
            0 => texts::key_hints::IDEAS,
            1 => texts::key_hints::IDEAS_1_WAITS,
            2 => texts::key_hints::IDEAS_2_WAIT,
            3 => texts::key_hints::IDEAS_3_WAIT,
            _ => texts::key_hints::IDEAS_MANY_WAIT,
        };
        if has_panes || app.ideas.waiting() > 0 {
            hints.push(("i", name));
        }
    }
    hints.push(("q", texts::key_hints::LEAVE));
    // There, the key begins an idea.
    if is_connected && !app.ideas.is_open() {
        hints.push(match app.draft(&Purpose::Title) {
            Some(_) => ("n", texts::key_hints::CONTINUE_NEW_TASK),
            None => ("n", texts::key_hints::NEW_TASK),
        });
    }
    if is_connected {
        hints.push(match app.is_running() {
            true => ("p", texts::key_hints::PAUSE),
            false => ("p", texts::key_hints::RESUME),
        });
        if app.waits_for_limit() {
            hints.push(TRY_NOW);
        }
        hints.push(("S", texts::key_hints::STOP));
        if app.new_permissions() > 0 {
            hints.push(("E", texts::key_hints::PERMISSIONS));
        } else if app.new_decisions() > 0 && !app.hits.borrow().shows(Target::Decisions) {
            // The first line has no room for the button.
            hints.push(("E", texts::key_hints::NEW_DECISIONS));
        }
    }
    if has_panes {
        hints.push(("tab", texts::key_hints::NEXT_PANE));
    }
    if app.can_dim() {
        hints.push(match app.focus_mode.is_on() {
            true => ("Z", texts::key_hints::END_FOCUS_MODE),
            false => ("Z", texts::key_hints::FOCUS_MODE),
        });
    }
    hints
}

/// The keys that only work in this pane, or that are about what it shows. This has to be called
/// after everything else was drawn, see [`hold_hint`].
fn pane_hints(app: &App, pane: Pane, has_more: bool) -> Vec<Hint> {
    // All of them go to the text box, to the question or to the list of answers.
    let is_covered = is_covered(app);
    if app.form.is_some() || is_covered || app.choosing().is_some() {
        return Vec::new();
    }
    let mut hints = Vec::new();
    if let Some(verb) = app.linked_verb().filter(|_| app.panes.focused() == pane) {
        hints.extend([
            ("enter", verb),
            ("L", texts::key_hints::NEXT_LINK),
            ("esc", texts::key_hints::LEAVE_LINKS),
        ]);
        return hints;
    }
    let line = app.focused_line().filter(|_| pane == Pane::Tasks);
    if let Some((_, is_open)) = line {
        hints.push(match is_open {
            true => ("enter", texts::key_hints::HIDE_FINISHED),
            false => ("enter", texts::key_hints::SHOW_FINISHED),
        });
    }
    hints.extend(match pane {
        Pane::Details => details_hints(app),
        Pane::Tasks if !app.panes.is_visible(Pane::Details) => {
            let mut hints: Vec<_> = hold_hint(app).into_iter().collect();
            if app.panes.focused() == Pane::Tasks && line.is_none() && app.selection.is_some() {
                hints.push(("enter", texts::key_hints::DETAILS));
            }
            hints
        }
        Pane::Planner => {
            let fresh = app
                .can_start_fresh()
                .then_some(("N", texts::key_hints::START_FRESH));
            let image = app.has_seen(pane).then_some(OPEN_IMAGE);
            fresh.into_iter().chain(image).collect()
        }
        Pane::Tasks => Vec::new(),
    });
    if has_more && pane == Pane::Tasks {
        hints.push(("\u{2191}\u{2193}", texts::key_hints::MORE));
    } else if has_more {
        hints.push(MORE);
    }
    hints
}

/// Works while something waits for the limit of a provider.
const TRY_NOW: Hint = ("R", texts::key_hints::TRY_NOW);

/// Works in the pane with the focus.
const OPEN_IMAGE: Hint = ("I", texts::key_hints::OPEN_IMAGE);

fn details_hints(app: &App) -> Vec<Hint> {
    if app.model_list.is_some() {
        return vec![
            ("\u{2191}\u{2193}", texts::key_hints::MOVE),
            ("enter", texts::key_hints::CHOOSE),
            ("esc", texts::key_hints::KEEP),
        ];
    }
    let mut hints = Vec::new();
    match app.related_row() {
        Some(Row::Task(..)) => hints.push(("enter", texts::key_hints::OPEN_TASK)),
        Some(Row::Fold(_)) => hints.push(("enter", texts::key_hints::MORE_OR_FEWER)),
        Some(Row::Image(_)) => {
            hints.extend([
                ("enter", texts::key_hints::OPEN_IMAGE),
                ("x", texts::key_hints::REMOVE_IMAGE),
            ]);
        }
        None => {}
    }
    // The key belongs to a line of the list as long as that is current.
    let is_free = |hint: &Hint| hint.0 != "enter" || app.focused_line().is_none();
    hints.extend(work_hints(app).into_iter().filter(is_free));
    if let Some((is_shown, _)) = app.graph_finished().filter(|_| app.graph_has_focus()) {
        hints.push(match is_shown {
            true => ("d", texts::key_hints::HIDE_FINISHED),
            false => ("d", texts::key_hints::SHOW_FINISHED),
        });
    }
    if let Some(is_picture) = app.picture_switch().filter(|_| app.graph_has_focus()) {
        hints.push(match is_picture {
            true => ("s", texts::key_hints::SHOW_AS_TEXT),
            false => ("s", texts::key_hints::SHOW_AS_PICTURE),
        });
    }
    if let Some(is_full) = app.graph_fills().filter(|_| app.graph_has_focus()) {
        hints.push(match is_full {
            true => ("f", texts::key_hints::SHOW_PANES),
            false => ("f", texts::key_hints::FILL_WINDOW),
        });
    }
    if app.graph_zooms() {
        hints.push(("+ or -", texts::key_hints::ZOOM));
        if app.graph_view.is_zoomed() {
            hints.push(("=", texts::key_hints::SHOW_ALL));
        }
    }
    hints.extend(hold_hint(app));
    hints.extend(app.model_task().map(|_| ("M", texts::key_hints::MODEL)));
    // The instructions say what applies now.
    if let Some((task, _)) = app.holdable()
        && app.view() == View::Instructions
    {
        hints.push(match app.needs_approach(task) {
            true => ("F", texts::key_hints::NO_APPROACH_FIRST),
            false => ("F", texts::key_hints::APPROACH_FIRST),
        });
    }
    if app.view() == View::Output && app.output.can_fold() {
        hints.push(match app.output.all_open() {
            true => ("e", texts::key_hints::CLOSE_ALL),
            false => ("e", texts::key_hints::OPEN_ALL),
        });
    }
    if app.view() == View::Review && app.seen.can_fold.get() {
        hints.push(match app.seen.shows_all {
            true => ("e", texts::key_hints::FEWER_IMAGES),
            false => ("e", texts::key_hints::ALL_IMAGES),
        });
    }
    hints.extend(app.has_seen(Pane::Details).then_some(OPEN_IMAGE));
    if app.has_related() {
        hints.push(("[ or ]", texts::key_hints::TO_LINKED_TASK));
    }
    if app.views().len() > 2 {
        hints.push(("v", texts::key_hints::NEXT_VIEW));
    }
    hints
}

/// The keys that put the selected task on hold or release it, that write to its worker, pause or
/// resume its work, and that dissolve its group, if that is possible. This has to be called after everything else was
/// drawn, because it depends on what is visible.
fn hold_hint(app: &App) -> Vec<Hint> {
    let Some((task, is_on_hold)) = app.holdable() else {
        let hint = app.pausable().map(|(_, is_paused)| match is_paused {
            true => ("H", texts::key_hints::RESUME),
            false => ("H", texts::key_hints::PAUSE),
        });
        let write = app
            .writable()
            .map(|_| ("w", texts::key_hints::MESSAGE_TO_WORKER));
        return write.into_iter().chain(hint).collect();
    };
    let mut hints = vec![(
        "H",
        if is_on_hold {
            texts::key_hints::RELEASE
        } else {
            texts::key_hints::HOLD
        },
    )];
    if app.plan.graph.group_of(task).is_some() {
        hints.push(("U", texts::key_hints::DISSOLVE_GROUP));
    }
    hints
}

/// The keys that act on what the middle pane shows. Those that decide about something that needs
/// the user are in the place for decisions.
fn work_hints(app: &App) -> Vec<Hint> {
    if app.shown_proposal().is_some() || app.shown_question().is_some() {
        return vec![("esc", texts::key_hints::PUT_ASIDE)];
    }
    // The arrows belong to the pane with the focus, and the brackets work everywhere.
    let keys = match app.panes.focused() {
        Pane::Details => "\u{2190} \u{2192}",
        Pane::Tasks | Pane::Planner => "[ or ]",
    };
    let files = (keys, texts::key_hints::OTHER_FILE);
    if app.reviewing().is_some() {
        return vec![
            ("c", texts::key_hints::COMMENT),
            files,
            ("esc", texts::key_hints::BACK),
        ];
    }
    let work = app.work();
    let hints = match app.view() {
        View::Log => return Vec::new(),
        View::Graph | View::Instructions if app.related_row().is_some() => {
            return vec![("esc", texts::key_hints::LEAVE_LIST)];
        }
        View::Graph if app.deciding().is_none() && app.selected_task().is_some() => {
            return vec![("enter", texts::key_hints::DETAILS)];
        }
        View::Review => {
            let wide = app.wide_hint().map(|text| ("z", text));
            return wide
                .into_iter()
                .chain([("esc", texts::key_hints::BACK)])
                .collect();
        }
        View::Graph | View::Changes | View::Question => {
            return vec![("esc", texts::key_hints::BACK)];
        }
        View::Output | View::SoFar | View::Progress | View::Approach | View::Instructions => {
            match work.map(|work| work.state) {
                // Otherwise these are large buttons.
                Some(AssignmentState::NeedsInput) if app.deciding().is_none() => {
                    vec![
                        ("a", texts::key_hints::ANSWER),
                        ("c", texts::key_hints::CANCEL),
                    ]
                }
                Some(AssignmentState::InReview) if app.has_read_changes() => {
                    vec![("enter", texts::key_hints::REVIEW)]
                }
                Some(
                    AssignmentState::Queued
                    | AssignmentState::Running
                    | AssignmentState::Reviewing
                    | AssignmentState::Approved,
                ) => vec![("c", texts::key_hints::CANCEL)],
                _ => Vec::new(),
            }
        }
    };
    let has_files = app.view() == View::SoFar && app.so_far.shown().is_some();
    let hints = hints.into_iter().chain(has_files.then_some(files));
    hints.chain([("esc", texts::key_hints::CLOSE)]).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::tests::{
        activity, assignment, choose, entry, event, opened, planned_work, press, propose,
        proposing, question, reviewing, says, working,
    };
    use crate::app::{Action, Confirm, Message};
    use crate::board::tests::{hold, planned as with_needs};
    use crate::layout::{PaneLayout, Share};
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::assignment::{Question, Respondent};
    use choreographer_core::cause::{Cause, CauseKind};
    use choreographer_core::graph::TaskId;
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::{Command, Event, ServerMessage, Speaker, TaskState};
    use choreographer_core::question::QuestionId;
    use choreographer_core::usage::{Cost, RunKind, RunUsage, Usage};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    fn screen(app: &App) -> String {
        sized(app, 90, 16)
    }

    #[test]
    fn shows_state_activity_and_keys() {
        let screen = screen(&opened(ProjectState::Active, &[]));
        for text in [
            "/work/demo",
            "active",
            "0/3 workers",
            "Added /work/demo",
            "p pause",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
        }
        assert!(screen.contains("NEEDS YOU Nothing right now"), "{screen}");
    }

    #[test]
    fn shows_work_with_its_question() {
        let mut asking = assignment(2, AssignmentState::NeedsInput);
        asking.question = Some(Question {
            recommendation: Some("right, it is shorter".into()),
            ..question(1, "Which one?", &["left", "right"])
        });
        let mut app = working(vec![assignment(1, AssignmentState::Done), asking]);
        app.output.show(["> Bash: ls"]);
        click(&mut app, " 1 finished");
        let mut terminal = Terminal::new(TestBackend::new(90, 20)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let screen = terminal.backend().to_string();
        for text in [
            "\u{2713} Task 1",
            "\u{258c}? Task 2",
            "    needs your answer",
            "\u{25b8}? Answer: Task 2",
            "Bash ls",
            "Which one?",
            "2 right",
            "The planner recommends: right, it is shorter",
            "a Answer",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
        }
    }

    /// Plain text in lines, for comparison.
    pub fn wrapped(text: &str, width: usize) -> Vec<String> {
        wrap(text, width)
    }

    /// Everything that Markdown can do.
    pub const MARKDOWN: &str = "# Title\n\nSome **bold**, *italic*, ~~old~~ and `code`, and \
        [a link](https://a.example/docs) or https://b.example/a/long/path/that/wraps.\n\n\
        1. one\n   - [x] nested\n\n> quoted\n\n```\nlet code = 1;\n```\n\n\
        |Name|Value|\n|-|-|\n|a|`1`|\n\n---";

    pub fn sized(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal.backend().to_string()
    }

    /// Work that was cut off once, and a planner.
    pub fn used() -> App {
        let mut work = assignment(1, AssignmentState::Done);
        work.runs = [
            (RunKind::Work, Cost::Unknown),
            (RunKind::Work, Cost::Reported { micro_usd: 500_000 }),
            (RunKind::Review, Cost::Reported { micro_usd: 200_000 }),
            (RunKind::Merge, Cost::NoAgent),
        ]
        .map(|(kind, cost)| RunUsage {
            kind,
            cost,
            model: None,
            started_at: None,
            ended_at: None,
        })
        .to_vec();
        work.runs.iter().for_each(|run| work.usage.add(run.cost));
        let mut app = working(vec![work]);
        let usage = &mut app.project.as_mut().unwrap().usage;
        let amount = |micro_usd, is_minimum| Usage {
            micro_usd,
            is_minimum,
        };
        usage.total = amount(12_700_000, true);
        usage.planner = amount(3_000_000, false);
        app
    }

    #[test]
    fn selected_work_shows_its_usage_and_single_runs() {
        let mut app = used();
        app.output.show(["some text"]);
        let line = "Usage: $0.70+ (work unknown, work $0.50, review $0.20, merge)";
        let shown = sized(&app, 100, 12);
        assert!(shown.contains(line), "{shown}");
        assert!(shown.contains("some text"), "{shown}");

        let runs = &mut app.assignments[0].runs;
        *runs = vec![runs[1].clone(); USAGE_RUNS + 3];
        let shown = sized(&app, 80, 12);
        assert!(shown.contains("(3 earlier, work $0.50,"), "{shown}");

        app.assignments[0] = assignment(1, AssignmentState::Running);
        assert!(!sized(&app, 80, 12).contains("Usage:"));
    }

    #[test]
    fn a_task_shows_the_usage_of_its_work() {
        let mut app = used();
        app.plan = proposing().plan;
        app.plan.proposals.clear();
        app.plan.states[0].assignment = Some(AssignmentId(1));
        choose(&mut app, AssignmentId(1));
        app.update(Message::Key(KeyCode::Char('v').into()));
        let shown = sized(&app, 80, 14);
        assert!(shown.contains("\u{25b8}Instructions"), "{shown}");
        assert!(shown.contains("Usage: $0.70+"), "{shown}");
        app.assignments.clear();
        assert!(!sized(&app, 80, 14).contains("Usage:"));
    }

    #[test]
    fn the_usage_of_the_project_is_always_visible_and_hides_nothing() {
        let mut app = used();
        app.plan = proposing().plan;
        for width in [200, 120, 80, 50] {
            for key in ['1', '2', '3', '>', '?'] {
                press(&mut app, key);
                // The first one covers a part of the panes.
                (key == '?').then(|| press(&mut app, key));
                let shown = sized(&app, width, 14);
                assert!(shown.contains(" usage $12.70+, planner $3.00 "), "{shown}");
                assert!(shown.contains("0/3 workers"), "{shown}");
            }
            app.help = Help::Closed;
            app.panes = Default::default();
        }
        // It does not fit next to how to scroll.
        assert!(!sized(&app, 40, 12).contains("usage $12.70"));
        let unused = opened(ProjectState::Active, &[]);
        assert!(!sized(&unused, 80, 12).contains(" usage $"));
    }

    #[test]
    fn a_question_with_the_planner_does_not_wait_for_the_user_but_can_be_answered() {
        for (waits_for, waits) in [(Respondent::Planner, false), (Respondent::User, true)] {
            let mut asking = assignment(1, AssignmentState::NeedsInput);
            asking.question = Some(Question {
                waits_for,
                ..question(1, "Which one?", &[])
            });
            let mut app = working(vec![asking]);
            let shown = screen(&app);
            let button = if waits { "a Answer" } else { "a answer" };
            assert!(shown.contains(button), "{shown}");
            let has = |text| shown.contains(text);
            assert_eq!(has("Read the question, then answer it."), waits, "{shown}");
            assert_eq!(has("\u{25cf} asks the planner"), !waits, "{shown}");
            assert_eq!(
                has("NEEDS YOU 1  \u{25b8}? Answer: Task 1 "),
                waits,
                "{shown}"
            );
            assert_eq!(has("NEEDS YOU Nothing"), !waits, "{shown}");
            app.update(Message::Key(KeyCode::Char('o').into()));
            assert_eq!(app.form.is_some(), waits);
        }
    }

    #[test]
    fn a_review_shows_checks_the_diff_and_comments() {
        let mut app = reviewing();
        let shown = screen(&app);
        assert!(
            shown.contains("failed: make test") && shown.contains("it broke"),
            "{shown}"
        );
        app.update(Message::Key(KeyCode::Char(']').into()));
        app.update(Message::Key(KeyCode::Char('c').into()));
        app.update(Message::Paste("Split this".into()));
        app.update(Message::Key(KeyCode::Enter.into()));
        assert!(screen(&app).contains("Split this"));
        app.update(Message::Key(KeyCode::PageDown.into()));
        let shown = sized(&app, 90, 24);
        assert!(shown.contains("11 + -- new"), "{shown}");
    }

    #[test]
    fn a_proposal_is_announced_and_shown_as_differences() {
        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        propose(&mut app, 7);
        let shown = screen(&app);
        const WAITS: &str = " \u{25c6} New plan: It is needed ";
        const OPEN: &str = " \u{25b8}\u{25c6} New plan: It is needed ";
        assert!(shown.contains(WAITS), "{shown}");
        assert!(!shown.contains("+ 2 Extra"), "{shown}");

        let mut app = proposing();
        app.plan.proposals[0].causes = vec![Cause {
            kind: CauseKind::Finding,
            number: 3,
            tasks: vec![TaskId(1)],
            text: "A bug".into(),
        }];
        let shown = screen(&app);
        assert!(shown.contains(OPEN), "it is shown:\n{shown}");
        for text in [
            "Read it, then accept or reject it.",
            "It is needed",
            "Because of a finding from #1: A bug",
            "+ 2 Extra",
            "About Extra",
            "a Accept",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        // The list of tasks shows it once.
        let count = shown.matches("Base").count();
        assert_eq!(count, 1, "unchanged tasks are left out:\n{shown}");
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(screen(&app).contains(WAITS));
        press(&mut app, 'j');
        assert!(screen(&app).contains("\u{25cb} needs instructions  1 Base"));
        press(&mut app, 'g');
        assert!(screen(&app).contains("revision 4"));
    }

    #[test]
    fn the_conversation_can_be_scrolled_back() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        app.update(Message::Key(KeyCode::BackTab.into()));
        assert_eq!(app.panes.focused(), Pane::Planner);
        assert!(screen(&app).contains("Message 30."));
        for _ in 0..50 {
            app.update(Message::Key(KeyCode::PageUp.into()));
        }
        assert!(screen(&app).contains("Message 1."));
        app.update(Message::Key(KeyCode::PageDown.into()));
        assert!(
            !screen(&app).contains("Message 1."),
            "one page back is enough"
        );
    }

    /// Clicks in the middle of a text on the screen.
    pub fn click(app: &mut App, text: &str) -> Vec<Action> {
        let mut actions = mouse(app, text, MouseEventKind::Down(MouseButton::Left));
        let button = MouseEventKind::Up(MouseButton::Left);
        let position = app.last_pressed();
        actions.extend(app.update(at((position.x, position.y), button)));
        actions
    }

    fn mouse(app: &mut App, text: &str, kind: MouseEventKind) -> Vec<Action> {
        let mut terminal = Terminal::new(TestBackend::new(90, 24)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer.content.chunks(90).enumerate();
        let found = rows.into_iter().find_map(|(row, cells)| {
            let line: String = cells.iter().map(ratatui::buffer::Cell::symbol).collect();
            let start = line.find(text)?;
            let column = line[..start].chars().count() + text.chars().count() / 2;
            Some((column as u16, row as u16))
        });
        let shown = terminal.backend().to_string();
        let (column, row) = found.unwrap_or_else(|| panic!("{text} is missing in\n{shown}"));
        app.update(Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }))
    }

    /// Does something with the mouse at a place on the screen.
    pub fn drag(app: &mut App, kind: MouseEventKind, (column, row): (u16, u16)) {
        app.update(Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    /// A form for work that asks nothing in particular.
    pub fn answers(assignment: AssignmentId) -> Purpose {
        Purpose::Answer {
            asked: Asked::Worker(assignment, QuestionId(assignment.0)),
            topic: 0,
            writing: Writing::Own,
        }
    }

    /// The cells of the screen, row by row.
    pub fn cells(app: &App, width: u16, height: u16) -> Vec<Vec<ratatui::buffer::Cell>> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer.content.chunks(width as usize);
        rows.map(<[_]>::to_vec).collect()
    }

    /// The first and the last column, and the row, of the button with this text. All of its cells
    /// must look like a button, and the cells next to it must not.
    pub fn button(app: &App, size: (u16, u16), text: &str) -> (u16, u16, u16) {
        let rows = cells(app, size.0, size.1);
        let found = rows.iter().enumerate().find_map(|(row, cells)| {
            let symbols: Vec<_> = cells.iter().map(|cell| cell.symbol()).collect();
            let wanted: Vec<_> = text.chars().map(|c| c.to_string()).collect();
            let start = symbols.windows(wanted.len()).position(|w| w == wanted)?;
            Some((start, start + wanted.len() - 1, row))
        });
        let shown = || sized(app, size.0, size.1);
        let (first, last, row) = found.unwrap_or_else(|| panic!("no {text:?} in\n{}", shown()));
        let has_color = |column: usize| {
            let cell = rows[row].get(column);
            cell.is_some_and(|cell| theme::BUTTONS.contains(&cell.bg) || cell.bg == theme::TAB)
        };
        assert!((first..=last).all(has_color), "{text:?} in\n{}", shown());
        assert!(
            first == 0 || !has_color(first - 1),
            "{text:?} in\n{}",
            shown()
        );
        assert!(!has_color(last + 1), "{text:?} in\n{}", shown());
        (first as u16, last as u16, row as u16)
    }

    pub fn click_at(app: &mut App, column: u16, row: u16) -> Vec<Action> {
        let button = MouseButton::Left;
        let kinds = [MouseEventKind::Down(button), MouseEventKind::Up(button)].into_iter();
        let actions = kinds.flat_map(|kind| app.update(at((column, row), kind)));
        actions.collect()
    }

    /// Where the middle pane has something to click, if it is visible.
    pub fn place_of(app: &App, size: (u16, u16), wanted: Target) -> Option<(u16, u16)> {
        sized(app, size.0, size.1);
        let hits = app.hits.borrow();
        let mut cells = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        cells.find(|place| hits.target((*place).into()) == Some(wanted))
    }

    /// Clicks "+N more" until the tab is there.
    pub fn show_tab(app: &mut App, size: (u16, u16), view: View) {
        for _ in app.views() {
            if place_of(app, size, Target::View(view)).is_some() {
                return;
            }
            let more = Target::More(crate::rows::Row::Tabs);
            let (x, y) = place_of(app, size, more).expect("a button for more tabs");
            click_at(app, x, y);
        }
        panic!("no {view:?} in\n{}", sized(app, size.0, size.1));
    }

    #[test]
    fn exactly_what_looks_like_a_button_reacts() {
        let views = [
            (" Instructions ", View::Instructions),
            (" g Graph ", View::Graph),
        ];
        for size in [(120, 40), (80, 24), (60, 24), (50, 24)] {
            let start = || {
                let mut app = planned_work(&[AssignmentState::Running]);
                press(&mut app, 'j');
                press(&mut app, '2');
                app
            };
            for (name, view) in views {
                let start = || {
                    let mut app = start();
                    show_tab(&mut app, size, view);
                    app
                };
                let (first, last, row) = button(&start(), size, name);
                for (column, expected) in [(first, view), (last, view), (last + 1, View::Output)] {
                    let mut app = start();
                    sized(&app, size.0, size.1);
                    click_at(&mut app, column, row);
                    assert_eq!(app.view(), expected, "{name:?} at {column} of {size:?}");
                }
            }
            // The keys at the bottom.
            let (first, last, row) = button(&start(), size, " c cancel ");
            for (column, reacts) in [(first, true), (last, true), (last + 1, false)] {
                let mut app = start();
                sized(&app, size.0, size.1);
                click_at(&mut app, column, row);
                assert_eq!(app.confirming.is_some(), reacts);
            }
            if size.0 < 120 {
                let (first, last, row) = button(&start(), size, " 3 Planner ");
                for column in [first, last] {
                    let mut app = start();
                    sized(&app, size.0, size.1);
                    click_at(&mut app, column, row);
                    assert_eq!(app.panes.focused(), Pane::Planner);
                }
            }
        }
    }

    #[test]
    fn the_current_view_looks_different_also_without_color() {
        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        let color = |app: &App, name| {
            let (first, _, row) = button(app, (80, 24), name);
            cells(app, 80, 24)[row as usize][first as usize + 1].bg
        };
        assert_ne!(
            color(&app, " \u{25b8}Output "),
            color(&app, " Changes so far ")
        );
        assert_ne!(
            color(&app, " \u{25b8}2 Details "),
            color(&app, " 3 Planner ")
        );
        press(&mut app, 'g');
        button(&app, (80, 24), " Output ");
        button(&app, (80, 24), " \u{25b8}g Graph ");
    }

    #[test]
    fn a_milestone_shows_how_much_is_done() {
        use AssignmentState::{Done, InReview, Running};
        use choreographer_core::graph::{Milestone, MilestoneId, Progress};
        let mut app = planned_work(&[Done, InReview, Running]);
        let milestone = |id, title: &str| Milestone {
            id: MilestoneId(id),
            title: title.into(),
            goal: String::new(),
        };
        app.plan.graph.milestones = vec![milestone(1, "First"), milestone(2, "Empty")];
        for task in &mut app.plan.graph.tasks {
            task.milestone = Some(MilestoneId(1));
        }
        app.plan.states[0].progress = Progress::Satisfied;
        click(&mut app, " 1 finished");
        let shown = sized(&app, 80, 24);
        // 1 of 3 is 26 eighths of the 10 columns: three full blocks and a part.
        let bar =
            "\u{2588}\u{2588}\u{2588}\u{258e}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}";
        assert!(shown.contains(bar), "{shown}");
        assert!(shown.contains("\u{2591} 1 of 3 done"), "{shown}");
        assert!(shown.contains("\u{2713} 1 Done"), "{shown}");
        assert_eq!(shown.matches(" done").count(), 1, "{shown}");
        for state in &mut app.plan.states {
            state.progress = Progress::Satisfied;
        }
        let full = "\u{2588}".repeat(10);
        assert!(sized(&app, 80, 24).contains(&format!("{full} 3 of 3 done")));
    }

    #[test]
    fn a_milestone_bar_grows_when_a_task_is_finished() {
        use AssignmentState::{Done, InReview, Running};
        use choreographer_core::graph::{Milestone, MilestoneId, Progress};
        use std::time::{Duration, Instant};
        let mut app = planned_work(&[Done, InReview, Running]);
        let milestone = Milestone {
            id: MilestoneId(1),
            title: "First".into(),
            goal: String::new(),
        };
        app.plan.graph.milestones = vec![milestone];
        for task in &mut app.plan.graph.tasks {
            task.milestone = Some(MilestoneId(1));
        }
        app.plan.states[0].progress = Progress::Satisfied;
        app.animations = crate::animation::Animations::new(true);
        let start = Instant::now();
        // The line with the bar and its text, drawn at so many milliseconds after the start.
        let line = |app: &App, millis| {
            app.animations
                .set_time(start + Duration::from_millis(millis));
            let shown = sized(app, 80, 24);
            let line = shown.lines().find(|line| line.contains(" of 3 done"));
            line.unwrap_or_else(|| panic!("{shown}")).to_owned()
        };
        // One of three is 26 of 80 eighths: three full blocks and a part.
        let old =
            "\u{2588}\u{2588}\u{2588}\u{258e}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}";
        // Two of three is 53 eighths: six full blocks and a part.
        let new =
            "\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{258b}\u{2591}\u{2591}\u{2591}";
        assert!(line(&app, 0).contains(&format!("{old} 1 of 3 done")));
        app.plan.states[1].progress = Progress::Satisfied;
        let at_once = line(&app, 0);
        assert!(at_once.contains(&format!("{old} 2 of 3 done")), "{at_once}");
        assert!(line(&app, 400).contains(&format!("{new} 2 of 3 done")));
    }

    #[test]
    fn empty_panes_say_what_to_do() {
        let app = opened(ProjectState::Active, &[]);
        let shown = sized(&app, 120, 30);
        for text in ["There are no tasks yet.", "There is no conversation"] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        let mut app = planned_work(&[AssignmentState::Running]);
        let hint = "Activity of the project  Select a task in the list to see its details.";
        assert!(sized(&app, 200, 30).contains(hint));
        let narrow = sized(&app, 120, 30);
        assert!(!narrow.contains("Select a task"), "{narrow}");
        press(&mut app, 'j');
        let shown = sized(&app, 120, 30);
        assert!(shown.contains("There is no output yet."), "{shown}");
        assert!(shown.contains("Press v until"), "{shown}");
        let app = working(vec![assignment(1, AssignmentState::Running)]);
        assert!(!sized(&app, 120, 30).contains("Press v until"));
    }

    #[test]
    fn the_help_uses_the_same_words_and_explains_the_rows() {
        let mut app = opened(ProjectState::Active, &[]);
        app.help = Help::Complete;
        for width in [120, 40] {
            // High enough for all of the help.
            let shown = sized(&app, width, 1200);
            for text in [
                "\u{25c6} needs your review",
                "\u{25cb} after 2, 3",
                "\u{25cb} same code as 4",
                "\u{2717} failed: retry or cancel",
                "NEEDS YOU",
                "NOW",
            ] {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        }
    }

    /// A plan with these dependencies, shown as a graph.
    pub fn planned(needs: &[&[i64]]) -> App {
        let mut app = proposing();
        let mut plan = app.plan.clone();
        let state = plan.states[0].clone();
        plan.proposals.clear();
        plan.graph = crate::app::tests::connected(needs);
        let ids = plan.graph.tasks.iter().map(|task| task.id);
        plan.states = ids.map(|task| TaskState { task, ..state }).collect();
        event(&mut app, Event::PlanChanged { plan });
        press(&mut app, 'g');
        app
    }

    #[test]
    fn tabs_and_keys_are_buttons() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        click(&mut app, "3 Planner");
        assert_eq!(app.panes.focused(), Pane::Planner);
        click(&mut app, "2 Details");
        assert_eq!(app.panes.focused(), Pane::Details);
        click(&mut app, "c cancel");
        click(&mut app, "n No");
        assert_eq!(app.confirming, None);
        click(&mut app, "c cancel");
        let cancel = Command::Cancel {
            assignment: AssignmentId(1),
        };
        assert_eq!(click(&mut app, "y Yes"), [Action::Send(cancel)]);

        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        for view in [View::Instructions, View::Graph, View::Output] {
            click(&mut app, &format!(" {view:?} "));
            assert_eq!(app.view(), view);
        }
    }

    #[test]
    fn a_click_focuses_the_pane() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'g');
        sized(&app, 120, 30);
        for (column, pane) in [(60, Pane::Details), (100, Pane::Planner), (5, Pane::Tasks)] {
            app.update(Message::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column,
                row: 15,
                modifiers: KeyModifiers::NONE,
            }));
            assert_eq!(app.panes.focused(), pane);
            let shown = sized(&app, 120, 30);
            let title = &cells(&app, 120, 30)[6];
            let focused = |column: usize| title[column].bg == theme::TITLE_FOCUSED;
            // The first column of each title.
            assert_eq!([0, 31, 82].map(focused), {
                [Pane::Tasks, Pane::Details, Pane::Planner].map(|p| p == pane)
            });
            // Without colors, the line in the title says it.
            let title = format!("\u{2501} {} ", pane.number());
            assert_eq!(shown.matches(&title).count(), 1, "{shown}");
        }
        click(&mut app, "m Write to the planner");
        assert_eq!(app.form.map(|form| form.purpose), Some(Purpose::Message));
    }

    #[test]
    fn a_click_selects_work_and_another_one_opens_it() {
        let states = [AssignmentState::NeedsInput, AssignmentState::Running];
        let other = (11..).zip(states).map(|(id, state)| assignment(id, state));
        let apps = [
            (planned_work(&states), "1 NeedsInput"),
            (working(other.collect()), "Task 11"),
        ];
        for (mut app, title) in apps {
            let id = AssignmentId(11);
            let follow = Command::Activity { assignment: id };
            let actions = click(&mut app, &format!("? {title}"));
            assert_eq!(actions, [Action::Send(follow)]);
            assert_eq!(app.form, None);
            // The mark is only in the list of tasks.
            assert_eq!(click(&mut app, &format!("{SELECTED}? {title}")), []);
            let purpose = app.form.map(|form| form.purpose);
            assert_eq!(purpose, Some(answers(id)));
        }
    }

    #[test]
    fn what_needs_attention_can_be_opened_from_anywhere() {
        let states = [AssignmentState::NeedsInput, AssignmentState::Running];
        for by_mouse in [true, false] {
            let mut app = planned_work(&states);
            app.panes.columns.set(Columns::Two);
            press(&mut app, '3');
            if by_mouse {
                click(&mut app, "? Answer: NeedsInput");
            } else {
                press(&mut app, 'o');
            }
            assert_eq!(app.panes.focused(), Pane::Details);
            assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
            let purpose = app.form.map(|form| form.purpose);
            let assignment = AssignmentId(11);
            assert_eq!(purpose, Some(answers(assignment)));
        }
    }

    #[test]
    fn a_proposal_can_be_opened_during_a_review() {
        let mut app = reviewing();
        propose(&mut app, 7);
        assert!(app.reviewing().is_some());
        assert!(screen(&app).contains("\u{25c6} New plan: It is needed"));
        press(&mut app, 'o');
        assert!(app.shown_proposal().is_some());
        assert_eq!(app.reviews.len(), 1, "the review is still there");
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.reviewing().is_some());
    }

    #[test]
    fn a_click_does_not_lose_or_change_text() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        propose(&mut app, 7);
        press(&mut app, 'n');
        app.update(Message::Paste("Title".into()));
        click(&mut app, "\u{25c6} New plan");
        assert!(app.shown_proposal().is_some(), "the click does its work");
        assert_eq!(app.form, None);
        assert!(screen(&app).contains("Unsent new task: Title"));
        click(&mut app, "n continue ");
        assert_eq!(app.form.as_ref().unwrap().text(), "Title");
        click(&mut app, "esc leave");
        assert_eq!(app.form, None);
        press(&mut app, 'n');
        click(&mut app, "ctrl+u clear");
        assert_eq!(app.form.as_ref().unwrap().text(), "");
        click(&mut app, "esc leave");
        assert!(app.drafts.is_empty());
        assert!(!screen(&app).contains("Unsent"));
    }

    #[test]
    fn a_long_text_can_be_written_in_the_own_editor() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        let key = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
        press(&mut app, 'n');
        app.update(Message::Paste("Title".into()));
        assert!(!screen(&app).contains("ctrl+g"));
        assert_eq!(app.update(Message::Key(key)), [], "a title has one line");
        app.update(Message::Key(KeyCode::Enter.into()));
        app.update(Message::Paste("a\nb".into()));
        assert_eq!(app.update(Message::Key(key)), [Action::WriteInEditor]);
        assert_eq!(click(&mut app, "ctrl+g editor"), [Action::WriteInEditor]);
        assert_eq!(app.text_to_write().as_deref(), Some("a\nb"));

        app.update(Message::Written(Err("No editor is set".into())));
        assert_eq!(app.form.as_ref().unwrap().text(), "a\nb");
        assert!(screen(&app).contains("No editor is set"));
        app.update(Message::Written(Ok("c".into())));
        assert_eq!(app.form.as_ref().unwrap().text(), "c");
        assert!(!screen(&app).contains("No editor is set"));
        app.confirming = Some(Confirm::Quit);
        assert_eq!(app.text_to_write(), None);

        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        for width in [90, 120, 170] {
            let screen = sized(&app, width, 40);
            for hint in ["enter send", "esc leave", "ctrl+g edit"] {
                assert!(screen.contains(hint), "{hint} is missing in\n{screen}");
            }
        }
    }

    /// Where the cursor of the terminal is, if it is visible.
    fn cursor(app: &App, width: u16, height: u16) -> Option<(u16, u16)> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let backend = terminal.backend();
        let position = backend.cursor_position();
        backend.cursor_visible().then_some((position.x, position.y))
    }

    #[test]
    fn a_message_stays_visible_without_the_focus() {
        for (width, height) in [(200, 60), (120, 40), (80, 24), (50, 24)] {
            let mut app = planned_work(&[AssignmentState::Running]);
            press(&mut app, 'm');
            app.update(Message::Paste("one two\nthree".into()));
            let shown = sized(&app, width, height);
            assert!(shown.contains(" Write to the planner "), "{shown}");
            let (x, y) = cursor(&app, width, height).unwrap();
            // A click puts the cursor behind "one".
            app.update(Message::Key(KeyCode::Esc.into()));
            let shown = sized(&app, width, height);
            for text in ["Unsent message", "m continue", "one two", "three"] {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
            assert_eq!(cursor(&app, width, height), None);
            press(&mut app, 'x');
            click_at(&mut app, x - 2, y - 1);
            assert_eq!(cursor(&app, width, height), Some((x - 2, y - 1)));
            press(&mut app, 'X');
            assert_eq!(app.form.unwrap().text(), "oneX two\nthree");
        }
    }

    #[test]
    fn the_mouse_selects_text() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        app.update(Message::Paste("one two three".into()));
        click(&mut app, "two");
        // A click hits the middle of a text.
        mouse(&mut app, "three", MouseEventKind::Drag(MouseButton::Left));
        app.update(Message::Paste("X".into()));
        assert_eq!(app.form.as_ref().unwrap().text(), "one tXree");
    }

    #[test]
    fn the_box_does_not_change_when_the_tasks_are_scrolled() {
        let mut states = vec![AssignmentState::Running; 30];
        states[0] = AssignmentState::NeedsInput;
        let mut app = planned_work(&states);
        press(&mut app, 'j');
        press(&mut app, 'a');
        app.update(Message::Paste("Yes".into()));
        assert!(screen(&app).contains("1 NeedsInput"));
        for _ in 0..3 {
            mouse(&mut app, "1 Tasks", MouseEventKind::ScrollDown);
        }
        let shown = sized(&app, 90, 24);
        assert!(!shown.contains("\u{258c}? 1 NeedsInput"), "{shown}");
        assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
        assert!(shown.contains("Your answer for task 1"), "{shown}");
        app.update(Message::Key(KeyCode::Esc.into()));
        let shown = sized(&app, 90, 24);
        assert!(shown.contains("\u{258c}? 1 NeedsInput"), "{shown}");
        assert!(shown.contains("unsent text"), "{shown}");
        assert!(shown.contains("Unsent answer: Yes"), "{shown}");

        // The planner is not about a task, so the wheel does what it always does.
        press(&mut app, 'm');
        press(&mut app, 'H');
        mouse(&mut app, "1 Tasks", MouseEventKind::ScrollDown);
        assert_eq!(app.selection, Some(Selection::Task(TaskId(2))));
        press(&mut app, 'i');
        assert_eq!(app.form.as_ref().unwrap().text(), "Hi");
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(!sized(&app, 120, 40).contains("Unsent answer"));
        press(&mut app, '1');
        press(&mut app, 'k');
        press(&mut app, 'a');
        assert_eq!(app.form.as_ref().unwrap().text(), "Yes");
    }

    #[test]
    fn page_keys_scroll_the_text_beside_the_box() {
        let mut app = working(vec![assignment(1, AssignmentState::NeedsInput)]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        app.output.show((1..=60).map(|id| format!("Output {id}.")));
        for (key, text) in [('m', "Message 30."), ('a', "Output 60.")] {
            press(&mut app, key);
            app.update(Message::Paste("Text".into()));
            assert!(sized(&app, 120, 24).contains(text));
            app.update(Message::Key(KeyCode::PageUp.into()));
            let shown = sized(&app, 120, 24);
            assert!(!shown.contains(text), "{shown}");
            assert_eq!(app.form.as_ref().unwrap().text(), "Text");
            app.update(Message::Key(KeyCode::Esc.into()));
        }
    }

    #[test]
    fn an_unfinished_comment_is_shown_at_its_line() {
        let mut app = reviewing();
        press(&mut app, ']');
        press(&mut app, 'c');
        app.update(Message::Paste("Split".into()));
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.reviewing().unwrap().comments.is_empty());
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("Not finished: Split"), "{shown}");
        assert!(shown.contains("Unsent comment on src/a.rs"), "{shown}");
        press(&mut app, '[');
        sized(&app, 120, 40);
        click(&mut app, " go to it ");
        click(&mut app, "c continue");
        assert_eq!(app.form.unwrap().text(), "Split");
    }

    #[test]
    fn every_box_is_visible_in_every_layout() {
        for (width, height) in [(200, 60), (120, 40), (80, 24), (50, 24)] {
            for key in ['m', 'n', 'a'] {
                let mut app = working(vec![assignment(1, AssignmentState::NeedsInput)]);
                app.panes.columns.set(Columns::Three);
                press(&mut app, key);
                assert!(cursor(&app, width, height).is_some(), "{key} at {width}");
            }
        }
    }

    #[test]
    fn a_click_never_allows_commands_by_itself() {
        let mut app = opened(ProjectState::Active, &["setup: a"]);
        for text in ["setup: a", "Allow commands", " t allow these"] {
            assert_eq!(click(&mut app, text), []);
        }
        // The button only asks, and the answer allows what was shown.
        assert_eq!(click(&mut app, "n No"), []);
        click(&mut app, " t allow these");
        let mut project = app.project.clone().unwrap();
        project.untrusted.push("setup: evil".into());
        event(&mut app, Event::ProjectChanged { project });
        let (path, commands) = ("/work/demo".into(), vec!["setup: a".into()]);
        let trust = Action::Send(Command::Trust { path, commands });
        assert_eq!(click(&mut app, "y Yes"), [trust]);

        // Until everything was read, it only reads on.
        let commands: Vec<_> = (1..=40).map(|id| format!("check: n{id}")).collect();
        let commands: Vec<_> = commands.iter().map(String::as_str).collect();
        let mut app = opened(ProjectState::Active, &commands);
        click(&mut app, " t read more ");
        assert_eq!(app.confirming, None);
    }

    #[test]
    fn a_line_of_a_review_stays_in_place_when_it_is_clicked() {
        let mut app = reviewing();
        click(&mut app, "11 + -- new");
        assert!(app.form.is_none());
        let cursor = app.reviewing().unwrap().cursor;
        // A second click at once would select a word.
        app.selecting.get_mut().forget_clicks();
        click(&mut app, "11 + -- new");
        let purpose = app.form.map(|form| form.purpose);
        assert_eq!(
            purpose,
            Some(Purpose::Comment {
                assignment: AssignmentId(1),
                commit: "abc".into(),
                row: cursor,
                place: "src/a.rs:11".into(),
            })
        );
    }

    #[test]
    fn the_wheel_scrolls_what_is_under_it() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        press(&mut app, '3');
        press(&mut app, '1');
        mouse(&mut app, "Message 29.", MouseEventKind::ScrollUp);
        mouse(&mut app, "Message 28.", MouseEventKind::ScrollUp);
        assert!(!screen(&app).contains("Message 30."));
    }

    #[test]
    fn the_plan_is_drawn_as_a_graph() {
        let mut app = planned(&[&[], &[1], &[1], &[2, 3]]);
        let shown = sized(&app, 160, 18);
        for text in [
            "\u{256d} 1 \u{25cb} needs instructions \u{2500}",
            "\u{2502} Task 1 ",
            "\u{2502}\u{2500}\u{252c}\u{2500}\u{2500}\u{25b6}\u{2502} Task 2",
            "\u{2570}\u{2500}\u{2500}\u{25b6}\u{2502} Task 3",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }

        press(&mut app, '<');
        click(&mut app, "Task 2");
        assert_eq!(app.selected_id(), Some(TaskId(2)));
        assert!(sized(&app, 90, 24).contains("Needs"));
        app.update(Message::Key(KeyCode::Right.into()));
        assert_eq!(app.selected_id(), Some(TaskId(4)));
        let shown = screen(&app);
        assert!(
            shown.contains("4 \u{25cb} needs instructions"),
            "it is moved into view:\n{shown}"
        );
    }

    #[test]
    fn a_task_shows_its_paths_and_what_holds_it_back() {
        let mut app = planned(&[&[], &[]]);
        app.plan.graph.tasks[1].paths = ["src/app".into()].into();
        app.plan.states[1].held_back_by = Some(TaskId(1));
        app.plan.states[1].readiness = choreographer_core::graph::Readiness::Ready;
        app.selection = Some(Selection::Task(TaskId(2)));
        press(&mut app, 'g');
        assert_eq!(app.view(), View::Instructions);
        let shown = sized(&app, 90, 40);
        for text in ["Waits for", "1 Task 1", "Files likely to change", "src/app"] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    const EVERY_SIZE: [(u16, u16); 4] = [(200, 60), (120, 40), (80, 24), (50, 24)];

    fn on_hold(task: i64, reason: &str) -> Action {
        Action::Send(Command::HoldTask {
            path: "/work/demo".into(),
            task: TaskId(task),
            reason: reason.into(),
        })
    }

    fn released(task: i64) -> Action {
        let task = TaskId(task);
        let path = "/work/demo".into();
        Action::Send(Command::ReleaseTask { path, task })
    }

    #[test]
    fn a_task_is_put_on_hold_and_released_by_key_and_by_button() {
        let enter = || Message::Key(KeyCode::Enter.into());
        for size in EVERY_SIZE {
            for on_board in [false, true] {
                let mut app = with_needs(&[&[], &[]]);
                sized(&app, size.0, size.1);
                if on_board {
                    press(&mut app, 'b');
                }
                press(&mut app, 'j');
                sized(&app, size.0, size.1);
                assert_eq!(press(&mut app, 'H'), []);
                let shown = sized(&app, size.0, size.1);
                assert!(shown.contains("Why put task 1 on hold?"), "{shown}");
                assert_eq!(app.board.is_open(), on_board);
                app.update(Message::Paste("until\nMonday".into()));
                assert_eq!(app.update(enter()), [on_hold(1, "until Monday")]);

                // The reason may stay empty.
                let (column, _, row) = button(&app, size, " H hold ");
                assert_eq!(click_at(&mut app, column, row), []);
                sized(&app, size.0, size.1);
                assert_eq!(app.update(enter()), [on_hold(1, "")]);

                hold(&mut app, 1, "");
                let (column, _, row) = button(&app, size, " H release ");
                assert_eq!(click_at(&mut app, column, row), [released(1)]);
                assert_eq!(press(&mut app, 'H'), [released(1)]);
                assert_eq!(app.form, None);
            }
        }
    }

    #[test]
    fn only_a_task_that_is_visibly_selected_can_be_put_on_hold() {
        let refused = |app: &mut App, size: (u16, u16)| {
            let shown = sized(app, size.0, size.1);
            assert!(!shown.contains("H hold"), "{shown}");
            assert_eq!(press(app, 'H'), []);
            assert_eq!(app.form, None, "{shown}");
            assert!(
                app.notice
                    .as_ref()
                    .is_some_and(|n| n.contains("Select a task"))
            );
        };
        // Nothing is selected.
        refused(&mut with_needs(&[&[]]), (120, 40));
        // A single pane shows something else.
        let mut app = with_needs(&[&[]]);
        sized(&app, 50, 24);
        press(&mut app, 'j');
        press(&mut app, '3');
        refused(&mut app, (50, 24));
        // The proposal covers the details.
        let mut app = with_needs(&[&[]]);
        press(&mut app, 'j');
        propose(&mut app, 7);
        press(&mut app, 'o');
        refused(&mut app, (120, 40));
        // The card is in a column that is not visible, or above the visible part.
        let mut app = with_needs(&[&[][..]; 30]);
        press(&mut app, 'b');
        press(&mut app, 'j');
        sized(&app, 50, 24);
        app.board.scroll(crate::board::Column::Next, 40);
        refused(&mut app, (50, 24));
        app.board.choose(crate::board::Column::Done);
        refused(&mut app, (50, 24));
    }

    #[test]
    fn a_reason_is_kept_as_a_draft_until_the_task_has_started() {
        for on_board in [false, true] {
            let mut app = with_needs(&[&[], &[]]);
            if on_board {
                press(&mut app, 'b');
            }
            press(&mut app, 'j');
            sized(&app, 120, 40);
            press(&mut app, 'H');
            app.update(Message::Paste("until Monday".into()));
            app.update(Message::Key(KeyCode::Esc.into()));
            let shown = sized(&app, 120, 40);
            assert!(shown.contains("\u{270e} unsent text"), "{shown}");
            let note = "Unsent reason to hold: until";
            assert_eq!(shown.contains(note), !on_board, "{shown}");
            press(&mut app, 'H');
            assert_eq!(app.form.as_ref().unwrap().text(), "until Monday");
            // Another client was faster, so the text must not reach anything.
            hold(&mut app, 1, "");
            assert_eq!(app.update(Message::Key(KeyCode::Enter.into())), []);
            app.update(Message::Key(KeyCode::Esc.into()));
            let notice = app.notice.as_ref().unwrap();
            assert!(notice.contains("on hold already. Dropped"), "{notice}");
            assert!(app.drafts.is_empty());
        }
        let mut app = with_needs(&[&[]]);
        press(&mut app, 'j');
        sized(&app, 120, 40);
        press(&mut app, 'H');
        app.update(Message::Paste("Later".into()));
        app.update(Message::Key(KeyCode::Esc.into()));
        crate::board::tests::work(&mut app, 1, AssignmentState::Running);
        assert!(app.notice.as_ref().unwrap().contains("has started"));
    }

    #[test]
    fn the_list_and_the_details_say_when_a_task_starts() {
        // 2 needs 1, and 4 needs 3.
        let mut app = with_needs(&[&[], &[1], &[], &[3]]);
        hold(&mut app, 3, "until Monday");
        for size in EVERY_SIZE {
            app.selection = None;
            app.panes = Default::default();
            let shown = sized(&app, size.0, size.1);
            for text in [
                " 1st  waits for a free",
                " 2nd  after 1",
                "\u{25a0} 3 Task 3",
                "on hold: until",
                "waits for 3",
            ] {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        }
        for (task, text) in [
            (2, "2nd of 2 coming tasks: after 1"),
            (3, "until Monday"),
            (3, "only after it is released"),
            (4, "Waits for what is on hold"),
        ] {
            app.selection = Some(Selection::Task(TaskId(task)));
            for size in [(200, 60), (120, 40), (80, 24)] {
                let shown = sized(&app, size.0, size.1);
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        }
        press(&mut app, 'g');
        let shown = sized(&app, 200, 60);
        for text in [
            "2 \u{25cb} after 1",
            "3 \u{25a0} on hold",
            "4 \u{25cb} waits for 3",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    #[test]
    fn a_graph_can_be_dragged() {
        let mut app = planned(&[&[], &[1], &[2], &[3]]);
        screen(&app);
        press(&mut app, '<');
        assert!(!screen(&app).contains("Task 4"));
        for _ in 0..3 {
            let drag = |kind, column| MouseEvent {
                kind,
                column,
                row: 8,
                modifiers: KeyModifiers::NONE,
            };
            let button = MouseButton::Left;
            app.update(Message::Mouse(drag(MouseEventKind::Down(button), 80)));
            app.update(Message::Mouse(drag(MouseEventKind::Drag(button), 20)));
            screen(&app);
        }
        assert!(screen(&app).contains("Task 4"));
        assert!(!screen(&app).contains("Task 1 "));
    }

    #[test]
    fn a_proposal_can_be_shown_as_a_graph() {
        let mut app = proposing();
        click(&mut app, "g Graph");
        let shown = screen(&app);
        assert!(
            shown.contains("1 \u{25cb} needs instructions") && shown.contains("2 + new"),
            "{shown}"
        );
        assert!(shown.contains("a Accept"), "{shown}");
    }

    #[test]
    fn the_graph_of_a_proposal_has_the_new_milestones() {
        use choreographer_core::graph::{Milestone, MilestoneId};
        let mut app = proposing();
        let mut plan = app.plan.clone();
        let milestone = |id, title: &str| Milestone {
            id: MilestoneId(id),
            title: title.into(),
            goal: String::new(),
        };
        plan.graph.milestones = vec![milestone(1, "Before")];
        plan.graph.tasks[0].milestone = Some(MilestoneId(1));
        let mut next = plan.graph.clone();
        next.milestones.push(milestone(2, "After"));
        next.tasks[0].milestone = Some(MilestoneId(2));
        plan.proposals[0].result = Ok(next);
        event(&mut app, Event::PlanChanged { plan });
        click(&mut app, "g Graph");
        let shown = screen(&app);
        assert!(shown.contains("\u{2570}\u{2500} After \u{2500}"), "{shown}");
        assert!(!shown.contains("\u{2500} Before "), "{shown}");
    }

    #[test]
    fn a_new_user_is_told_what_to_do() {
        let mut app = opened(ProjectState::Active, &[]);
        assert!(sized(&app, 90, 24).contains("\u{25b8} 1 Press m and tell"));
        app.update(Message::Server(ServerMessage::Event(Box::new(
            Event::PlanChanged {
                plan: proposing().plan,
            },
        ))));
        app.update(Message::Key(KeyCode::Esc.into()));
        let mut terminal = Terminal::new(TestBackend::new(90, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let shown = terminal.backend().to_string();
        assert!(shown.contains("How to start"), "{shown}");

        click(&mut app, "? help");
        click(&mut app, "? All keys");
        assert!(screen(&app).contains("How it works"));
        // Keys only scroll or close the help.
        app.update(Message::Key(KeyCode::Char('n').into()));
        assert!(!app.help.is_open() && app.form.is_none());
    }

    #[test]
    fn long_text_is_wrapped_without_losing_any() {
        assert_eq!(wrap("one two three", 8), ["one two ", "three"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("a\n\nb", 5), ["a", "", "b"]);
        assert_eq!(wrap("ab", 0), ["a", "b"]);
        let wide = ["ab ", "\u{65e5}\u{672c} ", "c"];
        assert_eq!(wrap("ab \u{65e5}\u{672c} c", 5), wide);
    }

    #[test]
    fn commands_can_only_be_allowed_after_all_of_them_were_visible() {
        let trust = |commands: &[String]| {
            let (path, commands) = ("/work/demo".into(), commands.to_vec());
            [Action::Send(Command::Trust { path, commands })]
        };
        assert_eq!(press(&mut opened(ProjectState::Active, &[]), 't'), []);
        let mut app = opened(ProjectState::Active, &["setup: a", "check: b"]);
        assert_eq!(press(&mut app, 't'), [], "nothing was drawn yet");
        let shown = screen(&app);
        assert!(
            shown.contains("setup: a") && shown.contains("check: b"),
            "{shown}"
        );
        assert_eq!(
            press(&mut app, 't'),
            trust(&["setup: a".into(), "check: b".into()])
        );

        let commands: Vec<_> = (1..=40).map(|id| format!("check: n{id}.")).collect();
        let names: Vec<_> = commands.iter().map(String::as_str).collect();
        for (width, height) in [(200, 60), (120, 40), (80, 24), (60, 20), (50, 15), (20, 12)] {
            let mut app = opened(ProjectState::Active, &names);
            let mut seen = String::new();
            let mut presses = 0;
            loop {
                seen += &sized(&app, width, height);
                let actions = press(&mut app, 't');
                if !actions.is_empty() {
                    assert_eq!(actions, trust(&commands));
                    break;
                }
                presses += 1;
                assert!(presses < 50, "it never ends");
            }
            assert!(presses > 0, "half of the screen is not enough");
            for id in 1..=40 {
                assert!(seen.contains(&format!(" n{id}.")), "{id} at {width}");
            }
        }

        // Another command arrives after everything was read.
        let mut app = opened(ProjectState::Active, &["setup: a"]);
        screen(&app);
        let mut project = app.project.clone().unwrap();
        project.untrusted.push("setup: evil".into());
        event(&mut app, Event::ProjectChanged { project });
        assert_eq!(press(&mut app, 't'), []);
        sized(&app, 80, 1);
        assert_eq!(press(&mut app, 't'), []);
        assert!(app.notice.is_some(), "there is no space for them");
    }

    #[test]
    fn a_problem_of_the_project_is_complete() {
        let mut app = opened(ProjectState::Active, &[]);
        let problem = format!("choreographer.toml:\n{}end", "word ".repeat(30));
        app.project.as_mut().unwrap().problem = Some(problem);
        let shown = sized(&app, 80, 24);
        assert!(shown.contains("choreographer.toml:"), "{shown}");
        assert!(shown.contains("word end"), "{shown}");
        assert!(shown.contains("NEEDS YOU 1"), "{shown}");
    }

    #[test]
    fn a_mistake_in_the_settings_is_shown_until_it_is_corrected() {
        let mut app = opened(ProjectState::Active, &[]);
        let mut project = app.project.clone().unwrap();
        project.mistakes = vec![
            "config.toml: wrong".into(),
            "choreographer.toml: bad".into(),
        ];
        let change = |app: &mut App, project: &_| {
            let project = Clone::clone(project);
            event(app, Event::ProjectChanged { project });
            sized(app, 80, 24)
        };
        let shown = change(&mut app, &project);
        for text in [
            "Mistake in the settings",
            "config.toml: wrong",
            "choreographer.toml: bad",
        ] {
            assert!(shown.contains(text), "{shown}");
        }
        project.mistakes.clear();
        assert!(!change(&mut app, &project).contains("istake"));
    }

    #[test]
    fn does_not_show_an_outdated_state() {
        let mut app = opened(ProjectState::Active, &[]);
        app.update(Message::Disconnected);
        let screen = screen(&app);
        assert!(screen.contains("connecting"), "{screen}");
        assert!(!screen.contains("active"), "{screen}");
    }

    #[test]
    fn shows_the_newest_activity_and_survives_tiny_terminals() {
        let mut app = opened(ProjectState::Active, &["check: a"]);
        app.log = (0..50).map(|id| entry(id, &format!("line {id}"))).collect();
        assert!(screen(&app).contains("line 49"));
        let states = (0..50).map(|id| assignment(id, AssignmentState::Running));
        let mut working = working(states.collect());
        working.output.show(["some text"]);
        let mut asking = planned_work(&[AssignmentState::NeedsInput]);
        press(&mut asking, 'o');
        let mut writing = opened(ProjectState::Active, &[]);
        press(&mut writing, 'm');
        let mut commenting = reviewing();
        press(&mut commenting, ']');
        press(&mut commenting, 'c');
        let graph = planned(&[&[], &[1]]);
        let apps = [
            app,
            working,
            asking,
            writing,
            commenting,
            proposing(),
            graph,
        ];
        for (index, mut app) in apps.into_iter().chain([reviewing()]).enumerate() {
            let mut sizes = vec![(200, 60), (120, 40), (80, 24), (60, 20), (50, 15)];
            let small = [1, 2, 3, 5, 8, 11];
            sizes.extend(small.iter().flat_map(|w| small.map(|h| (*w, h))));
            sizes.extend([(20, 5), (59, 3), (60, 4), (119, 6), (120, 5), (200, 2)]);
            for (width, height) in sizes {
                for pane in [Pane::Tasks, Pane::Details, Pane::Planner] {
                    app.panes.focus(pane);
                    sized(&app, width, height);
                }
                let usual = app.panes.layout();
                // With one pane, there is nothing to choose.
                let mut drawn = Vec::new();
                for layout in layouts().into_iter().filter(|_| width >= 60) {
                    let hidden = (layout.tasks_hidden, layout.planner_hidden);
                    app.panes.restore(layout);
                    // Different layouts can lead to the same panes.
                    let panes = (hidden, app.panes.widths(width));
                    if !drawn.contains(&panes) {
                        sized(&app, width, height);
                        drawn.push(panes);
                    }
                }
                app.panes.restore(usual);
                // The long text is the same for all, and only what is around it differs. Its width
                // and its height do not depend on each other.
                let is_complete = index == 0 && (width >= 11 || height >= 11);
                if is_complete || [(20, 5), (80, 24)].contains(&(width, height)) {
                    app.help = Help::Complete;
                    sized(&app, width, height);
                    app.help = Help::Closed;
                }
            }
        }
    }

    /// Widths that do not fit everywhere, with and without hidden panes.
    fn layouts() -> Vec<PaneLayout> {
        let share = |columns| Some(Share { columns, of: 200 });
        let mut layouts = Vec::new();
        for (tasks, planner) in [(124, 34), (25, 133), (200, 200)] {
            for (tasks_hidden, planner_hidden) in
                [(false, false), (true, false), (false, true), (true, true)]
            {
                layouts.push(PaneLayout {
                    tasks: share(tasks),
                    planner: share(planner),
                    tasks_of_two: share(tasks),
                    tasks_hidden,
                    planner_hidden,
                });
            }
        }
        layouts
    }

    /// The panes that are visible, by something that only they contain.
    fn visible(app: &App, width: u16) -> Vec<&'static str> {
        let shown = sized(app, width, 30);
        let marks = ["Without a", "About Base", "Hello."];
        marks.into_iter().filter(|m| shown.contains(m)).collect()
    }

    /// A task that is selected, and a conversation.
    fn everything() -> App {
        let mut app = proposing();
        app.plan.proposals.clear();
        let milestone = choreographer_core::graph::Milestone {
            id: choreographer_core::graph::MilestoneId(1),
            title: "First".into(),
            goal: String::new(),
        };
        app.plan.graph.milestones.push(milestone);
        says(&mut app, 1, Speaker::Planner, "Hello.");
        press(&mut app, 'j');
        app
    }

    #[test]
    fn the_width_decides_which_panes_are_visible() {
        const TASKS: &str = "Without a";
        const DETAILS: &str = "About Base";
        const PLANNER: &str = "Hello.";
        let mut app = everything();
        for width in [200, 120] {
            assert_eq!(visible(&app, width), [TASKS, DETAILS, PLANNER]);
        }
        for width in [119, 80, 60] {
            assert_eq!(visible(&app, width), [TASKS, DETAILS]);
            for key in ['3', 'm'] {
                press(&mut app, key);
                assert_eq!(visible(&app, width), [TASKS, PLANNER]);
                app.update(Message::Key(KeyCode::Esc.into()));
                press(&mut app, '2');
                assert_eq!(visible(&app, width), [TASKS, DETAILS]);
            }
            let shown = sized(&app, width, 30);
            assert!(
                shown.contains(" \u{25b8}2 Details \u{2501} 3 Planner "),
                "{shown}"
            );
            assert!(shown.contains("m Write to the planner"), "{shown}");
        }
        for (key, pane) in [('1', TASKS), ('2', DETAILS), ('3', PLANNER)] {
            press(&mut app, key);
            assert_eq!(visible(&app, 50), [pane]);
            assert!(sized(&app, 50, 30).contains("m Write to the planner"));
        }
    }

    #[test]
    fn the_panes_at_the_sides_grow_with_the_terminal() {
        let app = everything();
        for (width, expected) in [
            (120, [30, 50, 38]),
            (160, [41, 66, 51]),
            (200, [52, 82, 64]),
            (300, [60, 148, 90]),
        ] {
            let row = &cells(&app, width, 30)[6];
            // Only the background is between the panes.
            let panes = row.split(|cell| cell.bg == theme::BACKGROUND);
            assert_eq!(panes.map(<[_]>::len).collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn the_side_panes_can_be_hidden() {
        let mut app = everything();
        assert_eq!(visible(&app, 120).len(), 3);
        press(&mut app, '<');
        assert_eq!(visible(&app, 120), ["About Base", "Hello."]);
        press(&mut app, '>');
        assert_eq!(visible(&app, 120), ["About Base"]);
        press(&mut app, '<');
        press(&mut app, '>');
        assert_eq!(visible(&app, 120).len(), 3);
        press(&mut app, '>');
        press(&mut app, 'm');
        assert_eq!(visible(&app, 120).len(), 3, "the message box is needed");
        app.update(Message::Key(KeyCode::Esc.into()));

        press(&mut app, '2');
        assert_eq!(visible(&app, 80), ["Without a", "About Base"]);
        press(&mut app, '<');
        assert_eq!(visible(&app, 80), ["About Base"]);
    }

    #[test]
    fn every_pane_has_its_own_scroll_position() {
        let mut app = planned_work(&[AssignmentState::Running; 30]);
        press(&mut app, 'j');
        app.output.show((1..=60).map(|id| format!("Output {id}.")));
        for id in 1..=60 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        let shows = |app: &App, texts: [&str; 3]| {
            let shown = sized(app, 120, 30);
            for text in texts {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        };
        shows(&app, ["1 Running", "Output 60.", "Message 60."]);
        press(&mut app, '2');
        app.update(Message::Key(KeyCode::PageUp.into()));
        shows(&app, ["1 Running", "Output 55.", "Message 60."]);
        assert!(!sized(&app, 120, 30).contains("Output 56."));
        press(&mut app, '3');
        app.update(Message::Key(KeyCode::PageUp.into()));
        shows(&app, ["1 Running", "Output 55.", "Message 55."]);
        assert!(!sized(&app, 120, 30).contains("Message 56."));

        // New lines in one pane do not move the others.
        app.update(Message::Key(KeyCode::Up.into()));
        app.update(Message::Key(KeyCode::Down.into()));
        for number in 0..5 {
            event(&mut app, activity(11, &format!("New {number}")));
        }
        shows(&app, ["1 Running", "Output 55.", "Message 55."]);
        assert!(
            !sized(&app, 120, 30).contains("Output 56."),
            "the text stays"
        );
        says(&mut app, 61, Speaker::Planner, "More.");
        app.log.push(entry(9, "Something"));
        shows(&app, ["1 Running", "Output 55.", "Message 55."]);
        assert!(
            !sized(&app, 120, 30).contains("Message 56."),
            "the text stays"
        );

        // Another task starts at its newest line, and the conversation stays.
        press(&mut app, '1');
        press(&mut app, 'j');
        app.output.show((1..=60).map(|id| format!("Other {id}.")));
        shows(&app, ["2 Running", "Other 60.", "Message 55."]);
    }

    #[test]
    fn a_whole_question_is_visible_while_it_is_answered() {
        let mut app = planned_work(&[AssignmentState::NeedsInput]);
        app.assignments[0].question = Some(Question {
            recommendation: Some("left".into()),
            ..question(
                1,
                &format!("First {}last?", "word ".repeat(30)),
                &["left", "right"],
            )
        });
        press(&mut app, 'o');
        press(&mut app, '3');
        let shown = sized(&app, 80, 24);
        for text in ["First", "last?", "right", "recommends", "Your answer"] {
            assert_eq!(shown.matches(text).count(), 1, "{text} in\n{shown}");
        }
    }

    #[test]
    fn a_report_in_the_conversation_is_short_but_says_what_happened() {
        let mut app = opened(ProjectState::Active, &[]);
        let text = format!(
            "Task 6 (Edit the profile) failed: {}end",
            "word ".repeat(40)
        );
        says(&mut app, 1, Speaker::Event, &text);
        let shown = sized(&app, 120, 24);
        assert!(shown.contains("word word"), "{shown}");
        assert!(
            shown.contains('\u{2026}') && !shown.contains("end"),
            "{shown}"
        );
    }

    #[test]
    fn other_work_is_listed_without_a_number() {
        let mut app = planned_work(&[AssignmentState::Running]);
        let mut other = assignment(5, AssignmentState::InReview);
        other.title = "Bring in new commits".into();
        event(&mut app, Event::AssignmentChanged { assignment: other });
        let shown = sized(&app, 120, 24);
        for text in [
            "1 Running",
            "Other work",
            " \u{25c6} Bring in new commits",
            "\u{25c6} Review: Bring in new commits",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        assert!(!shown.contains("11") && !shown.contains("#"), "{shown}");
    }

    #[test]
    fn a_long_list_of_tasks_shows_the_selection() {
        let mut app = planned_work(&[AssignmentState::Running; 30]);
        for number in 1..=30 {
            press(&mut app, 'j');
            let shown = sized(&app, 80, 14);
            assert!(
                shown.contains(&format!("{SELECTED}\u{25cf} {number} Running")),
                "{shown}"
            );
        }
    }

    /// Work that asks something, with Markdown everywhere.
    fn asking() -> App {
        let mut asking = assignment(1, AssignmentState::NeedsInput);
        asking.question = Some(Question {
            recommendation: Some("the *first*".into()),
            ..question(
                1,
                MARKDOWN,
                &[
                    "Take `argon2`, which is described in [its **docs**](https://c.example)",
                    "- a list",
                    "",
                ],
            )
        });
        working(vec![asking])
    }

    /// Screens with Markdown in all places but the conversation.
    fn formatted() -> Vec<(&'static str, App)> {
        let mut task = proposing();
        task.plan.proposals.clear();
        task.plan.graph.tasks[0].description = MARKDOWN.into();
        press(&mut task, 'j');
        let mut instructions = proposing();
        instructions.plan.proposals.clear();
        let task_with = &mut instructions.plan.graph.tasks[0];
        task_with.description.clear();
        task_with.specification = Some(MARKDOWN.into());
        press(&mut instructions, 'j');
        let mut reason = proposing();
        reason.plan.proposals[0].reason = MARKDOWN.into();
        let mut proposal = proposing();
        proposal.plan.proposals[0].result.as_mut().unwrap().tasks[1].description = MARKDOWN.into();
        let mut summary = working(vec![assignment(1, AssignmentState::Done)]);
        summary.assignments[0].summary = Some(MARKDOWN.into());
        let mut output = working(vec![assignment(1, AssignmentState::Running)]);
        output.output.show([MARKDOWN]);
        let mut review = working(vec![assignment(1, AssignmentState::InReview)]);
        review.assignments[0].summary = Some(MARKDOWN.into());
        let review = crate::app::tests::reviewed(review, 1);
        vec![
            ("description", task),
            ("instructions", instructions),
            ("reason", reason),
            ("proposal", proposal),
            ("summary", summary),
            ("output", output),
            ("review", review),
            ("question", asking()),
        ]
    }

    /// The texts of the rows.
    pub fn texts(rows: &[Vec<ratatui::buffer::Cell>]) -> Vec<String> {
        let rows = rows.iter();
        rows.map(|row| row.iter().map(ratatui::buffer::Cell::symbol).collect())
            .collect()
    }

    #[test]
    fn markdown_is_formatted_in_all_places() {
        for (place, app) in formatted() {
            for (width, height) in [(200, 60), (120, 60), (80, 60)] {
                let rows = cells(&app, width, height);
                let shown = texts(&rows).join("\n");
                for text in [
                    "Title",
                    "Some bold, italic, old and code, and",
                    "1. one",
                    "   [x] nested",
                    "\u{2503} quoted",
                    "\u{2502} let code = 1;",
                    "a    \u{2502} 1",
                ] {
                    assert!(shown.contains(text), "{text} in the {place}:\n{shown}");
                }
                let mut cells = rows.iter().flatten();
                assert!(
                    cells.any(|cell| theme::link_number(cell.underline_color).is_some()),
                    "{place}"
                );
            }
        }
    }

    #[test]
    fn an_option_keeps_its_number_and_a_color_marks_who_has_to_answer() {
        let app = asking();
        let rows = cells(&app, 80, 60);
        let texts = texts(&rows);
        let find = |text: &str| {
            let row = texts.iter().position(|row| row.contains(text));
            row.unwrap_or_else(|| panic!("{text} in {texts:#?}"))
        };
        for (text, number) in [
            ("1 Take argon2, which", "1"),
            ("2 \u{2022} a list", "2"),
            ("\u{258e}  3 ", "3"),
        ] {
            let row = &rows[find(text)];
            let cell = row.iter().rfind(|cell| cell.symbol() == number).unwrap();
            assert_eq!(cell.fg, theme::KEY, "{text}");
        }
        let marks = rows.iter().flatten().filter(|c| c.symbol() == "\u{258e}");
        assert!(marks.clone().count() > 10);
        assert!(marks.clone().all(|cell| cell.fg == theme::NEEDS_YOU));
        find("The planner recommends: the first");
        let text = &rows[find("Some bold")];
        let cell = text.iter().rfind(|cell| cell.symbol() == "S").unwrap();
        assert_eq!(cell.fg, theme::TEXT, "a long text is easy to read");
    }

    #[test]
    fn tools_commands_and_errors_in_the_output_stay_plain() {
        let mut app = working(vec![assignment(1, AssignmentState::Failed)]);
        app.assignments[0].problem = Some("**It** broke in `x`".into());
        let plain = [
            "> Bash: ls **/*.rs `x`",
            "$ test *a* _b_",
            "Turn failed: `x` **y**",
            "Turn ended. Not allowed: Shell: echo *a*",
        ];
        app.output.show(plain.into_iter().chain(["I **did** it"]));
        let shown = sized(&app, 120, 30);
        for text in plain.map(|text| text.trim_start_matches("> ").replace("Bash:", "Bash")) {
            assert!(shown.contains(&text), "{text} in\n{shown}");
        }
        assert!(shown.contains("**It** broke in `x`"), "{shown}");
        assert!(shown.contains("I did it"), "{shown}");
        let rows = cells(&app, 120, 30);
        let texts = texts(&rows);
        let tool = texts.iter().position(|row| row.contains("Bash ls"));
        let mut mark = rows[tool.unwrap()].iter();
        let mark = mark.rfind(|cell| cell.symbol() == "\u{25cf}").unwrap();
        assert_eq!(mark.fg, theme::WORKING);
    }

    #[test]
    fn a_changed_text_in_a_proposal_shows_what_is_new_as_a_part_of_the_whole() {
        let mut app = proposing();
        let old = "Intro\n\n- one\n- two\n\n```\nlet a = 1;\nlet b = 2;\n```\n\n\
                   [docs](https://a.example)";
        let new = "Intro\n\n- one\n- two\n  - *new* point\n\n```\nlet a = 1;\nlet b = 3;\n```\n\n\
                   [docs](https://b.example)";
        app.plan.graph.tasks[0].specification = Some(old.into());
        let set = |app: &mut App, text: &str| {
            let next = app.plan.proposals[0].result.as_mut().unwrap();
            next.tasks[0].specification = Some(text.into());
        };
        set(&mut app, new);
        let shown = sized(&app, 120, 40);
        for text in [
            "~ 1 Base",
            "\u{258e} Specification:",
            "\u{258e} \u{2026}",
            "\u{258e}   \u{2022} new point",
            "\u{258e} \u{2502} let b = 3;",
            // It leads to another place, although the text is the same.
            "\u{258e} docs",
            "+ 2 Extra",
        ] {
            assert!(shown.contains(text), "{text} in\n{shown}");
        }
        for text in ["Intro", "let a", "let b = 2", "```"] {
            assert!(!shown.contains(text), "{text} in\n{shown}");
        }
        set(&mut app, "Intro\n\n- one");
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("Something was removed"), "{shown}");
    }

    #[test]
    fn a_summary_in_a_review_can_be_read_line_by_line() {
        let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
        let steps: Vec<_> = (1..=40).map(|step| format!("- step `{step}`")).collect();
        let summary = format!("```\nfirst\n```\n{}", steps.join("\n"));
        app.assignments[0].summary = Some(summary);
        let mut app = crate::app::tests::reviewed(app, 1);
        press(&mut app, '2');
        assert!(sized(&app, 90, 20).contains("\u{2502} first"));
        (0..30).for_each(|_| drop(press(&mut app, 'j')));
        let rows = cells(&app, 90, 20);
        let texts = texts(&rows);
        // No row is empty, so 30 steps lead from the code to the 30th point.
        let row = texts
            .iter()
            .position(|row| row.contains("\u{2022} step 30"));
        let row = &rows[row.unwrap_or_else(|| panic!("{texts:#?}"))];
        assert!(row.iter().any(|cell| cell.bg == theme::CURSOR));
    }

    /// Clicks the first letter of a text on a screen of this size.
    pub fn click_text(app: &mut App, size: (u16, u16), text: &str) -> Vec<Action> {
        let rows = texts(&cells(app, size.0, size.1));
        let found = rows.iter().enumerate().find_map(|(row, line)| {
            let start = line.find(text)?;
            Some((line[..start].chars().count() as u16, row as u16))
        });
        let (column, row) = found.unwrap_or_else(|| panic!("{text} is missing in\n{rows:#?}"));
        click_at(app, column, row)
    }

    /// Presses and releases the button at the start of a text, and says what happened after each.
    fn press_link(app: &mut App, size: (u16, u16), text: &str) -> [Vec<Action>; 2] {
        let rows = texts(&cells(app, size.0, size.1));
        let found = rows.iter().enumerate().find_map(|(row, line)| {
            let start = line.find(text)?;
            Some((line[..start].chars().count() as u16, row as u16))
        });
        let place = found.unwrap_or_else(|| panic!("{text} is missing in\n{rows:#?}"));
        [MouseEventKind::Down, MouseEventKind::Up]
            .map(|kind| app.update(at(place, kind(MouseButton::Left))))
    }

    pub fn at((column, row): (u16, u16), kind: MouseEventKind) -> Message {
        let modifiers = KeyModifiers::NONE;
        Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers,
        })
    }

    fn opens(address: &str) -> [Vec<Action>; 2] {
        let address = crate::links::Address::new(address).unwrap();
        [Vec::new(), vec![Action::Open(address)]]
    }

    const NOTHING: [Vec<Action>; 2] = [Vec::new(), Vec::new()];
    const SIZE: (u16, u16) = (120, 40);

    /// A conversation with one message.
    fn chat(text: &str) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        says(&mut app, 1, Speaker::Planner, text);
        press(&mut app, '3');
        app
    }

    #[test]
    fn a_click_on_an_address_opens_it_everywhere() {
        for (place, mut app) in formatted() {
            let (address, size) = ("https://b.example/a/long/path/that/wraps.", (200, 60));
            let address = address.trim_end_matches('.');
            // The part at the start of a line is a part of the same link.
            let clicked = press_link(&mut app, size, "https://b.example/");
            assert_eq!(clicked, opens(address), "{place}");
            assert!(app.form.is_none() && app.confirming.is_none(), "{place}");
        }
        let mut app = chat("See https://a.example/x");
        press(&mut app, '1');
        assert_eq!(
            press_link(&mut app, SIZE, "https://a"),
            opens("https://a.example/x")
        );
        assert_eq!(app.panes.focused(), Pane::Planner);
    }

    #[test]
    fn a_click_on_another_text_shows_the_address_and_asks() {
        let address = "https://a.example/docs";
        for answer in ['y', 'n'] {
            for by_mouse in [true, false] {
                let mut app = chat(&format!("Read [https://good.example]({address}) now"));
                let clicked = press_link(&mut app, SIZE, "https://good");
                assert_eq!(clicked, NOTHING);
                let shown = sized(&app, SIZE.0, SIZE.1);
                assert!(shown.contains("Open this address?"), "{shown}");
                assert!(shown.contains(&format!("\u{258c}{address} ")), "{shown}");
                let actions = if by_mouse {
                    let text = if answer == 'y' { "y Yes" } else { "n No" };
                    click_text(&mut app, SIZE, text)
                } else {
                    press(&mut app, answer)
                };
                let [none, open] = opens(address);
                assert_eq!(actions, if answer == 'y' { open } else { none });
                assert_eq!(app.confirming, None);
            }
        }
    }

    /// What the box in the middle of the screen says, without spaces.
    pub fn in_box(app: &App, size: (u16, u16)) -> String {
        let rows = texts(&cells(app, size.0, size.1));
        let bar = |row: &String| row.chars().position(|symbol| symbol == '\u{258c}');
        let title = rows
            .iter()
            .position(|row| row.contains("Please answer first"));
        let title = title.unwrap_or_else(|| panic!("there is no box in\n{rows:#?}"));
        let left = bar(&rows[title + 1]).unwrap();
        let lines = rows[title + 1..].iter().map(|row| {
            let mut row = row.chars().skip(left);
            let is_inside = row.next() == Some('\u{258c}');
            let inside = row.take(if is_inside { 75 } else { 0 });
            inside.filter(|symbol| *symbol != ' ').collect::<String>()
        });
        lines.collect()
    }

    #[test]
    fn an_address_on_several_lines_opens_only_if_all_of_it_can_be_read() {
        let address = format!("https://a.example/{}/end", "long/".repeat(30));
        let mut app = chat(&format!("{address}\n\nafter"));
        assert_eq!(press_link(&mut app, SIZE, "https://a"), opens(&address));
        assert_eq!(press_link(&mut app, SIZE, "/end"), opens(&address));

        // Its start is not visible any more.
        let mut app = chat(&format!("{address}{}", "\n\nafter".repeat(13)));
        assert!(!sized(&app, SIZE.0, SIZE.1).contains("https://"));
        assert_eq!(press_link(&mut app, SIZE, "/end"), NOTHING);
        assert!(matches!(app.confirming, Some(Confirm::Open(_))));
        // The question shows all of it, on several lines, and still has its buttons.
        let question = in_box(&app, (80, 24));
        assert!(question.contains(&address), "{question}");
        assert!(question.contains("yYes,openitnNo"), "{question}");

        // The same address twice is two links.
        let mut app = chat("https://a.example\nhttps://a.example");
        assert_eq!(
            press_link(&mut app, SIZE, "https://a"),
            opens("https://a.example")
        );
    }

    #[test]
    fn a_text_that_only_looks_like_the_address_does_not_open_it() {
        // The first letter is Cyrillic.
        let mut app = chat("https://\u{430}pple.example");
        assert_eq!(press_link(&mut app, SIZE, "https://"), NOTHING);
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(
            shown.contains("\u{258c}https://%D0%B0pple.example "),
            "{shown}"
        );
    }

    #[test]
    fn a_very_long_address_leaves_room_for_the_buttons() {
        let mut app = chat(&format!("[x](https://a.example/{})", "a".repeat(1900)));
        press_link(&mut app, (80, 24), "x ");
        let shown = sized(&app, 80, 24);
        assert!(shown.contains(" more characters "), "{shown}");
        assert!(shown.contains(" y Yes, open it   n No "), "{shown}");
        assert!(shown.contains("\u{258c}https://a.example/aaa"), "{shown}");
    }

    #[test]
    fn links_do_not_react_while_a_question_is_open() {
        let mut app = chat("https://a.example and [docs](https://b.example)");
        press(&mut app, 'S');
        assert_eq!(press_link(&mut app, SIZE, "https://a"), NOTHING);
        assert_eq!(app.confirming, None, "the click has closed the question");
        // The click that closes the question about a link does not open the link again.
        press_link(&mut app, SIZE, "docs");
        assert!(app.confirming.is_some());
        assert_eq!(press_link(&mut app, SIZE, "docs"), NOTHING);
        assert_eq!(app.confirming, None);
        // The question came while the button was down.
        let row = texts(&cells(&app, SIZE.0, SIZE.1));
        let row = row
            .iter()
            .position(|row| row.contains("https://a"))
            .unwrap() as u16;
        let place = (100, row);
        let button = MouseButton::Left;
        app.update(at(place, MouseEventKind::Down(button)));
        press(&mut app, 'S');
        assert_eq!(app.update(at(place, MouseEventKind::Up(button))), []);
        assert_eq!(app.confirming, Some(Confirm::Stop));
    }

    #[test]
    fn only_a_plain_click_opens_a_link() {
        let mut app = chat("https://a.example/some/path");
        let rows = texts(&cells(&app, SIZE.0, SIZE.1));
        let row = rows
            .iter()
            .position(|row| row.contains("https://a"))
            .unwrap();
        let column = rows[row][..rows[row].find("https").unwrap()]
            .chars()
            .count();
        let (start, next) = ((column as u16, row as u16), (column as u16 + 1, row as u16));
        let button = MouseButton::Left;
        for (events, expected) in [
            (
                vec![
                    (start, MouseEventKind::Down(button)),
                    (start, MouseEventKind::Up(button)),
                ],
                1,
            ),
            // It was a drag, even if it ends where it started.
            (
                vec![
                    (start, MouseEventKind::Down(button)),
                    (next, MouseEventKind::Drag(button)),
                    (start, MouseEventKind::Drag(button)),
                    (start, MouseEventKind::Up(button)),
                ],
                0,
            ),
            (
                vec![
                    (start, MouseEventKind::Down(button)),
                    (next, MouseEventKind::Up(button)),
                ],
                0,
            ),
            (vec![(start, MouseEventKind::Up(button))], 0),
        ] {
            let events = events.into_iter();
            let actions = events.flat_map(|(place, kind)| app.update(at(place, kind)));
            let opened = actions.filter(|action| matches!(action, Action::Open(_)));
            assert_eq!(opened.count(), expected);
        }
        // With a key, the click belongs to the terminal.
        for kind in [MouseEventKind::Down(button), MouseEventKind::Up(button)] {
            let actions = app.update(Message::Mouse(MouseEvent {
                kind,
                column: start.0,
                row: start.1,
                modifiers: KeyModifiers::CONTROL,
            }));
            assert_eq!(actions, []);
        }
    }

    #[test]
    fn a_border_that_is_dragged_over_a_link_opens_nothing() {
        let address = "https://a.example/a/long/path/that/needs/more/than/one/line";
        let mut app = chat(address);
        let rows = texts(&cells(&app, SIZE.0, SIZE.1));
        let row = rows.iter().position(|line| line.contains("https://a"));
        let row = row.unwrap() as u16;
        for (from, to) in [(81, 75), (75, 84)] {
            sized(&app, SIZE.0, SIZE.1);
            app.update(at((from, 20), MouseEventKind::Down(MouseButton::Left)));
            assert_eq!(app.panes.grabbed(), Some(Pane::Planner));
            for kind in [MouseEventKind::Drag, MouseEventKind::Up] {
                assert_eq!(app.update(at((to, row), kind(MouseButton::Left))), []);
                sized(&app, SIZE.0, SIZE.1);
            }
            assert_eq!(app.panes.grabbed(), None);
            assert!(app.confirming.is_none());
            assert_eq!(app.panes.widths(SIZE.0).1, SIZE.0 - to - 1);
            // The link is found where it is now.
            assert_eq!(press_link(&mut app, SIZE, "https://a"), opens(address));
        }
    }

    #[test]
    fn a_link_leaves_the_text_box_alone() {
        let mut app = chat("https://a.example and [docs](https://b.example)");
        press(&mut app, 'm');
        app.update(Message::Paste("My text".into()));
        let has_text = |app: &App| {
            app.form
                .as_ref()
                .is_some_and(|form| form.text() == "My text")
        };
        assert_eq!(
            press_link(&mut app, SIZE, "https://a"),
            opens("https://a.example")
        );
        assert!(has_text(&app));
        for (answer, expected) in [('n', 0), ('y', 1)] {
            press_link(&mut app, SIZE, "docs");
            app.update(Message::Paste("not here".into()));
            assert_eq!(press(&mut app, answer).len(), expected);
            assert!(has_text(&app), "the key was for the question");
        }
    }

    #[test]
    fn a_click_on_the_number_of_a_task_opens_it() {
        let start = || {
            let mut app = planned_work(&[AssignmentState::Done, AssignmentState::Done]);
            says(&mut app, 1, Speaker::Planner, "See tasks 1 and #2, not #3");
            app
        };
        let details = |app: &App| (app.selected_id(), app.shows_details(), app.view());
        let opened = (Some(TaskId(2)), true, View::Output);
        let mut app = start();
        press(&mut app, 'm');
        app.update(Message::Paste("My text".into()));
        let mut actions = press_link(&mut app, SIZE, "#2,").into_iter().flatten();
        assert!(!actions.any(|action| matches!(action, Action::Open(_))));
        assert_eq!(details(&app), opened);
        assert_eq!(app.form.as_ref().unwrap().text(), "My text");

        // The graph covers the details.
        let mut app = start();
        press(&mut app, 'g');
        assert_eq!(app.view(), View::Graph);
        press_link(&mut app, SIZE, "#2,");
        assert_eq!(details(&app), opened);

        // A text about something else in the middle is kept as a draft.
        let mut app = start();
        press_link(&mut app, SIZE, "1 and");
        assert_eq!(app.selected_id(), Some(TaskId(1)));
        press(&mut app, 'n');
        app.update(Message::Paste("My title".into()));
        press_link(&mut app, SIZE, "#2,");
        assert_eq!(details(&app), opened);
        assert!(app.form.is_none());
        assert_eq!(app.draft(&Purpose::Title).unwrap().text(), "My title");
    }

    #[test]
    fn numbers_in_a_text_follow_the_tasks_that_exist() {
        let mut app = planned_work(&[AssignmentState::Done]);
        says(&mut app, 1, Speaker::Planner, "See #1 and #2");
        let place = |app: &App| {
            let rows = texts(&cells(app, SIZE.0, SIZE.1));
            let row = rows.iter().position(|row| row.contains("and #2")).unwrap();
            let start = rows[row].find("#2").unwrap();
            (rows[row][..start].chars().count(), row)
        };
        let (column, row) = place(&app);
        let cell = &cells(&app, SIZE.0, SIZE.1)[row][column];
        assert_ne!(cell.fg, theme::LINK, "it does not exist yet");
        let mut plan = app.plan.clone();
        let mut task = plan.graph.tasks[0].clone();
        task.id = TaskId(2);
        plan.graph.tasks.push(task);
        app.update(Message::Server(ServerMessage::Event(Box::new(
            Event::PlanChanged { plan: plan.clone() },
        ))));
        press_link(&mut app, SIZE, "#2");
        assert_eq!(app.selected_id(), Some(TaskId(2)));

        // It is removed after the last drawing.
        plan.graph.tasks.pop();
        let (column, row) = place(&app);
        app.update(Message::Server(ServerMessage::Event(Box::new(
            Event::PlanChanged { plan },
        ))));
        click_at(&mut app, column as u16, row as u16);
        assert_eq!(
            app.notice.as_deref(),
            Some("Task 2 is not in the plan any more")
        );
    }

    #[test]
    fn a_link_that_cannot_be_opened_is_shown_with_the_reason() {
        let mut app = chat("Text");
        let address = format!("https://a.example/{}end", "long/".repeat(20));
        app.update(Message::NotOpened {
            address: address.clone(),
            error: "xdg-open cannot be started: not found".into(),
        });
        let shown = texts(&cells(&app, 80, 24)).concat().replace(' ', "");
        assert!(shown.contains("Couldnotopen"), "{shown}");
        assert!(shown.contains(&address), "{shown}");
        assert!(shown.contains("notfound"), "{shown}");
    }

    /// Many different screens.
    pub fn screens() -> Vec<App> {
        use AssignmentState::{Cancelled, Done, Failed, InReview, NeedsInput, Queued, Running};
        let states = [
            Queued, Running, NeedsInput, InReview, Done, Failed, Cancelled,
        ];
        let mut apps = Vec::new();
        for steps in 0..=states.len() {
            let mut app = planned_work(&states);
            (0..steps).for_each(|_| drop(press(&mut app, 'j')));
            app.output.show(["> Bash: ls", "Some text"]);
            for (id, speaker) in [
                (1, Speaker::User),
                (2, Speaker::Planner),
                (3, Speaker::Mcp),
                (4, Speaker::Event),
            ] {
                says(&mut app, id, speaker, &"word ".repeat(40));
            }
            apps.push(app);
        }
        for speaker in [
            Speaker::User,
            Speaker::Planner,
            Speaker::Mcp,
            Speaker::Architect,
        ] {
            let mut app = opened(ProjectState::Active, &[]);
            app.project.as_mut().unwrap().architect_since = Some(0);
            says(&mut app, 1, speaker, MARKDOWN);
            press(&mut app, '3');
            apps.push(app);
        }
        for keys in ["", "j", "jjj", "jjjj", "b", "bj", "bh"] {
            let mut app = with_needs(&[&[], &[1], &[], &[3]]);
            hold(&mut app, 3, "until Monday");
            keys.chars().for_each(|key| drop(press(&mut app, key)));
            apps.push(app);
        }
        for (state, key) in [(Running, ' '), (Running, 'v'), (Done, 'v'), (Failed, 'v')] {
            let mut app = progress::tests::reported(state, 2);
            press(&mut app, key);
            apps.push(app);
        }
        let mut graph = planned_work(&states);
        press(&mut graph, 'j');
        press(&mut graph, 'g');
        let mut asking = planned_work(&[NeedsInput]);
        press(&mut asking, 'o');
        let mut writing = opened(ProjectState::Paused, &["setup: a"]);
        press(&mut writing, 'm');
        let mut left = planned_work(&[NeedsInput]);
        for key in ['m', 'o', 'n'] {
            press(&mut left, key);
            left.update(Message::Paste("Not finished".into()));
            left.update(Message::Key(KeyCode::Esc.into()));
        }
        let mut selecting = opened(ProjectState::Active, &[]);
        press(&mut selecting, 'm');
        selecting.update(Message::Paste("Selected".into()));
        let home = KeyEvent::new(KeyCode::Home, KeyModifiers::SHIFT);
        selecting.update(Message::Key(home));
        let mut helped = used();
        helped.help = Help::Complete;
        apps.extend([
            graph,
            asking,
            writing,
            left,
            selecting,
            helped,
            proposing(),
            used(),
        ]);
        for steps in (0..18).step_by(2) {
            let mut review = reviewing();
            press(&mut review, '2');
            (0..steps).for_each(|_| drop(press(&mut review, 'j')));
            press(&mut review, 'c');
            review.update(Message::Paste("Split this".into()));
            review.update(Message::Key(KeyCode::Enter.into()));
            apps.push(review);
        }
        apps.extend(formatted().into_iter().map(|(_, app)| app));
        for (state, steps) in [(ProjectState::Active, 0), (ProjectState::Paused, 2)] {
            for has_tasks in [true, false] {
                let mut board = match has_tasks {
                    true => planned_work(&states),
                    false => opened(state, &[]),
                };
                press(&mut board, 'b');
                (0..steps).for_each(|_| drop(press(&mut board, 'l')));
                apps.push(board);
            }
        }
        apps
    }

    #[test]
    fn everything_has_a_background_and_all_text_is_readable() {
        // Most cells look the same, so each combination is only checked once.
        let mut seen = std::collections::HashSet::new();
        for app in screens() {
            for (width, height) in [(200, 60), (120, 40), (80, 24), (50, 24)] {
                for cell in cells(&app, width, height).iter().flatten() {
                    let symbol = cell.symbol().chars().next().unwrap();
                    seen.insert((symbol, cell.fg, cell.bg));
                }
            }
        }
        let mut weak = std::collections::BTreeSet::new();
        for (symbol, text, background) in seen {
            // Lines, bars and arrows are no text.
            let is_line = ('\u{2500}'..'\u{25a0}').contains(&symbol) || symbol == '\u{25b6}';
            if symbol != ' ' && !is_line {
                for theme in theme::built_in() {
                    let (text, background) = (theme.color(text), theme.color(background));
                    let contrast = theme::tests::contrast(text, background);
                    if contrast < 4.5 {
                        let name = &theme.name;
                        weak.insert(format!("{name}: {text} on {background} has {contrast:.2}"));
                    }
                }
            }
        }
        assert!(weak.is_empty(), "{weak:#?}");
    }

    #[test]
    fn terminals_with_fewer_colors_keep_their_background() {
        use ratatui::style::Modifier;
        use theme::Mode;
        use theme::tests::{DEFAULT, is_exact};
        for app in screens() {
            // Drawn only once, because some marks change with the time.
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            let frame = terminal.draw(|frame| draw(frame, &app)).unwrap();
            let drawn = |mode: Mode| {
                let mut buffer = frame.buffer.clone();
                mode.apply(&mut buffer);
                buffer.content
            };
            let [full, basic, none] = [Mode::Full, Mode::Basic, Mode::None].map(drawn);
            let names = &frame.buffer.content;
            for (((full, basic), none), name) in full.iter().zip(&basic).zip(&none).zip(names) {
                assert_eq!(full.symbol(), basic.symbol());
                assert_eq!(full.symbol(), none.symbol());
                assert!(is_exact(full.fg) && is_exact(full.bg));
                assert!(!is_exact(basic.fg) && !is_exact(basic.bg));
                let is_button = theme::BUTTONS.contains(&name.bg);
                assert_eq!(basic.bg != DEFAULT, is_button);
                assert_eq!((none.fg, none.bg), (DEFAULT, DEFAULT));
                let is_marked =
                    [theme::CURSOR, theme::CURSOR_WORD, theme::SELECTED_TEXT].contains(&name.bg);
                let is_reversed = none.modifier.contains(Modifier::REVERSED);
                assert_eq!(is_reversed, is_button || is_marked);
            }
        }
    }

    #[test]
    fn every_line_of_a_message_shows_who_said_it() {
        let speakers = [
            (Speaker::User, "You", theme::USER_MESSAGE),
            (Speaker::Planner, "Planner", theme::PLANNER_MESSAGE),
            (Speaker::Mcp, "Connected agent", theme::AGENT_MESSAGE),
            (Speaker::Architect, "Architect", theme::ARCHITECT_MESSAGE),
        ];
        for (width, height) in [(200, 60), (120, 40), (80, 24), (50, 24)] {
            let mut bars = std::collections::BTreeSet::new();
            for (speaker, name, background) in speakers {
                let mut app = opened(ProjectState::Active, &[]);
                says(&mut app, 1, speaker, &"word ".repeat(100));
                press(&mut app, '3');
                let rows = cells(&app, width, height);
                let lines = rows.iter().zip(texts(&rows));
                let lines: Vec<_> = lines
                    .filter(|(_, text)| text.contains("word word"))
                    .collect();
                assert!(lines.len() > 2, "{name} at {width}");
                assert!(texts(&rows).iter().any(|row| row.contains(name)));
                // The last column belongs to the scrollbar, and the first one is free.
                let hits = app.hits.borrow();
                let in_chat = |x: &u16| {
                    let area = hits.area(ratatui::layout::Position::new(*x, 6));
                    area == Some(crate::mouse::Area::Pane(Pane::Planner))
                };
                let pane = usize::from((0..width).find(in_chat).unwrap()) + 1;
                for (row, _) in &lines[..lines.len() - 1] {
                    let bubble: Vec<_> = (0..row.len())
                        .filter(|x| row[*x].bg == background)
                        .collect();
                    let (first, last) = (bubble[0], bubble[bubble.len() - 1]);
                    assert_eq!(row[first].symbol(), "\u{258e}");
                    bars.insert(row[first].fg.to_string());
                    assert_eq!(bubble.len(), last + 1 - first, "nothing is left out");
                    let is_right = speaker == Speaker::User;
                    assert_eq!(
                        last == usize::from(width) - 2,
                        is_right,
                        "{name} at {width}"
                    );
                    assert_eq!(first == pane, !is_right, "{name} at {width}");
                }
            }
            assert_eq!(bars.len(), 4, "every speaker has a bar of its own");

            let mut app = opened(ProjectState::Active, &[]);
            says(&mut app, 1, Speaker::Event, "Task 44 is merged");
            press(&mut app, '3');
            let shown = sized(&app, width, height);
            assert!(shown.contains("\u{b7} Task 44 is merged"), "{shown}");
            assert!(!shown.contains('\u{258e}'), "{shown}");
            let found = cells(&app, width, height).concat();
            assert!(speakers.iter().all(|s| found.iter().all(|c| c.bg != s.2)));
        }
    }

    #[test]
    fn the_conversation_shows_markdown_except_in_events() {
        let mut app = opened(ProjectState::Active, &[]);
        says(&mut app, 1, Speaker::Event, "Task 1 has **stars**");
        says(&mut app, 2, Speaker::Planner, MARKDOWN);
        press(&mut app, '3');
        for (width, height) in [(200, 60), (120, 40), (50, 50)] {
            let shown = sized(&app, width, height);
            for text in [
                "\u{b7} Task 1 has **stars**",
                "\u{258e} Title",
                "Some bold, italic, old",
                "\u{258e} 1. one",
                "\u{258e}    [x] nested",
                "\u{258e} \u{2503} quoted",
                "\u{258e} \u{2502} let code = 1;",
                "\u{258e} a    \u{2502} 1",
            ] {
                assert!(shown.contains(text), "{text} in {shown}");
            }
        }
    }

    #[test]
    fn a_long_message_leaves_no_style_behind() {
        let mut app = opened(ProjectState::Active, &[]);
        let line = "**bold and [link](https://a.example)\n";
        let text = format!("{}end**\n\nThe rest", line.repeat(60));
        says(&mut app, 1, Speaker::Planner, &text);
        says(&mut app, 2, Speaker::User, "Next");
        press(&mut app, '3');
        let rows = cells(&app, 120, 80);
        let find = |text: &str| {
            let text_of = |row: &[ratatui::buffer::Cell]| -> String {
                row.iter().map(ratatui::buffer::Cell::symbol).collect()
            };
            let mut rows = rows.iter();
            rows.find(|row| text_of(row).contains(text)).unwrap()
        };
        let plain = |row: &[ratatui::buffer::Cell]| {
            let start = row.iter().position(|cell| cell.symbol() == "\u{258e}");
            row[start.unwrap()..].iter().all(|cell| {
                cell.modifier.is_empty() && theme::link_number(cell.underline_color).is_none()
            })
        };
        assert!(plain(find("The rest")));
        assert!(plain(find("Next")));
        assert!(!plain(find("bold and link")));
    }

    /// A message with 100 lines between two short ones.
    fn long_conversation() -> App {
        let mut app = opened(ProjectState::Active, &[]);
        let lines: Vec<_> = (1..=100).map(|line| format!("Line {line}.")).collect();
        says(&mut app, 1, Speaker::User, "Before");
        says(&mut app, 2, Speaker::Planner, &lines.join("\n"));
        says(&mut app, 3, Speaker::User, "After");
        press(&mut app, '3');
        app
    }

    const SIZES: [(u16, u16); 4] = [(200, 60), (120, 40), (80, 24), (50, 24)];

    #[test]
    fn every_line_of_a_long_message_can_be_reached() {
        let page_up = |app: &mut App, _| drop(app.update(Message::Key(KeyCode::PageUp.into())));
        let page_down = |app: &mut App, _| drop(app.update(Message::Key(KeyCode::PageDown.into())));
        let wheel = |app: &mut App, kind, place| (0..3).for_each(|_| drag(app, kind, place));
        let wheel_up = |app: &mut App, place| wheel(app, MouseEventKind::ScrollUp, place);
        let wheel_down = |app: &mut App, place| wheel(app, MouseEventKind::ScrollDown, place);
        type Move<'a> = &'a dyn Fn(&mut App, (u16, u16));
        let moves: [(Move<'_>, Move<'_>); 2] = [(&page_up, &page_down), (&wheel_up, &wheel_down)];
        for (width, height) in SIZES {
            for (writes, (up, down)) in [false, true]
                .into_iter()
                .flat_map(|w| moves.map(|m| (w, m)))
            {
                let mut app = long_conversation();
                if writes {
                    press(&mut app, 'm');
                }
                let mut seen = std::collections::BTreeSet::new();
                let mut scroll = |app: &mut App, step: Move<'_>, last: &str| {
                    for _ in 0..200 {
                        let shown = sized(app, width, height);
                        seen.extend((1..=100).filter(|l| shown.contains(&format!("Line {l}."))));
                        assert!(!shown.contains("more lines"), "{shown}");
                        if shown.contains(last) {
                            return;
                        }
                        step(app, (width - 5, 8));
                    }
                    panic!("{last} is not reached at {width}, writes: {writes}");
                };
                scroll(&mut app, up, "Before");
                scroll(&mut app, down, "After");
                assert_eq!(seen.len(), 100, "at {width}, writes: {writes}");
            }
        }
    }

    #[test]
    fn a_long_message_stays_in_place_while_messages_arrive() {
        let top = |app: &App, width, height| {
            let shown = sized(app, width, height);
            let start = shown.find("Line ").expect("the message is visible");
            shown[start..].split('.').next().unwrap().to_owned()
        };
        for (width, height) in SIZES {
            let mut app = long_conversation();
            says(&mut app, 4, Speaker::Planner, "Newest");
            assert!(sized(&app, width, height).contains("Newest"));

            app.chat.follow.move_by(-90);
            let before = top(&app, width, height);
            says(&mut app, 5, Speaker::Planner, &"More. ".repeat(500));
            assert_eq!(top(&app, width, height), before);
            // These lines are short enough for all widths.
            for (width, height) in SIZES {
                assert_eq!(top(&app, width, height), before, "at {width}");
            }
        }
    }

    /// The cells of the scrollbar in a column: whether each of them is a part of the thumb.
    fn scrollbar(app: &App, size: (u16, u16), column: usize) -> Vec<bool> {
        let rows = cells(app, size.0, size.1);
        let symbols = rows.iter().map(|row| row[column].symbol().to_owned());
        let parts = symbols.filter_map(|symbol| match symbol.as_str() {
            "\u{2590}" => Some(true),
            "\u{2595}" => Some(false),
            _ => None,
        });
        parts.collect()
    }

    #[test]
    fn a_pane_with_more_than_fits_has_a_scrollbar() {
        const SIZE: (u16, u16) = (120, 30);
        const COLUMNS: [usize; 3] = [29, 80, 119];
        let app = planned_work(&[AssignmentState::Running; 2]);
        for column in COLUMNS {
            assert!(scrollbar(&app, SIZE, column).is_empty(), "everything fits");
        }

        let mut app = planned_work(&[AssignmentState::Running; 30]);
        for id in 1..=60 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        press(&mut app, 'j');
        app.output.show((1..=60).map(|id| format!("Output {id}.")));
        let ends = |app: &App, column| {
            let bar = scrollbar(app, SIZE, column);
            assert!(bar.contains(&true) && bar.contains(&false), "{bar:?}");
            (bar[0], bar[bar.len() - 1])
        };
        // The list starts at its first line, and the texts at their last.
        let all = |app: &App| COLUMNS.map(|column| ends(app, column));
        assert_eq!(all(&app), [(true, false), (false, true), (false, true)]);
        assert!(sized(&app, SIZE.0, SIZE.1).contains(" \u{2191}   \u{2193}  more"));
        (0..15).for_each(|_| drop(press(&mut app, 'j')));
        app.output.show((1..=60).map(|id| format!("Output {id}.")));
        press(&mut app, '2');
        app.update(Message::Key(KeyCode::PageUp.into()));
        press(&mut app, '3');
        app.update(Message::Key(KeyCode::PageUp.into()));
        assert_eq!(all(&app), [(false, false); 3]);
        for key in ['2', '3'] {
            press(&mut app, key);
            for _ in 0..30 {
                app.update(Message::Key(KeyCode::PageUp.into()));
                sized(&app, SIZE.0, SIZE.1);
            }
        }
        press(&mut app, '1');
        (0..30).for_each(|_| drop(press(&mut app, 'j')));
        app.output.show((1..=60).map(|id| format!("Output {id}.")));
        sized(&app, SIZE.0, SIZE.1);
        assert_eq!(ends(&app, COLUMNS[0]), (false, true));
        assert_eq!(ends(&app, COLUMNS[2]), (true, false));

        app.help = Help::Complete;
        assert_eq!(ends(&app, 119), (true, false));
        let mut app = reviewing();
        press(&mut app, '2');
        let size = (90, 18);
        let bar = scrollbar(&app, size, 89);
        assert!(bar[0] && !bar[bar.len() - 1], "{bar:?}");
        (0..30).for_each(|_| drop(press(&mut app, 'j')));
        let bar = scrollbar(&app, size, 89);
        assert!(!bar[0] && bar[bar.len() - 1], "{bar:?}");
    }

    #[test]
    fn a_selected_row_is_colored_and_reacts_up_to_the_edges_of_its_pane() {
        let mut app = planned_work(&[AssignmentState::Running; 3]);
        press(&mut app, 'j');
        let rows = cells(&app, 120, 30);
        let is_selected = |row: &Vec<ratatui::buffer::Cell>| row[0].bg == theme::SELECTED;
        let row = rows.iter().position(is_selected).unwrap();
        assert!(rows[row][..30].iter().all(|c| c.bg == theme::SELECTED));
        assert_ne!(rows[row][30].bg, theme::SELECTED);
        for column in [0, 15, 29] {
            let mut app = planned_work(&[AssignmentState::Running; 3]);
            sized(&app, 120, 30);
            click_at(&mut app, column, row as u16);
            assert_eq!(app.selected_id(), Some(TaskId(1)), "at {column}");
        }

        // Every line of a review.
        let mut app = reviewing();
        press(&mut app, '2');
        let shown = cells(&app, 120, 40);
        let is_added = |row: &Vec<ratatui::buffer::Cell>| row[31].bg == theme::ADDED_LINE;
        let row = shown.iter().position(is_added).unwrap();
        // Words that changed have another shade.
        let shades = [theme::ADDED_LINE, theme::ADDED_WORD];
        assert!(shown[row][31..81].iter().all(|c| shades.contains(&c.bg)));
        assert!([31, 80].map(|column| shown[row][column].bg) == [theme::ADDED_LINE; 2]);
        for column in [31, 80] {
            let mut app = reviewing();
            press(&mut app, '2');
            sized(&app, 120, 40);
            click_at(&mut app, column, row as u16);
            let reviewing = app.reviewing().unwrap();
            assert_eq!(reviewing.rows[reviewing.cursor].text, "-- new comment");
        }
    }

    #[test]
    fn exactly_the_box_of_a_task_reacts() {
        let start = || planned(&[&[], &[1]]);
        let rows = cells(&start(), 160, 30);
        let found = rows.iter().enumerate().find_map(|(row, cells)| {
            let column = cells.iter().position(|cell| cell.bg == theme::CARD)?;
            Some((column as u16, row as u16))
        });
        let (left, top) = found.unwrap();
        let (right, bottom) = (left + 31, top + 2);
        for (column, row, task) in [
            (left, top, Some(TaskId(1))),
            (right, bottom, Some(TaskId(1))),
            (right + 1, top, None),
            (left, bottom + 1, None),
        ] {
            let mut app = start();
            sized(&app, 160, 30);
            click_at(&mut app, column, row);
            assert_eq!(app.selected_id(), task, "at {column}, {row}");
            let is_card = rows[row as usize][column as usize].bg == theme::CARD;
            assert_eq!(is_card, task.is_some());
        }
    }
}
