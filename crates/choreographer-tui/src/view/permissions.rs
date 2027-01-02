//! What connected agents may do: the line at the top that says that they ask for something, and the
//! window where the user decides about it.

use super::style::{self, CURRENT, Look};
use super::{cut, draw_keys, find, settled, wrap};
use crate::app::App;
use crate::app::permissions::{OPEN, PermissionList};
use crate::app::settled::Tab;
use crate::mouse::{Area, Target};
use crate::theme::{self, Color};
use choreographer_core::permission::{Permission, PermissionState};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// Below this height, everything else needs the line more.
const ROOMY: u16 = 24;
const WIDTH: u16 = 76;
/// The column for the longest state.
const STATE: usize = 19;
/// The lines below the list, so that the window keeps its size while the user moves.
const BELOW: usize = 5;

const ABOUT: &str = texts::permissions::ABOUT;
const MISTAKE: &str = texts::permissions::MISTAKE;

fn button() -> Vec<Span<'static>> {
    style::action("E", texts::permissions::LOOK_BUTTON)
}

/// The longest text that fits next to the button, if the hint has a place on this screen.
fn hint(app: &App, screen: Rect) -> Option<String> {
    let count = app.new_permissions();
    if count == 0 || screen.height < ROOMY || !app.notice_text().is_empty() {
        return None;
    }
    let long = match count {
        1 => " Connected agents ask for a permission. ".into(),
        count => format!(" Connected agents ask for {count} permissions. "),
    };
    let room = usize::from(screen.width.saturating_sub(style::width(&button())));
    let mut texts = [long, format!(" {} ", texts::permissions::ASKED_SHORT)].into_iter();
    texts.find(|text| text.len() <= room)
}

/// Whether the line at the top is used for this.
pub fn has_hint(app: &App, screen: Rect) -> bool {
    hint(app, screen).is_some()
}

pub fn draw_hint(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let Some(text) = hint(app, frame.area()).filter(|_| !area.is_empty()) else {
        return;
    };
    let button = button();
    let start = area.x + text.len() as u16;
    let place = Rect::new(start, area.y, style::width(&button), 1).intersection(area);
    frame.render_widget(Line::from(text.fg(theme::SECONDARY)), area);
    frame.render_widget(Line::from(button), place);
    app.hits.borrow_mut().add(place, Target::Key(OPEN.into()));
}

fn state_of(app: &App, permission: Permission) -> PermissionState {
    let known = app.permissions();
    known.map_or(PermissionState::Unknown, |known| known.state(permission))
}

fn name(state: PermissionState) -> (&'static str, Color) {
    match state {
        PermissionState::NotRequested => ("not requested", theme::SECONDARY),
        PermissionState::Requested => ("requested", theme::NEEDS_YOU),
        PermissionState::Confirmed => ("confirmed", theme::DONE),
        PermissionState::Suspended => ("confirmed, off now", theme::WARNING),
        PermissionState::Unknown => ("unknown", theme::SECONDARY),
    }
}

/// What a click on the row, or enter, does.
fn change(state: PermissionState) -> Option<&'static str> {
    match state {
        PermissionState::Requested => Some(texts::permissions::CONFIRM_BUTTON),
        PermissionState::Confirmed | PermissionState::Suspended => {
            Some(texts::permissions::REVOKE_BUTTON)
        }
        PermissionState::NotRequested | PermissionState::Unknown => None,
    }
}

/// What exactly it allows.
fn explanation(permission: Permission) -> &'static str {
    match permission {
        Permission::AnswerWorkerQuestions => texts::permissions::ANSWER_WORKER_QUESTIONS,
        Permission::AnswerPlannerQuestions => texts::permissions::ANSWER_PLANNER_QUESTIONS,
        Permission::AnswerIdeaQuestions => texts::permissions::ANSWER_IDEA_QUESTIONS,
        Permission::ApproveApproaches => texts::permissions::APPROVE_APPROACHES,
        Permission::MessageWorkers => texts::permissions::MESSAGE_WORKERS,
        Permission::MessageIdeas => texts::permissions::MESSAGE_IDEAS,
        Permission::RetryAndCancelWork => texts::permissions::RETRY_AND_CANCEL_WORK,
        Permission::RecommendWorkDecisions => texts::permissions::RECOMMEND_WORK_DECISIONS,
        Permission::RequestWorkChanges => texts::permissions::REQUEST_WORK_CHANGES,
        Permission::ApproveWork => texts::permissions::APPROVE_WORK,
    }
}

/// The lines below the list, about the current row.
fn below(app: &App, list: &PermissionList, room: usize) -> Vec<Line<'static>> {
    let permission = list.current();
    if list.asks.is_some() {
        let question = format!(
            "Let every connected agent of this project do this? {}",
            permission.name()
        );
        let question = wrap(&question, room).into_iter();
        return question
            .map(|line| line.fg(theme::NEEDS_YOU).bold().into())
            .collect();
    }
    let explained = explanation(permission);
    let (text, line) = match state_of(app, permission) {
        PermissionState::NotRequested => (
            format!("{explained} {}", texts::permissions::HOW_TO_REQUEST),
            Some(format!("{} = true", permission.key())),
        ),
        PermissionState::Requested => (
            format!("{explained} {}", texts::permissions::IS_REQUESTED),
            None,
        ),
        PermissionState::Confirmed => (
            format!("{explained} {}", texts::permissions::IS_CONFIRMED),
            None,
        ),
        PermissionState::Suspended | PermissionState::Unknown => (explained.into(), None),
    };
    let text = wrap(&text, room).into_iter();
    let text = text.map(|line| line.fg(theme::SECONDARY).into());
    text.chain(line.map(|line| line.fg(theme::CODE).into()))
        .collect()
}

