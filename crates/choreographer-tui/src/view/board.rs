//! The board: all tasks as cards, in columns by stage.

use super::glide::draw_glides;
use super::plan::first_step;
use super::progress;
use super::sentence;
use super::state::{self, Colored, State};
use super::status::latest;
use super::style::{self, CURRENT};
use super::{
    Hint, SELECTED, UNSENT, cut, draw_keys, draw_scrollbar, elapsed, help, hold_hint, is_unsent,
    wrap,
};
use crate::app::dragging::Shown;
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Selection};
use crate::board::{Card, Cards, Column, GAP, Place, Shape};
use crate::mouse::{Area, Target};
use crate::theme::{self, Color};
use choreographer_core::graph::listed;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

/// Longer titles are cut.
const TITLE_LINES: usize = 3;
/// The left edge of a card, in the color of its state.
pub const EDGE: &str = "\u{258e}";

pub fn draw_board(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let cards = Cards::of(app.known());
    app.dragging.start_frame(frame.area().as_size());
    // The last line has the keys of the board.
    let keys = if area.height >= 6 { 1 } else { 0 };
    let [area, keys] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(keys)]).areas(area);
    let area = if cards.is_empty() {
        draw_first_step(frame, app, area)
    } else {
        area
    };
    let places = app.board.places(area.width, &cards, app.selection);
    let area = draw_switches(frame, app, &cards, &places, area);
    let mut x = area.x;
    let mut columns = Vec::new();
    for place in &places {
        let column = Rect::new(x, area.y, place.width, area.height).intersection(area);
        x += place.width + GAP;
        if !column.is_empty() {
            let inner = draw_column(frame, app, &cards, place, column);
            columns.push((*place, inner));
        }
    }
    draw_glides(frame, app, &cards, &columns, area);
    draw_lifted(frame, app, &cards, area);
    app.board.drawn();
    // Some depend on what is visible.
    draw_keys(frame, app, keys, keys.width, &hints(app));
}

/// Says how to start, and returns the area that is left.
fn draw_first_step(frame: &mut Frame<'_>, app: &App, area: Rect) -> Rect {
    let inner = Rect {
        x: area.x + 1.min(area.width),
        width: area.width.saturating_sub(2),
        ..area
    };
    let rest = help::draw_start(frame, app, inner);
    let used = if rest == inner {
        let lines = first_step(app, inner.width.into());
        let height = (lines.len() as u16).min(area.height);
        let place = Rect { height, ..inner };
        sentence::add_buttons(app, &lines, place);
        frame.render_widget(Paragraph::new(lines), place);
        height
    } else {
        rest.y - inner.y
    };
    Rect {
        y: area.y + used,
        height: area.height - used,
        ..area
    }
}

/// Shows buttons for the columns that have no place, and returns the area that is left.
fn draw_switches(
    frame: &mut Frame<'_>,
    app: &App,
    cards: &Cards,
    places: &[Place],
    area: Rect,
) -> Rect {
    if places.len() == Column::ALL.len() || area.height < 4 {
        return area;
    }
    let is_shown = |column| places.iter().any(|place| place.column == column);
    // A single column needs all switches, because one sees nothing of the others.
    let is_single = places.len() == 1;
    let first = places.first().map_or(0, |place| place.column as usize);
    let columns = Column::ALL.into_iter();
    let columns = columns.filter(|column| is_single || !is_shown(*column));
    let buttons = columns.map(|column| {
        let count = cards.column(column).len();
        let name = format!("{} {count}", column.name());
        let is_left = !is_single && (column as usize) < first;
        let name = match (is_single, is_left) {
            (true, _) => name,
            (_, true) => format!("\u{2190} {name}"),
            (_, false) => format!("{name} \u{2192}"),
        };
        let button = if column == Column::NeedsYou && count > 0 && !is_shown(column) {
            vec![style::decision(&name, theme::NEEDS_YOU, false)]
        } else {
            style::switch(None, &name, is_shown(column))
        };
        (column, is_left, button)
    });
    let buttons: Vec<_> = buttons.collect();
    // What is further to the right is at the right edge.
    let right = buttons.iter().filter(|(_, is_left, _)| !is_left);
    let right: u16 = right.map(|(_, _, button)| style::width(button) + 1).sum();
    let right = (area.right() + 1).saturating_sub(right);
    let (mut x, mut y) = (area.x, area.y);
    for (column, is_left, button) in buttons {
        let width = style::width(&button);
        if !is_single && !is_left {
            x = x.max(right);
        }
        if x + width > area.right() && x > area.x {
            (x, y) = (area.x, y + 1);
        }
        let place = Rect::new(x, y, width, 1).intersection(area);
        x += width + 1;
        if !place.is_empty() {
            frame.render_widget(Line::from(button), place);
            app.hits.borrow_mut().add(place, Target::Column(column));
        }
    }
    let used = (y + 1 - area.y).min(area.height);
    Rect {
        y: area.y + used,
        height: area.height - used,
        ..area
    }
}

/// The color of a title, and of the band behind it.
fn colors(column: Column) -> (Color, Color) {
    match column {
        Column::OnHold => (theme::ON_HOLD, theme::ON_HOLD_BAND),
        Column::Next => (theme::NEXT, theme::NEXT_BAND),
        Column::Working => (theme::WORKING, theme::WORKING_BAND),
        Column::NeedsYou => (theme::NEEDS_YOU, theme::NEEDS_YOU_BAND),
        Column::Done => (theme::DONE, theme::DONE_BAND),
    }
}

