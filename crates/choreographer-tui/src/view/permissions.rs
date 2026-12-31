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

const ABOUT: &str = "What your own Claude Code or Codex sessions may do in this project. A \
    permission counts for every connected agent, because their names cannot be verified.";
const MISTAKE: &str = "choreographer.toml has a mistake, so none of them counts now. What you have \
    confirmed counts again as soon as the file is correct.";

fn button() -> Vec<Span<'static>> {
    style::action("E", "look")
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
    let mut texts = [long, " Agents ask for permissions. ".into()].into_iter();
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
        PermissionState::Requested => Some("Confirm"),
        PermissionState::Confirmed | PermissionState::Suspended => Some("Revoke"),
        PermissionState::NotRequested | PermissionState::Unknown => None,
    }
}

/// What exactly it allows.
fn explanation(permission: Permission) -> &'static str {
    match permission {
        Permission::AnswerWorkerQuestions => {
            "Answer what a worker asks, once the question was passed on to you. The questions of \
             an approach are not included."
        }
        Permission::AnswerPlannerQuestions => "Answer what the planner asks you.",
        Permission::AnswerIdeaQuestions => "Answer what comes up while you discuss an idea.",
        Permission::ApproveApproaches => {
            "Approve an approach or ask for changes, and answer its questions."
        }
        Permission::MessageWorkers => {
            "Write to a worker. Its messages are advice and decide nothing."
        }
        Permission::MessageIdeas => {
            "Write to the agent of an idea, also about its draft. This is advice and decides \
             nothing."
        }
        Permission::RetryAndCancelWork => {
            "Let failed work go on, which costs tokens, and give up work, which also removes the \
             specification of its task."
        }
        Permission::RecommendWorkDecisions => {
            "Tell you whether it would approve finished work or ask for changes. You decide."
        }
        Permission::RequestWorkChanges => {
            "Ask the worker for changes of finished work, which costs tokens. After a few times in a \
             row, only you can send it back."
        }
        Permission::ApproveWork => {
            "Approve work in your place, which is then merged. All checks must have passed, and \
             work that [review] reserves for you stays with you. If you loosen those rules or \
             change checks, you confirm this again."
        }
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
            format!("{explained} To request it, put this under [mcp] in choreographer.toml:"),
            Some(format!("{} = true", permission.key())),
        ),
        PermissionState::Requested => (
            format!("{explained} It counts only after you confirm it."),
            None,
        ),
        PermissionState::Confirmed => (
            format!("{explained} It counts until you revoke it, or the file no longer asks."),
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
    let inner = find::draw_box(frame, app, "Connected agents", area, Area::Permissions);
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
        ("esc", "back"),
        ("\u{2191}\u{2193}", "move"),
        ("tab", "decisions"),
    ];
    match change(state_of(app, list.current())) {
        _ if list.asks.is_some() => hints.clear(),
        Some("Confirm") => hints.insert(0, ("enter", "confirm")),
        Some(_) => hints.insert(0, ("enter", "revoke")),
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
        ('y', style::answer("y", "Yes, confirm", Look::Likely, 0)),
        ('n', style::answer("n", "No", Look::Plain, 0)),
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
