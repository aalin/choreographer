//! The ideas that the user discusses before any task exists: all of them at the left, and the
//! conversation about one at the right. Without room for both, there is only one of them.
//!
//! What was settled in an idea will have its place at the right of the conversation.

use super::{
    Hint, SELECTED, UNSENT, chat, cut, draw_background, draw_keys, draw_message, draw_scrollbar,
    find::age, form_height, message_form, style,
};
use crate::activity::short;
use crate::app::App;
use crate::app::ideas::{Idea, Reading};
use crate::app::scrollbars::Scrolled;
use crate::mouse::{Area, Target};
use crate::panes::GAP;
use crate::theme::{self, Color};
use choreographer_core::idea::{IdeaId, IdeaState};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;

/// From this width on, the list and the conversation are side by side.
const WIDE: u16 = 100;
const LIST: Range<u16> = 28..40;
/// Below this height, each idea has a single line.
const TALL: u16 = 12;

pub fn draw_ideas(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.ideas.is_narrow.set(area.width < WIDE);
    let list = match (app.ideas.shows_list(), app.ideas.shows_talk()) {
        (true, true) => (area.width / 4).clamp(LIST.start, LIST.end),
        (true, false) => area.width,
        (false, _) => 0,
    };
    let gap = if app.ideas.is_narrow.get() { 0 } else { GAP };
    let [list, talk] = Layout::horizontal([Constraint::Length(list), Constraint::Fill(1)])
        .spacing(gap)
        .areas(area);
    if app.ideas.shows_list() {
        draw_list(frame, app, list);
    }
    if app.ideas.shows_talk() {
        draw_idea(frame, app, talk);
    }
}

/// Draws a pane with its title and buttons at the right, and returns what is inside.
fn draw_frame(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    has_focus: bool,
    title: &str,
    buttons: &[(KeyCode, &str, &str)],
) -> Rect {
    let inner = draw_background(frame, area, has_focus);
    let line = Rect::new(inner.x, area.y, inner.width, area.height.min(1));
    let mut end = line.right();
    let mut hits = app.hits.borrow_mut();
    for (key, name, text) in buttons {
        let button = style::action(name, text);
        let width = style::width(&button);
        if line.x + width > end {
            continue;
        }
        let place = Rect::new(end - width, line.y, width, line.height);
        hits.add(place, Target::Key((*key).into()));
        frame.render_widget(Line::from(button), place);
        end = place.x.saturating_sub(1);
    }
    let room = usize::from(end.saturating_sub(line.x));
    let title = cut(title, room.saturating_sub(2));
    if !title.is_empty() {
        let title = match has_focus {
            true => style::focused_title(&title),
            false => format!(" {title} ").fg(theme::TEXT).bold(),
        };
        let place = Rect::new(line.x, line.y, title.width() as u16, line.height);
        frame.render_widget(title, place.intersection(line));
    }
    inner
}

const BACK: (KeyCode, &str, &str) = (KeyCode::Char('i'), "i", "Back");

/// What happens with an idea, in a few words, and its color.
fn state(app: &App, idea: &Idea) -> (String, Color) {
    let summary = &idea.summary;
    match summary.state {
        IdeaState::Planned => return ("\u{2713} planned".into(), theme::DONE),
        IdeaState::Closed => return ("\u{2013} closed".into(), theme::SECONDARY),
        IdeaState::Open => {}
    }
    if summary.is_working {
        if !idea.talk.writing.borrow().is_empty() {
            return ("\u{25cf} writes".into(), theme::PLANNER);
        }
        let now = idea.talk.now.as_ref();
        let line = now.and_then(|now| now.running.as_deref());
        let project = app.project.as_ref();
        let does = line.zip(project).map(|(line, one)| short(line, &one.path));
        let does = does.unwrap_or_else(|| "works".into());
        return (format!("\u{25cf} {does}"), theme::PLANNER);
    }
    if summary.problem.is_some() {
        return ("\u{2717} failed".into(), theme::FAILED);
    }
    if summary.open_questions > 0 {
        return ("? asks you".into(), theme::NEEDS_YOU);
    }
    if idea.is_new {
        return ("\u{25cf} new answer".into(), theme::ACCENT);
    }
    ("\u{25cb} open".into(), theme::SECONDARY)
}