/// Returns the part for the cards.
fn draw_column(frame: &mut Frame<'_>, app: &App, cards: &Cards, place: &Place, area: Rect) -> Rect {
    let column = place.column;
    let cards = cards.column(column);
    let pane = Style::new().bg(theme::PANE).fg(theme::TEXT);
    frame.buffer_mut().set_style(area, pane);
    let (color, band) = colors(column);
    let [title, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    // The line has the color of the band, so it is only visible in a terminal without shades.
    let line = "\u{2500}".repeat(area.width.into());
    frame.render_widget(Line::styled(line, Style::new().fg(band).bg(band)), title);
    let name = cut(
        &format!(" {} {} ", column.name(), cards.len()),
        area.width.into(),
    );
    frame.render_widget(Line::from(name.fg(color).bold()), title);
    app.hits.borrow_mut().add_area(area, Area::Column(column));

    // One line below the title and the first and last column stay free.
    let inner = Rect::new(
        body.x + 1.min(body.width),
        body.y + 1.min(body.height),
        body.width.saturating_sub(2),
        body.height.saturating_sub(1),
    );
    let quiet = |frame: &mut Frame<'_>, text: &str| {
        let lines = wrap(text, inner.width.into()).into_iter();
        let lines = lines.map(|line| Line::from(line.fg(theme::QUIET)));
        frame.render_widget(Paragraph::new(lines.collect::<Vec<_>>()), inner);
    };
    match place.shape {
        Shape::Cards => draw_cards(frame, app, column, cards, [area, inner]),
        Shape::Empty => quiet(frame, column.nothing()),
        Shape::Closed => {
            app.hits.borrow_mut().add(area, Target::Column(column));
            quiet(frame, texts::board::CLOSED_COLUMN);
        }
    }
    inner
}

fn draw_cards(
    frame: &mut Frame<'_>,
    app: &App,
    column: Column,
    cards: &[Card],
    [outer, area]: [Rect; 2],
) {
    let mut rows: Vec<(Line<'static>, Option<Selection>)> = Vec::new();
    let mut places = Vec::new();
    for card in cards {
        let lines = lines(app, column, card, area.width.into());
        if column != Column::Done && !rows.is_empty() {
            rows.push((Line::default(), None));
        }
        places.push((card.subject, rows.len()..rows.len() + lines.len()));
        rows.extend(lines.into_iter().map(|line| (line, Some(card.subject))));
    }

    let (count, visible) = (rows.len(), usize::from(area.height));
    let top = app.board.top(column);
    let mut first = top.get().min(count.saturating_sub(visible));
    let is_selected = |row: &(Line<'_>, Option<Selection>)| row.1.is_some_and(is(app));
    if app.board.reveals()
        && let Some(start) = rows.iter().position(is_selected)
    {
        let end = rows.iter().rposition(is_selected).unwrap_or(start) + 1;
        first = first.max(end.saturating_sub(visible)).min(start);
    }
    top.set(first);
    let lines_of = places.clone();
    let landing = app.show_column(Shown {
        column,
        outer,
        inner: area,
        cards: places,
        first,
    });
    for ((line, selection), row) in rows.into_iter().skip(first).zip(area.rows()) {
        let Some(selection) = selection else {
            continue;
        };
        let is_lifted = app.moves_together(selection);
        let background = if is_lifted {
            theme::PANE
        } else if is(app)(selection) {
            theme::SELECTED
        } else {
            theme::RAISED
        };
        frame
            .buffer_mut()
            .set_style(row, Style::new().bg(background));
        frame.render_widget(line, row);
        if is_lifted {
            // The card itself is at the pointer.
            let quiet = Style::new().fg(theme::LINE).not_bold();
            frame.buffer_mut().set_style(row, quiet);
        }
        app.hits.borrow_mut().add(row, Target::Select(selection));
    }
    // How many other cards are above the one that is held, or above its group.
    let here = lines_of
        .iter()
        .position(|(one, _)| app.moves_together(*one));
    if let (Some(landing), Some(here)) = (landing, here)
        && (landing.index != here || landing.reason.is_some())
    {
        // The line is in the free line above a card, or below the last one.
        let mut others = lines_of.iter().filter(|(one, _)| !app.moves_together(*one));
        let below = match landing.index == here {
            true => lines_of.get(here),
            false => others.nth(landing.index),
        };
        let line = match below {
            Some((_, lines)) => lines.start as isize - 1,
            None => count as isize,
        };
        let line = (line - first as isize).clamp(-1, area.height as isize - 1);
        let y = area.y.saturating_add_signed(line as i16);
        let row = Rect::new(area.x, y, area.width, 1).intersection(outer);
        let line = "\u{2501}".repeat(area.width.into());
        let style = Style::new().fg(theme::ACCENT).bg(theme::PANE).bold();
        frame.render_widget(Line::styled(line, style), row);
    }
    let lines = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Column(column), area, lines);
}

/// Draws the card that the mouse holds, above everything else. It is a little to the right, so that
/// the line at its new place stays visible beside it.
fn draw_lifted(frame: &mut Frame<'_>, app: &App, cards: &Cards, board: Rect) {
    const INDENT: i32 = 3;
    let Some(held) = app.dragging.held() else {
        return;
    };
    let card = cards.column(held.column).iter();
    let card = card
        .clone()
        .find(|card| card.subject == Selection::Task(held.task));
    let (Some(card), Some(inner)) = (card, app.dragging.inner(held.column)) else {
        return;
    };
    let moved = i32::from(held.pointer.x) - i32::from(held.from.x);
    let x = (i32::from(inner.x) + INDENT + moved).clamp(board.x.into(), board.right().into());
    let top = i32::from(held.pointer.y) - held.line as i32;
    for (index, line) in card_lines(app, card, inner.width.into())
        .into_iter()
        .enumerate()
    {
        let Ok(y) = u16::try_from(top + index as i32) else {
            continue;
        };
        let row = Rect::new(x as u16, y, inner.width, 1).intersection(board);
        if row.is_empty() {
            continue;
        }
        frame.render_widget(Clear, row);
        frame.render_widget(line, row);
        let buffer = frame.buffer_mut();
        // The label of the milestone keeps its band and its text.
        let labels: Vec<_> = row
            .positions()
            .filter_map(|position| {
                let cell = &buffer[position];
                (cell.bg == theme::MILESTONE_BAND).then(|| (position, cell.clone()))
            })
            .collect();
        let style = Style::new().bg(theme::LIFTED).fg(theme::TEXT);
        buffer.set_style(row, style);
        for (position, cell) in labels {
            buffer[position] = cell;
        }
    }
}

/// A card as its column shows it.
pub fn lines(app: &App, column: Column, card: &Card, width: usize) -> Vec<Line<'static>> {
    match column {
        Column::Done => small_card(app, card, width),
        _ => card_lines(app, card, width),
    }
}