pub fn draw_list(frame: &mut Frame<'_>, app: &App) {
    let Some(list) = &app.permission_list else {
        return;
    };
    if list.tab == Tab::Decisions {
        return settled::draw_list(frame, app, list);
    }
    let screen = frame.area();
    let width = screen.width.saturating_sub(2).min(WIDTH);
    let room = usize::from(width).saturating_sub(4);
    let has_mistake = app.permissions().is_some_and(|known| known.has_mistake);
    let about = wrap(ABOUT, room).into_iter();
    let mut above: Vec<Line<'_>> = about.map(|line| line.fg(theme::TEXT).into()).collect();
    if has_mistake {
        let mistake = wrap(MISTAKE, room).into_iter();
        above.extend(mistake.map(|line| line.fg(theme::WARNING).into()));
    }
    above.push(Line::default());
    let mut below = below(app, list, room);
    let count = Permission::ALL.len();
    // The edges, a free line above the last lines, one for the answers, and one above the keys.
    let most = usize::from(screen.height.saturating_sub(3)).saturating_sub(5);
    if above.len() + count + below.len() > most {
        above.clear();
    }
    // The question must be readable, so it counts more than the list.
    let rows = count.min(most.saturating_sub(below.len()));
    let needed = above.len() + rows + below.len().max(BELOW);
    let height = (needed.min(most) + 5) as u16;
    let x = screen.x + (screen.width.saturating_sub(width)) / 2;
    let y = screen.y + (screen.height.saturating_sub(height)) / 3;
    let area = Rect::new(x, y, width, height).intersection(screen);
    let inner = find::draw_box(
        frame,
        app,
        texts::decisions::WINDOW,
        area,
        Area::Permissions,
    );
    settled::draw_tabs(frame, app, list, area);
    let inner = Rect {
        x: inner.x + 1,
        width: inner.width.saturating_sub(2),
        ..inner
    };
    let mut places = inner.rows();
    for (line, place) in above.into_iter().zip(&mut places) {
        frame.render_widget(line, place);
    }
    let first = (list.row + 1).saturating_sub(rows);
    let shown = Permission::ALL.into_iter().enumerate().skip(first);
    for ((row, permission), place) in shown.take(rows).zip(&mut places) {
        draw_row(frame, app, list, (row, permission), place);
    }
    places.next();
    if list.asks.is_some() {
        below.push(Line::default());
    }
    let answers = below.len();
    for (index, (line, place)) in below.into_iter().zip(places).enumerate() {
        if list.asks.is_some() && index + 1 == answers {
            draw_answers(frame, app, place);
        } else {
            frame.render_widget(line, place);
        }
    }
    let mut hints = vec![
        ("esc", texts::windows::BACK_HINT),
        ("\u{2191}\u{2193}", texts::windows::MOVE_HINT),
        ("tab", texts::decisions::TAB_HINT),
    ];
    match change(state_of(app, list.current())) {
        _ if list.asks.is_some() => hints.clear(),
        Some(texts::permissions::CONFIRM_BUTTON) => {
            hints.insert(0, ("enter", texts::permissions::CONFIRM_HINT))
        }
        Some(_) => hints.insert(0, ("enter", texts::permissions::REVOKE_HINT)),
        None => {}
    }
    draw_keys(frame, app, area, area.width, &hints);
}

fn draw_row(
    frame: &mut Frame<'_>,
    app: &App,
    list: &PermissionList,
    (row, permission): (usize, Permission),
    place: Rect,
) {
    let is_current = row == list.row;
    if is_current {
        let style = Style::new().bg(theme::SELECTED);
        frame.buffer_mut().set_style(place, style);
    }
    let state = state_of(app, permission);
    let mark = if is_current { CURRENT } else { " " };
    let button = change(state).filter(|_| list.asks.is_none());
    // The buttons are below each other, and their column stays free without one.
    const BUTTON: u16 = 9;
    let [text, end] = ratatui::layout::Layout::horizontal([
        ratatui::layout::Constraint::Fill(1),
        ratatui::layout::Constraint::Length(BUTTON),
    ])
    .areas(place);
    let room = usize::from(text.width);
    let (state, color) = name(state);
    let name_room = room.saturating_sub(STATE);
    let name = cut(&format!("{mark} {}", permission.name()), name_room);
    let name = format!("{name:<name_room$}");
    frame.render_widget(Line::from(vec![name.bold(), state.fg(color)]), text);
    let mut hits = app.hits.borrow_mut();
    if list.asks.is_none() {
        hits.add(place, Target::Permission(row));
    }
    if let Some(button) = button {
        let button = style::button(button);
        let end = Rect {
            width: style::width(&button).min(end.width),
            ..end
        };
        hits.add(end, Target::ChangePermission(row));
        frame.render_widget(Line::from(button), end);
    }
}

fn draw_answers(frame: &mut Frame<'_>, app: &App, place: Rect) {
    let answers = [
        (
            'y',
            style::answer("y", texts::permissions::YES_BUTTON, Look::Likely, 0),
        ),
        (
            'n',
            style::answer("n", texts::permissions::NO_BUTTON, Look::Plain, 0),
        ),
    ];
    let mut x = place.x;
    for (key, answer) in answers {
        let button = Rect::new(x, place.y, style::width(&answer), 1).intersection(place);
        x = button.right() + 1;
        let target = Target::Key(KeyCode::Char(key).into());
        app.hits.borrow_mut().add(button, target);
        frame.render_widget(Line::from(answer), button);
    }
}