/// A line of the list, and the idea that it belongs to.
type Row = (Option<Target>, Line<'static>);

fn unsent(app: &App, id: Option<IdeaId>) -> Span<'static> {
    match app.idea_draft(id) {
        Some(_) => format!(" {UNSENT}").fg(theme::NEEDS_YOU),
        None => "".into(),
    }
}

fn idea_rows(app: &App, idea: &Idea, width: usize, is_low: bool) -> Vec<Row> {
    let id = idea.summary.id;
    let is_chosen = app.ideas.chosen_id() == Some(id);
    let bar = || if is_chosen { SELECTED } else { " " }.fg(theme::ACCENT);
    let (text, color) = state(app, idea);
    let unsent = unsent(app, Some(id));
    let room = width.saturating_sub(1 + unsent.width());
    let mut title = idea.summary.title.clone();
    if title.is_empty() {
        title = format!("Idea {}", id.0);
    }
    let name = |text: String| match (is_chosen, idea.is_open()) {
        (true, _) => text.fg(theme::TEXT).bold(),
        (false, true) => text.fg(theme::TEXT),
        (false, false) => text.fg(theme::SECONDARY),
    };
    let lines = if is_low {
        let symbol: String = text.chars().take(1).collect();
        let title = cut(&title, room.saturating_sub(2));
        vec![vec![
            bar(),
            symbol.fg(color),
            " ".into(),
            name(title),
            unsent,
        ]]
    } else {
        let age = age((app.clock)() - idea.summary.changed_at);
        let age = format!(" \u{b7} {age}");
        let text = cut(&text, room.saturating_sub(Span::raw(&age).width()));
        vec![
            vec![bar(), name(cut(&title, room)), unsent],
            vec![bar(), text.fg(color), age.fg(theme::QUIET)],
        ]
    };
    let lines = lines.into_iter().map(|spans| {
        let mut line = Line::from(spans);
        if is_chosen {
            line = line.style(Style::new().bg(theme::SELECTED));
        }
        (Some(Target::Idea(Some(id))), line)
    });
    lines.collect()
}

fn draw_list(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Ideas);
    let is_single = !app.ideas.shows_talk();
    let has_focus = app.form.is_none();
    let buttons: &[_] = if is_single { &[BACK] } else { &[] };
    let inner = draw_frame(frame, app, area, has_focus, "Ideas", buttons);
    let width = usize::from(inner.width);
    let is_low = inner.height < TALL;
    let mut rows: Vec<Row> = Vec::new();
    let mut chosen = 0..0;

    let mut button = style::action("n", "New idea");
    button.push(unsent(app, None));
    let is_chosen = app.ideas.chosen_id().is_none();
    let bar = if is_chosen { SELECTED } else { " " };
    button.insert(0, bar.fg(theme::ACCENT));
    if is_chosen {
        chosen = 0..1;
    }
    let new = Target::Key(KeyCode::Char('n').into());
    rows.push((Some(new), button.into()));
    let [open, others] = app.ideas.ordered();
    let has_others = !others.is_empty();
    for (index, idea) in open.iter().chain(&others).enumerate() {
        if !is_low {
            rows.push((None, Line::default()));
        }
        if index == open.len() && has_others {
            let heading = cut("PLANNED AND CLOSED", width.saturating_sub(1));
            let heading = format!(" {heading}").fg(theme::HEADING).bold();
            rows.push((None, heading.into()));
        }
        let start = rows.len();
        rows.extend(idea_rows(app, idea, width, is_low));
        if app.ideas.chosen_id() == Some(idea.summary.id) {
            chosen = start..rows.len();
        }
    }

    let height = usize::from(inner.height);
    let count = rows.len();
    let mut top = app.ideas.top.get();
    if app.ideas.reveal.take() {
        top = top.min(chosen.start).max(chosen.end.saturating_sub(height));
    }
    let top = top.min(count.saturating_sub(height));
    app.ideas.top.set(top);
    let shown = rows.into_iter().skip(top);
    for (place, (target, line)) in inner.rows().zip(shown) {
        let button = match target {
            // The first line has a button and not a row.
            Some(Target::Key(_)) => Rect {
                x: place.x + 1,
                width: (line.width() as u16).saturating_sub(1),
                ..place
            },
            _ => place,
        };
        if let Some(target) = target {
            let button = button.intersection(place);
            app.hits.borrow_mut().add(button, target);
        }
        frame.buffer_mut().set_style(place, line.style);
        frame.render_widget(line, place);
    }
    draw_scrollbar(
        frame,
        &app.hits,
        Scrolled::Ideas,
        inner,
        [top, height, count],
    );
    let mut hints: Vec<Hint> = vec![("\u{2191}\u{2193}", "choose")];
    if is_single {
        hints.push(("enter", "open"));
        hints.extend(change_hint(app));
    }
    if app.form.is_none() {
        draw_keys(frame, app, area, area.width, &hints);
    }
}