fn is(app: &App) -> impl Fn(Selection) -> bool {
    let selected = app.selection;
    move |selection| selected == Some(selection)
}

/// The title of a card. Only tasks have numbers.
fn title(app: &App, selection: Selection) -> String {
    match selection {
        Selection::Task(id) => {
            let title = app.plan.graph.task(id).map_or("", |task| &task.title);
            format!("{} {title}", id.0)
        }
        Selection::Work(id) => {
            let mut work = app.assignments.iter();
            let work = work.find(|work| work.id == id);
            work.map_or_else(String::new, |work| work.title.clone())
        }
    }
}

/// What is left of a card when its work is over.
fn small_card(app: &App, card: &Card, width: usize) -> Vec<Line<'static>> {
    let is_selected = is(app)(card.subject);
    let (edge, mark) = edge(card, is_selected);
    let title = cut(&title(app, card.subject), width.saturating_sub(5));
    let style = if is_selected {
        Style::new().bold()
    } else {
        Style::new().fg(theme::SECONDARY)
    };
    let mut spans = vec![
        edge,
        mark,
        card.state.symbol().fg(card.state.color()),
        " ".into(),
    ];
    spans.extend(style::numbered(&title, card.subject, style));
    let mut line = Line::from(spans);
    // The last column stays free.
    let time = elapsed::of(app, card.subject);
    elapsed::add_right(app, &mut line, time, width.saturating_sub(1));
    vec![line]
}

/// The first two columns of a card. The selected one can be recognized without color, too.
fn edge(card: &Card, is_selected: bool) -> (Span<'static>, Span<'static>) {
    if is_selected {
        (SELECTED.fg(theme::ACCENT), CURRENT.fg(theme::ACCENT))
    } else {
        (EDGE.fg(card.state.color()), " ".into())
    }
}

fn card_lines(app: &App, card: &Card, width: usize) -> Vec<Line<'static>> {
    let is_selected = is(app)(card.subject);
    let (edge, mark) = edge(card, is_selected);
    // The edge, the mark and a free column on the right.
    let width = width.saturating_sub(3);
    let mut texts: Vec<Line<'static>> = Vec::new();
    // The badge is in front of the title and takes its space from it.
    let badge = card.place.map(style::place);
    let badge = badge.filter(|badge| badge.width() + 1 < width / 2);
    let filler = badge.as_ref().map_or(0, |badge| badge.width() + 1);
    let title = format!("{}{}", "x".repeat(filler), title(app, card.subject));
    for (index, line) in wrap_at_most(&title, width, TITLE_LINES)
        .into_iter()
        .enumerate()
    {
        let style = if is_selected {
            Style::new().bold()
        } else {
            Style::new()
        };
        if index > 0 {
            texts.push(Span::styled(line, style).into());
            continue;
        }
        let mut spans = Vec::new();
        if let Some(badge) = &badge {
            spans.extend([badge.clone(), " ".into()]);
        }
        spans.extend(style::numbered(&line[filler..], card.subject, style));
        texts.push(spans.into());
    }
    if let Some(about) = about(app, card.subject, width) {
        texts.push(about);
    }
    let symbol = card.state.symbol();
    let state = format!("{symbol} {}", says(app, card));
    // What an agent does changes all the time, and must not move the cards below.
    let most = if Column::of(&card.state) == Some(Column::Working) {
        1
    } else {
        2
    };
    let color = card.state.color();
    for (index, line) in wrap_at_most(&state, width, most).into_iter().enumerate() {
        texts.push(match line.strip_prefix(symbol) {
            Some(rest) if index == 0 => {
                let sign = state::sign(app, card.subject, &card.state);
                vec![sign, rest.to_owned().fg(color)].into()
            }
            _ => line.fg(color).into(),
        });
    }
    if let Some(line) = texts.last_mut() {
        elapsed::add(app, line, elapsed::of(app, card.subject), width);
    }
    if is_unsent(app, card.subject) {
        let text = cut(&format!("{UNSENT} {}", texts::windows::UNSENT_TEXT), width);
        texts.push(text.fg(theme::NEEDS_YOU).into());
    }
    let lines = texts.into_iter().enumerate().map(|(index, text)| {
        let mark = if index == 0 { mark.clone() } else { " ".into() };
        let start = [edge.clone(), mark].into_iter();
        Line::from_iter(start.chain(text.spans))
    });
    lines.collect()
}

