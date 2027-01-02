//! A question: at the end of the output of the worker that asks, for itself if the planner asks, and as the list in which the user answers.

use super::choice::{Setting, arrange, draw, has_box_below, option_lines, recommendation};
use super::{advice, decision, draw_form, form_height, handed_over, style, with_bar, wrap_lines};
use crate::app::App;
use crate::app::choosing::{Asked, Kept, topics};
use crate::app::handed_over::Handed;
use crate::form::{Form, Purpose};
use crate::theme;
use choreographer_core::assignment::{Question, Respondent};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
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
    let state = question.handed_over.as_ref();
    let outcome = handed_over::outcome(&app.markdown, state, width.saturating_sub(2));
    lines.extend(outcome);
    let color = match question.waits_for {
        Respondent::User if question.with_architect_since().is_some() => theme::ARCHITECT,
        Respondent::User => theme::NEEDS_YOU,
        Respondent::Planner => {
            let text = texts::question_pane::PLANNER_FIRST;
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
            lines.push(style::section(text));
        }
        lines.extend(app.markdown.format(&topic.question, width).to_vec());
        for (number, option) in (1..).zip(&topic.options) {
            let lead = vec![style::key(&number.to_string())];
            lines.extend(option_lines(&app.markdown, lead, option, width));
        }
        if let Some(note) = &topic.note {
            lines.extend(recommendation(&app.markdown, note, width));
        }
        for one in &topic.advice {
            lines.extend(advice::lines(&app.markdown, one, width));
        }
    }
    lines
}

fn setting<'a>(app: &'a App, kept: &Kept) -> Setting<'a> {
    let what = Handed::Question(kept.asked);
    let state = app.handed_over(what);
    Setting {
        markdown: &app.markdown,
        hits: &app.hits,
        selecting: &app.selecting,
        title: decision::question_title(app, kept),
        over: kept.over,
        unfinished: app.unfinished(kept),
        writing: app.form.as_ref().and_then(|form| match form.purpose {
            Purpose::Answer { writing, .. } => Some(writing),
            _ => None,
        }),
        approves: matches!(kept.asked, Asked::Approach(..)),
        handed_over: state,
        status: handed_over::status(app, state),
        architect: app.architect_button(what),
    }
}

/// Whether the whole list fits into a place, while the user does not write.
pub fn fits(app: &App, kept: &Kept, area: Rect) -> bool {
    let setting = Setting {
        writing: None,
        ..setting(app, kept)
    };
    let width = super::from_edge(area).width + 1;
    arrange(&setting, &kept.choice, width).close() <= area.height.into()
}

/// Draws the list at the top of a pane with the box in which the user writes, and returns what is
/// left for something else. The box is at the bottom, but directly below a question without options.
pub fn draw_answering(
    frame: &mut Frame<'_>,
    app: &App,
    kept: &Kept,
    form: Option<&Form>,
    area: Rect,
) -> Rect {
    let height = form.map_or(0, |form| form_height(app, form, true, area));
    let [list, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
    let Some(form) = form else {
        return draw_list(frame, app, kept, false, list);
    };
    if !has_box_below(&kept.choice) {
        draw_form(frame, app, form, true, bottom);
        return draw_list(frame, app, kept, false, list);
    }
    let left = draw_list(frame, app, kept, true, list);
    draw_form(
        frame,
        app,
        form,
        true,
        Rect {
            y: left.y,
            ..bottom
        },
    );
    // Only an approach is compared with its questions.
    let is_approach = matches!(kept.asked, Asked::Approach(..));
    let used = if is_approach && left.height > LEFT {
        1
    } else {
        left.height
    };
    Rect {
        y: left.y + height + used,
        height: left.height - used,
        ..left
    }
}

/// Draws the list and returns what is left below it. With `is_close`, that begins directly at its
/// end, and else the list takes a rest that is too low for anything.
fn draw_list(frame: &mut Frame<'_>, app: &App, kept: &Kept, is_close: bool, area: Rect) -> Rect {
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
    let is_all = left < LEFT && !is_close;
    let height = if is_all { area.height } else { needed };
    let place = Rect { height, ..wide };
    draw(frame, &setting, &kept.choice, arranged, place);
    let used = height + u16::from(!is_all && !is_close);
    Rect::new(area.x, area.y + used, area.width, area.height - used)
}
