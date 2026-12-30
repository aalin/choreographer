//! A question: at the end of the output of the worker that asks, for itself if the planner asks, and as the list in which the user answers.

use super::choice::{Setting, arrange, draw, option_lines, recommendation};
use super::{decision, style, with_bar, wrap_lines};
use crate::app::App;
use crate::app::choosing::{Asked, Kept, topics};
use crate::theme;
use choreographer_core::assignment::{Question, Respondent};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

/// With less room below the list, it gets all of it.
const LEFT: u16 = 10;

/// The question as something to read, while the list is not open.
pub fn question_lines(
    app: &App,
    asked: Asked,
    question: &Question,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = text_lines(app, asked, question, width.saturating_sub(2));
    let color = match question.waits_for {
        Respondent::User => theme::NEEDS_YOU,
        Respondent::Planner => {
            let text = "The planner looks at this first, but you can answer too.";
            let width = width.saturating_sub(2);
            lines.extend(wrap_lines(text, width, Style::new().fg(theme::WORKING)));
            theme::WORKING
        }
    };
    with_bar(lines, color)
}

/// The questions with their options, and with what is recommended.
pub fn text_lines(
    app: &App,
    asked: Asked,
    question: &Question,
    width: usize,
) -> Vec<Line<'static>> {
    let topics = topics(asked, question);
    let mut lines = Vec::new();
    for (index, topic) in topics.iter().enumerate() {
        if topics.len() > 1 {
            let text = format!("Question {} of {}", index + 1, topics.len());
            lines.push(Line::from(text.fg(theme::HEADING).bold()));
        }
        lines.extend(app.markdown.format(&topic.question, width).to_vec());
        for (number, option) in (1..).zip(&topic.options) {
            let lead = vec![style::key(&number.to_string())];
            lines.extend(option_lines(&app.markdown, lead, option, width));
        }
        if let Some(note) = &topic.note {
            lines.extend(recommendation(&app.markdown, note, width));
        }
    }
    lines
}

fn setting<'a>(app: &'a App, kept: &Kept) -> Setting<'a> {
    Setting {
        markdown: &app.markdown,
        hits: &app.hits,
        selecting: &app.selecting,
        title: decision::question_title(app, kept),
        over: kept.over,
        unfinished: app.unfinished(kept),
        is_writing: app.form.is_some(),
        approves: matches!(kept.asked, Asked::Approach(..)),
    }
}

/// Whether the whole list fits into a place, while the user does not write.
pub fn fits(app: &App, kept: &Kept, area: Rect) -> bool {
    let setting = Setting {
        is_writing: false,
        ..setting(app, kept)
    };
    let width = super::from_edge(area).width + 1;
    arrange(&setting, &kept.choice, width).close() <= area.height.into()
}

/// Draws the list at the top of a pane, and returns what is left below it.
pub fn draw_list(frame: &mut Frame<'_>, app: &App, kept: &Kept, area: Rect) -> Rect {
    let is_approach = matches!(kept.asked, Asked::Approach(..));
    let setting = setting(app, kept);
    // From the edge of the pane to the scrollbar.
    let wide = super::from_edge(area);
    let wide = Rect::new(wide.x, wide.y, wide.width + 1, wide.height);
    let wide = wide.intersection(frame.area());
    let arranged = arrange(&setting, &kept.choice, wide.width);
    let needed = arranged.height_in(area.height.into()) as u16;
    // The user compares the approach with its questions. The list can scroll.
    let needed = match is_approach && area.height >= 3 * LEFT {
        true => needed.min(area.height - LEFT),
        false => needed,
    };
    let left = area.height - needed;
    let height = if left < LEFT { area.height } else { needed };
    let place = Rect { height, ..wide };
    draw(frame, &setting, &kept.choice, arranged, place);
    let used = if left < LEFT { height } else { height + 1 };
    Rect::new(area.x, area.y + used, area.width, area.height - used)
}