/// The group of a task in plain text, and its milestone in a label of its own. The label is left out
/// when less than five columns would be left for its title.
fn about(app: &App, selection: Selection, width: usize) -> Option<Line<'static>> {
    let Selection::Task(id) = selection else {
        return Some(
            cut(texts::board::NOT_IN_PLAN, width)
                .fg(theme::SECONDARY)
                .into(),
        );
    };
    let others = app.fellows(id);
    let group = (!others.is_empty()).then(|| format!("with {}", listed(&others)));
    let milestone = app.plan.graph.task(id)?.milestone;
    let mut milestones = app.plan.graph.milestones.iter();
    let milestone = milestones.find(|one| Some(one.id) == milestone);
    let Some(milestone) = milestone.map(|milestone| milestone.title.clone()) else {
        return group.map(|group| cut(&group, width).fg(theme::SECONDARY).into());
    };
    let group = group.unwrap_or_default();
    // The group, one space, and the label with its two free columns.
    let used = match group.is_empty() {
        true => 0,
        false => Span::raw(&group).width() + 1,
    };
    let room = width.saturating_sub(used + 2);
    if room < 5 {
        return (!group.is_empty()).then(|| cut(&group, width).fg(theme::SECONDARY).into());
    }
    let mut spans = Vec::new();
    if !group.is_empty() {
        spans.extend([group.fg(theme::SECONDARY), " ".into()]);
    }
    spans.push(style::milestone(&cut(&milestone, room)));
    Some(spans.into())
}

/// What a card waits for, what its agent does, or what the user has to do.
fn says(app: &App, card: &Card) -> String {
    let work = app.work_of(card.subject);
    let latest = work.and_then(|work| progress::short(app, work).or_else(|| latest(app, work)));
    match (&card.state, latest) {
        (State::Working, Some(latest)) => latest,
        // The state comes first, because the end is cut.
        (state, Some(latest)) if state.is_adapting() => format!("{}: {latest}", state.words()),
        (State::PreparesApproach, Some(latest)) => format!("approach: {latest}"),
        (State::AgentReviews, Some(latest)) => format!("reviewer: {latest}"),
        (state, _) => state.words(),
    }
}

/// Breaks a text into lines, and cuts the last one if there are too many.
fn wrap_at_most(text: &str, width: usize, most: usize) -> Vec<String> {
    let mut lines = wrap(text, width);
    if lines.len() > most {
        let rest = lines.split_off(most - 1).concat();
        lines.push(cut(&rest, width));
    }
    lines
}

