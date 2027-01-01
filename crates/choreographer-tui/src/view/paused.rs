//! What the screen says while the whole project is paused or stopped: a line below the header with
//! a button to go on, and at the text boxes that messages are answered later. There it also says why
//! the architect would not get a message.

use super::{message_form, style, wrap};
use crate::app::architect::{capitalized, is_for_architect};
use crate::app::{App, Connection, is_running};
use crate::form::Purpose;
use crate::mouse::Target;
use crate::theme;
use choreographer_core::project::ProjectState;
use choreographer_core::to_architect::NO_QUESTION;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// The box for messages without a text, and the line that is there if a pane is low.
const BOX: u16 = 3;

/// The state, if the project is paused or stopped. It is out of date without a connection.
fn state(app: &App) -> Option<ProjectState> {
    let is_connected = app.connection == Connection::Connected;
    let project = app.project.as_ref();
    let project = project.filter(|_| is_connected && !app.is_running());
    project.map(|project| project.state)
}

/// How many lines the note below the header needs.
pub fn height(app: &App) -> u16 {
    state(app).is_some().into()
}

/// What the state means now, from the longest text to the shortest.
fn meanings(app: &App, state: ProjectState) -> Vec<String> {
    let running = app.assignments.iter().filter(|work| is_running(work));
    let running = running.count();
    let is_planning = (app.project.as_ref()).is_some_and(|project| project.planning);
    if state == ProjectState::Stopped {
        let long = match running > 0 || is_planning {
            true => "Everything is being stopped, and the work is kept.",
            false => "Everything was stopped, and the work is kept.",
        };
        return vec![long.into(), "The work is kept.".into()];
    }
    let is_asked = app
        .project
        .as_ref()
        .is_some_and(|project| project.architect_since.is_some());
    let long = match is_planning {
        true => "Nothing new starts, and the planner answers no new messages.",
        // It can still finish an answer.
        false if app.has_architect() && !is_asked => {
            "Nothing new starts, and the planner and the architect do not answer."
        }
        false => "Nothing new starts, and the planner does not answer.",
    };
    let finish = match running {
        0 => {
            let mut texts = vec![long.into()];
            if !is_planning {
                texts.push("Nothing starts, the planner does not answer.".into());
            }
            texts.push("Nothing new starts.".into());
            return texts;
        }
        1 => "1 run still finishes".to_owned(),
        _ => format!("{running} runs still finish"),
    };
    vec![
        format!("{finish}. {long}"),
        format!("{finish}. Nothing new starts."),
        format!("{finish}."),
    ]
}

/// Draws the note below the header. The button is never left out.
pub fn draw(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let Some(state) = state(app).filter(|_| !area.is_empty()) else {
        return;
    };
    frame
        .buffer_mut()
        .set_style(area, Style::new().bg(theme::WARNING_ROW));
    let button = style::action("p", "resume");
    let button_width = style::width(&button);
    // A free column separates the parts.
    let room = usize::from(area.width.saturating_sub(button_width + 1));
    let names = [
        format!(" The project is {state} "),
        format!(" {state} ").to_uppercase(),
    ];
    let name = names.into_iter().find(|name| name.len() <= room);
    let name = name.unwrap_or_default();
    let start = name.len() as u16 + u16::from(!name.is_empty());
    let place = Rect::new(area.x + start, area.y, button_width, 1).intersection(area);
    // The line appears by itself, maybe where the user was about to click.
    let key = Target::Key(KeyCode::Char('p').into());
    app.hits.borrow_mut().add_decision(place, key, "resume");
    let room = usize::from(area.width.saturating_sub(start + button_width + 1));
    let mut texts = meanings(app, state).into_iter();
    let text = texts.find(|text| text.len() <= room).unwrap_or_default();
    let mut spans = vec![Span::styled(name, style::title(theme::WARNING))];
    if start > 0 {
        spans.push(" ".into());
    }
    spans.extend(button);
    spans.extend([" ".into(), text.fg(theme::TEXT)]);
    frame.render_widget(Line::from(spans), area);
}

/// Says that a message is kept and when it is answered, from the longest text to the shortest.
/// Nothing if the box is for another text. The web page says the same in `write.tsx`.
fn later(app: &App) -> Option<[String; 3]> {
    let state = state(app)?;
    let form = message_form(app).map(|(form, _)| form);
    let purpose = form.map_or_else(|| app.message_purpose(), |form| form.purpose.clone());
    let (who, is_working) = match purpose {
        _ if form.is_some_and(is_for_architect) => ("architect", false),
        Purpose::Message => {
            let project = app.project.as_ref()?;
            ("planner", project.planning)
        }
        Purpose::Idea(id) => {
            let idea = app.ideas.chosen().filter(|_| id.is_some());
            ("agent", idea.is_some_and(|idea| idea.summary.is_working))
        }
        _ => return None,
    };
    // Stopping interrupts a turn.
    let long = match is_working && state == ProjectState::Paused {
        true => format!(
            "The {who} still ends its turn, and answers new messages when the project goes on."
        ),
        false => format!("You can write, and the {who} answers when the project goes on."),
    };
    Some([
        long,
        format!("The {who} answers when the project goes on."),
        "Answered later.".into(),
    ])
}

/// The lines above the box for messages.
fn above(app: &App, width: u16) -> Vec<String> {
    let refusal = message_form(app).and_then(|(form, _)| app.architect_refuses(form));
    // While only the prefix is there, the user still writes the question.
    let refusal = refusal.filter(|why| *why != NO_QUESTION);
    let text = match refusal {
        Some(why) => Some(format!("{}.", capitalized(why))),
        None => later(app).map(|[long, ..]| long),
    };
    let room = usize::from(width.saturating_sub(2)).max(1);
    text.map_or_else(Vec::new, |text| wrap(&text, room))
}

/// How many lines there are above the box for messages.
pub fn height_above(app: &App, width: u16) -> u16 {
    above(app, width).len() as u16
}

/// Draws the lines above the box for messages, and returns the place of the box.
pub fn draw_above(frame: &mut Frame<'_>, app: &App, area: Rect) -> Rect {
    let lines = above(app, area.width);
    let height = (lines.len() as u16).min(area.height.saturating_sub(BOX));
    for (row, line) in area.rows().zip(lines).take(height.into()) {
        let line = Line::from(vec![" ".into(), line.fg(theme::WARNING)]);
        frame.render_widget(line, row);
    }
    Rect {
        y: area.y + height,
        height: area.height - height,
        ..area
    }
}

/// The same in the line that is there instead of a box, if it fits into `room` columns.
pub fn beside(app: &App, room: usize) -> Option<Span<'static>> {
    let mut texts = later(app)?.into_iter();
    let text = texts.find(|text| text.len() + 2 <= room)?;
    Some(format!("  {text}").fg(theme::WARNING))
}

#[cfg(test)]
mod tests;
