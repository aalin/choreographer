//! What is merged but not in the main branch yet: how much at the top, and the list.

use super::{SELECTED, cut, draw_keys, draw_scrollbar, find, style, wrap};
use crate::app::App;
use crate::app::ready::{main_name, selection};
use crate::app::scrollbars::Scrolled;
use crate::mouse::{Area, Target};
use crate::theme;
use choreographer_core::project::ReadyForMain;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

fn count(number: usize, what: &str) -> String {
    match number {
        1 => format!("1 {what}"),
        _ => format!("{number} {what}s"),
    }
}

/// The question's words for the commits.
pub fn commits(number: usize) -> String {
    count(number, "commit")
}

/// The buttons that open the list, the longest first. The last one only says what it does.
pub fn buttons(ready: &ReadyForMain) -> [Vec<Span<'static>>; 3] {
    let what = match ready.work.len() {
        0 => commits(ready.commits),
        tasks => count(tasks, "task"),
    };
    let main = ready.main.as_deref().unwrap_or("main branch");
    let likely = style::Look::Likely;
    [
        style::answer(
            "P",
            &format!("Promote {what} to {}", cut(main, 20)),
            likely,
            0,
        ),
        style::answer("P", &format!("Promote {what}"), likely, 0),
        style::answer("P", texts::ready::PROMOTE_BUTTON, likely, 0),
    ]
}

pub fn draw_ready(frame: &mut Frame<'_>, app: &App) {
    let Some(list) = &app.ready else {
        return;
    };
    let ready = app.ready_for_main();
    let work = ready.map_or(&[][..], |ready| &ready.work);
    let screen = frame.area();
    let width = usize::from(find::width(screen)).saturating_sub(2);
    let about = match ready {
        Some(ready) => {
            let (commits, main) = (commits(ready.commits), main_name(ready));
            match work.len() {
                0 => format!("Merged, but not in {main} yet: {commits}."),
                tasks => format!(
                    "Merged, but not in {main} yet: {} with {commits}.",
                    count(tasks, "task")
                ),
            }
        }
        None => texts::ready::NOTHING_LEFT.into(),
    };
    let about = wrap(&about, width);
    let note = match &list.result {
        _ if !app.can_decide() => Some((texts::ready::NO_DAEMON, theme::WARNING)),
        _ if list.is_promoting => Some((texts::ready::PROMOTING, theme::NEEDS_YOU)),
        Some((true, text)) => Some((text.as_str(), theme::DONE)),
        Some((false, text)) => Some((text.as_str(), theme::FAILED)),
        None => None,
    };
    let (note, color) = note.map_or((Vec::new(), theme::TEXT), |(text, color)| {
        (wrap(text, width), color)
    });
    let has_button = ready.is_some() && app.can_decide() && !list.is_promoting;
    // The free lines separate the parts.
    let parts = [
        about.len(),
        1 + work.len(),
        note.len() + usize::from(!note.is_empty()),
        usize::from(has_button) * 2,
    ];
    let height = 2 + parts.iter().sum::<usize>() as u16;
    let (area, inner) = find::draw_panel(frame, app, texts::ready::TITLE, height, Area::Ready);
    let [top, rows, notes, button] = Layout::vertical([
        Constraint::Length(parts[0] as u16),
        Constraint::Fill(1),
        Constraint::Length(parts[2] as u16),
        Constraint::Length(parts[3] as u16),
    ])
    .areas(inner);
    for (line, place) in about.into_iter().zip(top.rows()) {
        frame.render_widget(Line::from(line), place);
    }
    // A free line follows.
    let rows = Rect {
        height: rows.height.saturating_sub(1),
        ..rows
    };
    let visible = usize::from(rows.height);
    let chosen = list.row(work);
    let first = list.top.get().min(work.len().saturating_sub(visible));
    let first = first.clamp((chosen + 1).saturating_sub(visible.max(1)), chosen);
    list.top.set(first);
    for (index, (one, place)) in work.iter().skip(first).zip(rows.rows()).enumerate() {
        let is_chosen = first + index == chosen;
        if is_chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let bar = if is_chosen { SELECTED } else { " " };
        let number = one.task.map(|task| format!("{} ", task.0));
        let number = number.unwrap_or_default().fg(theme::NUMBER).bold();
        let room = usize::from(place.width).saturating_sub(1 + number.width());
        let title = cut(&one.title, room).fg(theme::TEXT);
        let line = Line::from(vec![bar.fg(theme::ACCENT), number, title]);
        frame.render_widget(line, place);
        let mut hits = app.hits.borrow_mut();
        hits.add(place, Target::Show(selection(one)));
    }
    list.visible.set(visible);
    let lines = [first, visible, work.len()];
    draw_scrollbar(frame, &app.hits, Scrolled::Ready, rows, lines);
    for (line, place) in note.into_iter().zip(notes.rows()) {
        frame.render_widget(Line::from(line.fg(color).bold()), place);
    }
    if let Some(ready) = ready.filter(|_| has_button && !button.is_empty()) {
        let text = format!("Promote to {}", cut(main_name(ready), 30));
        let text = style::answer("P", &text, style::Look::Likely, 2);
        let place = Rect::new(button.x, button.y, style::width(&text), 1).intersection(button);
        let key = KeyCode::Char('P').into();
        let mut hits = app.hits.borrow_mut();
        hits.add_decision(place, Target::Key(key), &ready.commit);
        frame.render_widget(Line::from(text), place);
    }
    let mut hints = vec![("esc", texts::windows::CLOSE_HINT)];
    if !work.is_empty() {
        hints.splice(
            0..0,
            [
                ("enter", texts::ready::OPEN_HINT),
                ("\u{2191}\u{2193}", texts::windows::MOVE_HINT),
            ],
        );
    }
    draw_keys(frame, app, area, area.width, &hints);
}