/// The keys that only the board has.
pub fn hints(app: &App) -> Vec<Hint> {
    // All of them go to the text box or to the question.
    if app.form.is_some() || app.confirming.is_some() {
        return Vec::new();
    }
    let cards = Cards::of(app.known());
    let mut hints = Vec::new();
    if cards.find(app.selection).is_some() {
        hints.push(("enter", texts::windows::OPEN_HINT));
        hints.extend(hold_hint(app));
    }
    hints.push(("b", texts::board::CLOSE_HINT));
    if !cards.is_empty() {
        hints.push((
            "\u{2190}\u{2191}\u{2193}\u{2192}",
            texts::windows::MOVE_HINT,
        ));
    }
    if app.can_move_card(&cards) {
        hints.push(("shift+\u{2191}\u{2193}", texts::board::CHANGE_ORDER_HINT));
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Animations;
    use crate::app::help::Help;
    use crate::app::tests::{
        activity, assignment, event, opened, planned_work, press, propose, proposing, reviewed,
    };
    use crate::app::{Action, Message, View};
    use crate::board::tests::{group, hold, planned, work};
    use crate::panes::Pane;
    use crate::view::tests::{answers, at, button, cells, click, click_at, sized};
    use choreographer_core::assignment::{AssignmentId, AssignmentState, Fit, Misfit};
    use choreographer_core::graph::{Milestone, MilestoneId, TaskId};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Command;
    use ratatui::crossterm::event::{
        KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    use ratatui::style::Modifier;

    const SIZES: [(u16, u16); 6] = [
        (200, 60),
        (160, 50),
        (120, 40),
        (80, 24),
        (60, 24),
        (50, 24),
    ];

    /// Many tasks in all columns. The board is open.
    fn many() -> App {
        use AssignmentState::{Done, Failed, InReview, NeedsInput, Running};
        let needs: Vec<&[i64]> = (0..60)
            .map(|index| if index < 41 { &[][..] } else { &[41][..] })
            .collect();
        let mut app = planned(&needs);
        hold(&mut app, 41, "");
        for (first, state) in [
            (1, Running),
            (9, NeedsInput),
            (13, InReview),
            (17, Failed),
            (21, Done),
        ] {
            (first..first + 4).for_each(|task| work(&mut app, task, state));
        }
        let id = MilestoneId(1);
        app.plan.graph.milestones.push(Milestone {
            id,
            title: "Checkout".into(),
            goal: String::new(),
        });
        for task in &mut app.plan.graph.tasks {
            task.milestone = Some(id);
            task.title = format!("{} of the shop, with a title that is long", task.title);
        }
        press(&mut app, 'b');
        app
    }

    /// Where a text starts.
    fn find(app: &App, size: (u16, u16), text: &str) -> (u16, u16) {
        let count = text.chars().count();
        for (row, cells) in cells(app, size.0, size.1).iter().enumerate() {
            let is_text = |cells: &[ratatui::buffer::Cell]| {
                let symbols = cells.iter().map(ratatui::buffer::Cell::symbol);
                symbols.collect::<String>() == text
            };
            if let Some(column) = cells.windows(count).position(is_text) {
                return (column as u16, row as u16);
            }
        }
        panic!("{text} is missing in\n{}", sized(app, size.0, size.1));
    }

    fn wheel(app: &mut App, column: u16, row: u16, kind: MouseEventKind) {
        let modifiers = KeyModifiers::NONE;
        app.update(Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers,
        }));
    }

    #[test]
    fn a_card_says_what_matters_in_its_column() {
        let mut app = planned(&[&[], &[1], &[], &[], &[], &[], &[6]]);
        hold(&mut app, 6, "until Monday");
        work(&mut app, 1, AssignmentState::Running);
        event(&mut app, activity(11, "> Bash: cargo test"));
        work(&mut app, 3, AssignmentState::InReview);
        work(&mut app, 4, AssignmentState::Done);
        let other = assignment(40, AssignmentState::Failed);
        app.assignments.push(other);
        app.assignments.last_mut().unwrap().title = "Bring in commits".into();
        press(&mut app, 'b');
        let shown = sized(&app, 200, 60);
        for text in [
            "On hold 2 ",
            "Next 2 ",
            "Working 1 ",
            "Needs you 2 ",
            "Done 1 ",
            "\u{25cb} after 1",
            "\u{258e}  1st  5 Task 5",
            "\u{258e}  2nd  2 Task 2",
            "\u{25a0} on hold: until Monday",
            "\u{25cb} waits for 6, which is on hold",
            "\u{25cf} runs cargo test",
            "\u{25c6} needs your review",
            "\u{258e} Bring in commits",
            "Not in the plan",
            "\u{2713} 4 Task 4",
            "\u{25cb} waits for a free worker",
            "m Write to the planner",
            "b close board",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    /// Three ready tasks in one column. Task 3 has the milestone, and tasks 1 and 3 are a group if
    /// asked. The board is open.
    fn with_milestone(title: &str, grouped: bool) -> App {
        let mut app = planned(&[&[], &[], &[]]);
        let id = MilestoneId(1);
        app.plan.graph.milestones.push(Milestone {
            id,
            title: title.into(),
            goal: String::new(),
        });
        app.plan.graph.tasks[2].milestone = Some(id);
        if grouped {
            group(&mut app, &[1, 3]);
        }
        press(&mut app, 'b');
        app
    }

    /// The cells of a text on the screen.
    fn cells_of(app: &App, size: (u16, u16), text: &str) -> Vec<ratatui::buffer::Cell> {
        let (column, row) = find(app, size, text);
        let row = &cells(app, size.0, size.1)[usize::from(row)];
        row[usize::from(column)..][..text.chars().count()].to_vec()
    }

    #[test]
    fn the_milestone_of_a_card_has_a_band_of_its_own() {
        const SIZE: (u16, u16) = (200, 60);
        let is_label = |cells: &[ratatui::buffer::Cell]| {
            cells
                .iter()
                .all(|cell| cell.bg == theme::MILESTONE_BAND && cell.fg == theme::TEXT)
        };
        let mut app = with_milestone("Web UI", false);
        assert!(is_label(&cells_of(&app, SIZE, " Web UI ")), "normal card");
        app.selection = Some(Selection::Task(TaskId(3)));
        assert!(is_label(&cells_of(&app, SIZE, " Web UI ")), "selected card");

        // The card that the mouse holds is drawn above the others, with its label. Without
        // animations, no card glides on its way, and its highlight covers nothing.
        app.animations = Animations::new(false);
        app.selection = None;
        let (from, to) = (find(&app, SIZE, "Task 3"), find(&app, SIZE, "Task 1"));
        let down = at((from.0, from.1), MouseEventKind::Down(MouseButton::Left));
        app.update(down);
        app.update(at((to.0, to.1), MouseEventKind::Drag(MouseButton::Left)));
        assert!(app.dragging.held().is_some());
        // Every label on the screen, by the column of its first cell.
        let screen = cells(&app, SIZE.0, SIZE.1);
        let mut labels = Vec::new();
        for (row, line) in screen.iter().enumerate() {
            let symbols: Vec<&str> = line.iter().map(ratatui::buffer::Cell::symbol).collect();
            for (column, window) in symbols.windows(8).enumerate() {
                if window.concat() == " Web UI " {
                    labels.push((row, column));
                }
            }
        }
        assert!(!labels.is_empty(), "the held card has no label");
        // The card at its old place is faded: its text is dimmer, but its band stays.
        let is_band = |cells: &[ratatui::buffer::Cell]| {
            cells.iter().all(|cell| cell.bg == theme::MILESTONE_BAND)
        };
        let mut is_text = false;
        for (row, column) in labels {
            let label = &screen[row][column..column + 8];
            assert!(is_band(label), "label at {column},{row}");
            is_text |= is_label(label);
        }
        assert!(is_text, "the held card has no label in its text color");
    }

    #[test]
    fn the_group_of_a_card_is_plain_text_before_its_label() {
        const SIZE: (u16, u16) = (200, 60);
        let app = with_milestone("Web UI", true);
        let (column, row) = find(&app, SIZE, " Web UI ");
        let screen = cells(&app, SIZE.0, SIZE.1);
        let before = &screen[usize::from(row)][..usize::from(column)];
        // The group is plain text, and one space comes before the label.
        assert!(before.iter().all(|cell| cell.bg != theme::MILESTONE_BAND));
        let text: String = before.iter().map(ratatui::buffer::Cell::symbol).collect();
        assert!(text.ends_with("with 1 "), "{text:?}");
    }

    #[test]
    fn a_long_milestone_stays_in_its_card_also_behind_a_group() {
        let title = "设计检查点 wide 设计检查点 wide 设计检查点 wide";
        let app = with_milestone(title, true);
        let cards = Cards::of(app.known());
        let card = cards
            .column(Column::Next)
            .iter()
            .find(|card| card.subject == Selection::Task(TaskId(3)));
        let card = card.expect("task 3 is in the next column");
        for width in 6..=48 {
            let lines = card_lines(&app, card, width);
            for line in &lines {
                assert!(line.width() <= width, "{width}: {line:?}");
            }
            let labelled = lines.iter().any(|line| {
                line.spans
                    .iter()
                    .any(|span| span.style.bg == Some(theme::MILESTONE_BAND))
            });
            // Behind "with 1" five columns are left for the title, which needs the two free columns.
            assert_eq!(labelled, width >= 17, "{width}");
        }
    }

    #[test]
    fn the_number_of_a_task_differs_from_its_title() {
        let mut app = planned(&[&[], &[], &[]]);
        for (task, title) in app.plan.graph.tasks.iter_mut().zip([
            "Show the changes of a worker in the middle of the screen",
            "Allow 20 lines",
            "Cut",
        ]) {
            task.title = title.into();
        }
        work(&mut app, 3, AssignmentState::Done);
        app.assignments
            .push(assignment(40, AssignmentState::Queued));
        app.assignments.last_mut().unwrap().title = "7 commits".into();
        let check = |app: &App, text: &str, digits: usize, is_selected: bool| {
            // The list is on the left, and the details beside it repeat the title.
            let (width, shown) = if app.board.is_open() {
                (200, 200)
            } else {
                (60, 25)
            };
            // The rows at the top name tasks, too, in their own style.
            let rows = cells(app, width, 60).split_off(4);
            let rows: Vec<_> = rows.iter().map(|row| &row[..shown]).collect();
            let mut places = rows.iter().flat_map(|row| row.windows(text.len()));
            let place = places.find(|cells| {
                let symbols = cells.iter().map(ratatui::buffer::Cell::symbol);
                symbols.collect::<String>() == text
            });
            let place = place.unwrap_or_else(|| panic!("{text} is missing"));
            for (index, cell) in place.iter().enumerate() {
                let is_number = index < digits;
                assert_eq!(cell.fg == theme::NUMBER, is_number, "{index} in {text}");
                let is_bold = cell.modifier.contains(Modifier::BOLD);
                assert_eq!(is_bold, is_number || is_selected, "{index} in {text}");
            }
        };
        // The list of tasks, and then the board.
        click(&mut app, " 1 finished");
        press(&mut app, 'k');
        press(&mut app, '1');
        for is_board in [false, true] {
            if is_board {
                press(&mut app, 'b');
            }
            for selected in [1, 2, 3] {
                app.selection = Some(Selection::Task(TaskId(selected)));
                check(&app, "1 Show the", 1, selected == 1);
                check(&app, "2 Allow 20 lines", 1, selected == 2);
                check(&app, "3 Cut", 1, selected == 3);
                check(&app, "7 commits", 0, false);
                if is_board {
                    check(&app, "of the screen", 0, selected == 1);
                }
            }
        }
    }

    #[test]
    fn every_size_shows_the_board_with_many_tasks_and_with_none() {
        let mut proposed = proposing();
        proposed.plan.graph.tasks.clear();
        proposed.plan.states.clear();
        press(&mut proposed, 'b');
        let mut empty = opened(ProjectState::Active, &[]);
        press(&mut empty, 'b');
        for (width, height) in SIZES {
            let app = many();
            let shown = sized(&app, width, height);
            for column in Column::ALL {
                assert!(shown.contains(column.name()), "{column:?} in\n{shown}");
            }
            assert!(shown.contains("? needs your"), "{shown}");
            let shown = sized(&empty, width, height);
            assert!(shown.contains("Press m and tell the"), "{shown}");
            assert!(shown.contains("Next 0"), "{shown}");
            let shown = sized(&proposed, width, height);
            assert!(shown.contains("Press o to read"), "{shown}");
        }
        let small = [1, 2, 3, 5, 8, 11];
        let small = small.iter().flat_map(|w| small.map(|h| (*w, h)));
        for (width, height) in small.chain([(59, 3), (60, 4), (110, 5), (200, 4), (200, 2)]) {
            for app in [&mut many(), &mut empty, &mut proposed] {
                sized(app, width, height);
                press(app, 'm');
                sized(app, width, height);
                app.form = None;
                press(app, 'j');
                sized(app, width, height);
            }
        }
    }

    #[test]
    fn the_button_and_the_key_open_and_close_it() {
        for size in SIZES {
            for hidden in [false, true] {
                let mut app = planned(&[&[]]);
                if hidden {
                    sized(&app, size.0, size.1);
                    press(&mut app, '<');
                }
                let (first, last, row) = button(&app, size, " b Board ");
                for column in [first, last] {
                    let before = app.panes.focused();
                    click_at(&mut app, column, row);
                    assert!(app.board.is_open(), "{size:?}");
                    // Closing it does not change the panes.
                    let (column, _, row) = button(&app, size, " b close board ");
                    click_at(&mut app, column, row);
                    assert!(!app.board.is_open());
                    assert_eq!(app.panes.focused(), before);
                    sized(&app, size.0, size.1);
                }
            }
        }
        let mut app = planned(&[&[]]);
        app.help = Help::Complete;
        press(&mut app, 'b');
        assert!(app.board.is_open() && !app.help.is_open());
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(!app.board.is_open());
        press(&mut app, 'm');
        press(&mut app, 'b');
        assert_eq!(app.form.as_ref().unwrap().text(), "b");
        assert!(!app.board.is_open());
    }

    #[test]
    fn a_message_or_a_task_can_be_written_on_the_board() {
        for size in SIZES {
            let mut app = many();
            let focused = app.panes.focused();
            press(&mut app, 'm');
            app.update(Message::Paste("Hello".into()));
            let shown = sized(&app, size.0, size.1);
            assert!(
                shown.contains("Hello") && shown.contains("Working"),
                "{shown}"
            );
            let sent = app.update(Message::Key(KeyCode::Enter.into()));
            assert!(matches!(&sent[..], [Action::Send(Command::Tell { .. })]));
            assert!(app.board.is_open());
            assert_eq!(app.panes.focused(), focused);
            press(&mut app, 'n');
            assert!(sized(&app, size.0, size.1).contains("New task: title"));
            app.update(Message::Paste("Later".into()));
            app.update(Message::Key(KeyCode::Esc.into()));
            assert!(app.board.is_open(), "only the box was left");
            let shown = sized(&app, size.0, size.1);
            assert!(shown.contains("Unsent new task: Later"), "{shown}");
        }
    }

    #[test]
    fn new_activity_does_not_move_other_cards() {
        let mut app = planned(&[&[], &[]]);
        work(&mut app, 1, AssignmentState::Running);
        work(&mut app, 2, AssignmentState::Running);
        press(&mut app, 'b');
        let before = find(&app, (80, 24), "2 Task 2");
        event(
            &mut app,
            activity(11, &format!("> Bash: {}", "word ".repeat(30))),
        );
        assert_eq!(find(&app, (80, 24), "2 Task 2"), before);
    }

    #[test]
    fn a_card_says_that_its_worker_resolves_conflicts_whatever_it_did_last() {
        let mut app = planned(&[&[], &[]]);
        work(&mut app, 1, AssignmentState::Running);
        work(&mut app, 2, AssignmentState::Running);
        let conflicts = Misfit::Conflicts(vec!["src/a.rs".into()]);
        *app.assignments[0].fit = Fit::Misfit(conflicts);
        event(&mut app, activity(11, "> Bash: ls"));
        press(&mut app, 'b');
        assert_eq!(Cards::of(app.known()).column(Column::Working).len(), 2);
        let shown = sized(&app, 200, 60);
        assert!(shown.contains("resolving conflicts: "), "{shown}");
        // The narrowest cards have no room for both.
        for (width, height) in SIZES {
            let shown = sized(&app, width, height);
            assert!(shown.contains("\u{25cf} resolving conf"), "{shown}");
        }
        // NOW says it, too.
        press(&mut app, 'b');
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("Task 1 resolving conflicts: "), "{shown}");
    }

    #[test]
    fn keys_do_not_decide_on_the_board() {
        use AssignmentState::{Failed, InReview, NeedsInput, Running};
        for state in [Failed, InReview, NeedsInput, Running] {
            for key in ['a', 'x', 'r', 'c', 't', 'v', '[', ']', '<', '>'] {
                let mut app = reviewed(planned_work(&[state]), 11);
                propose(&mut app, 7);
                press(&mut app, 'b');
                assert_eq!(press(&mut app, key), [], "{key} with {state:?}");
                assert_eq!((&app.form, &app.confirming), (&None, &None));
                assert!(app.board.is_open());
            }
            // Enter shows it, but does not ask for a decision yet.
            let mut app = reviewed(planned_work(&[state]), 11);
            press(&mut app, 'b');
            app.update(Message::Key(KeyCode::Enter.into()));
            assert!(!app.board.is_open() && app.form.is_none());
        }
        let mut app = proposing();
        press(&mut app, 'o');
        press(&mut app, 'b');
        for key in ['a', 'x'] {
            press(&mut app, key);
            assert_eq!((&app.form, &app.confirming), (&None, &None));
        }
        // The first key only brings back the panes.
        let mut app = opened(ProjectState::Active, &["check: a"]);
        press(&mut app, 'b');
        sized(&app, 120, 40);
        assert_eq!(press(&mut app, 't'), []);
        assert!(!app.board.is_open());
        assert_eq!(press(&mut app, 't').len(), 1);
    }

    #[test]
    fn comments_of_a_review_survive_the_board() {
        let mut app = reviewed(planned_work(&[AssignmentState::InReview; 2]), 11);
        press(&mut app, ']');
        press(&mut app, 'c');
        app.update(Message::Paste("Split this".into()));
        app.update(Message::Key(KeyCode::Enter.into()));
        assert!(app.has_comments());
        press(&mut app, 'b');
        press(&mut app, 'j');
        press(&mut app, 'k');
        app.update(Message::Key(KeyCode::Enter.into()));
        assert_eq!(app.view(), View::Review);
        assert!(app.has_comments() && app.reviewing().is_some());
    }

    #[test]
    fn o_and_the_items_at_the_top_open_the_decision() {
        for size in SIZES {
            let mut app = planned_work(&[AssignmentState::NeedsInput]);
            press(&mut app, 'b');
            press(&mut app, 'o');
            let answer = AssignmentId(11);
            let is_open = |app: &App| {
                let form = app.form.as_ref().map(|form| &form.purpose);
                !app.board.is_open() && form == Some(&answers(answer))
            };
            assert!(is_open(&app));
            let mut app = planned_work(&[AssignmentState::NeedsInput]);
            press(&mut app, 'b');
            let (column, row) = find(&app, size, "? Answer");
            click_at(&mut app, column, row);
            assert!(is_open(&app), "{size:?}");
        }
        // What the hidden panes show already counts as open only when they are visible.
        let mut app = reviewed(planned_work(&[AssignmentState::InReview]), 11);
        press(&mut app, 'b');
        assert!(!app.decisions()[0].is_open);
        press(&mut app, 'o');
        assert!(!app.board.is_open() && app.view() == View::Review);
    }

    #[test]
    fn a_click_hits_the_card_that_is_visible_also_after_scrolling() {
        for size in SIZES {
            let mut app = many();
            for steps in [0, 1, 4] {
                app.board.close();
                app.selection = None;
                press(&mut app, 'b');
                sized(&app, size.0, size.1);
                let (column, row) = find(&app, size, "needs your");
                (0..steps).for_each(|_| wheel(&mut app, column, row, MouseEventKind::ScrollDown));
                // The first title that is visible now.
                let cells = cells(&app, size.0, size.1);
                let left = (0..column).rev().find(|x| {
                    let symbol = cells[usize::from(row)][usize::from(*x)].symbol();
                    symbol == EDGE
                });
                let left = usize::from(left.unwrap());
                let text = |row: usize| -> String {
                    let cells = &cells[row][left + 2..];
                    cells.iter().map(ratatui::buffer::Cell::symbol).collect()
                };
                let is_title = |row: &usize| {
                    cells[*row][left].symbol() == EDGE
                        && text(*row).split(' ').nth(1) == Some("Task")
                };
                let title = (3..usize::from(size.1) - 2).find(is_title).unwrap();
                let number: i64 = text(title).split(' ').next().unwrap().parse().unwrap();
                click_at(&mut app, left as u16 + 4, title as u16);
                assert_eq!(app.selected_id(), Some(TaskId(number)), "{size:?}, {steps}");
                assert!(app.board.is_open());
                sized(&app, size.0, size.1);
                click_at(&mut app, left as u16 + 4, title as u16);
                assert_eq!(app.selected_id(), Some(TaskId(number)));
                assert!(!app.board.is_open());
                assert_eq!(app.panes.focused(), Pane::Details);
            }
        }
    }

    #[test]
    fn columns_scroll_on_their_own() {
        let mut app = many();
        let rows = |app: &App| cells(app, 200, 40);
        let before = rows(&app);
        let (column, row) = find(&app, (200, 40), "needs your answer");
        wheel(&mut app, column, row, MouseEventKind::ScrollDown);
        let after = rows(&app);
        let place = usize::from(column);
        let part = |rows: &[Vec<ratatui::buffer::Cell>], from: usize, to: usize| {
            let rows = rows[3..38].iter().map(|row| row[from..to].to_vec());
            rows.collect::<Vec<_>>()
        };
        assert_ne!(
            part(&before, place, place + 9),
            part(&after, place, place + 9)
        );
        assert_eq!(part(&before, 0, 60), part(&after, 0, 60));
        // The arrows bring the selection into view.
        for _ in 0..12 {
            press(&mut app, 'j');
        }
        assert!(sized(&app, 200, 40).contains("\u{25b8}20 Task 20"));
        assert!(app.board.top(Column::NeedsYou).get() > 0);
        assert_eq!(app.board.top(Column::OnHold).get(), 0);
    }

    #[test]
    fn hidden_columns_can_be_opened() {
        for (size, text) in [
            ((120, 40), "On hold 20"),
            ((120, 40), "Done 4"),
            ((80, 24), " \u{2190} On hold 20 "),
            ((80, 24), " Done 4 \u{2192} "),
            ((50, 24), " On hold 20 "),
            ((50, 24), " Done 4 "),
        ] {
            let mut app = many();
            let (column, row) = find(&app, size, text);
            click_at(&mut app, column, row);
            let shown = sized(&app, size.0, size.1);
            let card = if text.contains("Done") {
                "\u{2713} 24 Task"
            } else {
                "41 Task"
            };
            assert!(shown.contains(card), "{text} in\n{shown}");
            press(&mut app, 'j');
            let task = app.selected_id().unwrap().0;
            assert_eq!(task, if text.contains("Done") { 24 } else { 41 });
        }
    }

    #[test]
    fn a_selection_stays_selected_in_the_panes() {
        let mut app = many();
        press(&mut app, 'j');
        let selection = app.selection;
        press(&mut app, 'b');
        assert_eq!((app.selection, app.board.is_open()), (selection, false));
        press(&mut app, 'j');
        press(&mut app, 'b');
        assert!(sized(&app, 200, 60).contains(CURRENT));
    }
}