/// How to close the idea, or how to go on with it.
fn change_hint(app: &App) -> Option<Hint> {
    let idea = app.ideas.chosen()?;
    Some(match idea.is_open() {
        true => ("x", "close idea"),
        false => ("r", "open again"),
    })
}

fn draw_idea(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Idea);
    let idea = app.ideas.chosen();
    let title = idea.map_or("New idea", |idea| &idea.summary.title);
    let mut buttons = vec![BACK];
    if !app.ideas.shows_list() {
        buttons.push((KeyCode::Esc, "esc", "Ideas"));
    }
    let has_focus = app.form.is_some() || !app.ideas.shows_list();
    let inner = draw_frame(frame, app, area, has_focus, title, &buttons);
    let height = match message_form(app) {
        _ if !app.can_write() => 1,
        Some((form, has_focus)) => form_height(app, form, has_focus, inner),
        _ if inner.height < 8 => 1,
        _ => 3,
    };
    let [text, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(inner);
    match idea.filter(|_| !app.can_write()) {
        Some(idea) => draw_over(frame, app, idea, bottom),
        None => draw_message(frame, app, bottom),
    }
    let mut has_more = false;
    if let Some(hint) = missing(app, idea) {
        chat::draw_hint(frame, app, &hint, text);
    } else {
        has_more = chat::draw_talk(frame, app, text).is_some();
    }
    if app.form.is_some() {
        return;
    }
    let mut hints: Vec<Hint> = Vec::new();
    if let Some(verb) = app.linked_verb() {
        hints.extend([
            ("enter", verb),
            ("L", "next link"),
            ("esc", "leave the links"),
        ]);
    } else {
        // Without it, the button to go on is in the place of the box.
        if app.can_write() {
            hints.push(("enter", "write"));
            hints.extend(change_hint(app));
        }
        if has_more {
            hints.push(super::MORE);
        }
    }
    draw_keys(frame, app, area, area.width, &hints);
}

/// Why there are no messages, if there are none.
fn missing(app: &App, idea: Option<&Idea>) -> Option<String> {
    let talk = app.talk();
    if !talk.messages.is_empty() || !talk.sent.is_empty() {
        return None;
    }
    Some(match idea.map(|idea| &idea.reading) {
        None => "What do you have in mind? Describe it, and an agent looks at the code and \
                 asks what is still open. Nothing changes in the plan."
            .into(),
        Some(Reading::Failed(problem)) => format!(
            "The conversation cannot be read: {problem}. Choose the idea again to try once more."
        ),
        Some(Reading::Done) => "There are no messages.".into(),
        Some(_) => "Loading the conversation\u{2026}".into(),
    })
}

/// Says that the idea takes no messages, and how to go on with it.
fn draw_over(frame: &mut Frame<'_>, app: &App, idea: &Idea, area: Rect) {
    let raised = Style::new().bg(theme::RAISED);
    frame.buffer_mut().set_style(area, raised);
    let text = match idea.summary.state {
        IdeaState::Planned => "This idea is planned.",
        _ => "This idea is closed.",
    };
    let button = style::action("r", "Open again");
    let width = style::width(&button);
    let button_place = Rect::new(area.x, area.y, width, area.height).intersection(area);
    let key = KeyCode::Char('r').into();
    app.hits.borrow_mut().add(button_place, Target::Key(key));
    frame.render_widget(Line::from(button), button_place);
    let left = (width + 1).min(area.width);
    let rest = Rect::new(area.x + left, area.y, area.width - left, area.height);
    let text = cut(text, rest.width.into());
    frame.render_widget(text.fg(theme::SECONDARY), rest);
}
