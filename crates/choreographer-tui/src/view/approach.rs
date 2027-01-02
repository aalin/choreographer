//! The approach of a worker, and whether the worker of a task shows one.

use super::question::text_lines;
use super::{advice, draw_selectable, from_top, style, who, with_bar, wrap_lines};
use crate::app::App;
use crate::app::choosing::Asked;
use crate::selection::Region;
use crate::theme;
use choreographer_core::approach::{ApproachMark, ApproachSetting, ApproachState};
use choreographer_core::assignment::Assignment;
use choreographer_core::graph::{Author, Progress, Task, listed};
use choreographer_core::settled::SettledBy;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

/// The approach as something to read, also after the decision, so that the user can compare the
/// finished work with it.
pub fn draw_approach(
    frame: &mut Frame<'_>,
    app: &App,
    work: &Assignment,
    area: Rect,
) -> Option<&'static str> {
    let approach = work.approach.as_ref()?;
    let width = usize::from(area.width);
    let waits = work.waiting_approach().is_some();
    let heading = |text: String| style::section(text);
    let mut lines = Vec::new();
    if approach.version > 1 {
        lines.push(heading(format!("Version {}", approach.version)));
    }
    let agent = who::connected_first(approach.settled_by.as_ref());
    let is_user = approach.settled_by == Some(SettledBy::User);
    let (who, comment, answers) = match &agent {
        Some(agent) => (
            Some(format!("{agent},")),
            texts::approach::COMMENT_OF_AGENT,
            texts::approach::ANSWERS_OF_AGENT,
        ),
        None if is_user => (
            Some("You".into()),
            texts::approach::YOUR_COMMENT,
            texts::approach::YOUR_ANSWERS,
        ),
        None => (None, texts::approach::COMMENT, texts::approach::ANSWERS),
    };
    let state = match (approach.state, who) {
        (ApproachState::Waiting, _) => None,
        (ApproachState::Approved, Some(who)) => {
            Some((format!("{who} approved this approach."), theme::DONE))
        }
        (ApproachState::Approved, None) => Some((texts::approach::APPROVED.into(), theme::DONE)),
        (ApproachState::Commented, who) => {
            let what = match who {
                Some(who) => format!("{who} commented on this version."),
                None => "This version got a comment.".into(),
            };
            let text = format!("{what} The worker writes a new one.");
            Some((text, theme::SECONDARY))
        }
    };
    if let Some((text, color)) = state {
        lines.extend(wrap_lines(&text, width, Style::new().fg(color)));
    }
    let add = |lines: &mut Vec<Line<'static>>, title: &str, text: &str| {
        if !text.is_empty() {
            lines.push(Line::default());
            lines.push(heading(title.into()));
            lines.extend(app.markdown.format(text, width).to_vec());
        }
    };
    // The comment is short, and says how to read the rest.
    add(&mut lines, comment, &approach.comment);
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    if waits && !approach.from_connected.is_empty() {
        let all = &approach.from_connected;
        lines.extend(advice::about_whole(&app.markdown, all, width));
        lines.push(Line::default());
    }
    lines.extend(app.markdown.format(&approach.text, width).to_vec());
    // The list shows them already.
    if !approach.parts.is_empty() && app.choosing().is_none() {
        lines.push(Line::default());
        lines.push(heading(match approach.parts.len() {
            1 => texts::approach::QUESTION.into(),
            _ => texts::approach::QUESTIONS.into(),
        }));
        let asked = Asked::Approach(work.id, approach.version);
        let text = text_lines(app, asked, &approach.question(), width.saturating_sub(2));
        let color = if waits {
            theme::NEEDS_YOU
        } else {
            theme::SECONDARY
        };
        lines.extend(with_bar(text, color));
    }
    add(&mut lines, answers, &approach.answers);
    let first = from_top(lines.len(), &app.details_scroll, area);
    draw_selectable(frame, app, Region::Details, &lines, first, area)
}

/// Says whether the worker of a task will show its approach first, and who decided that. Empty if
/// a worker has the task already.
pub fn setting_lines(app: &App, task: &Task, width: usize) -> Vec<Line<'static>> {
    let mut states = app.plan.states.iter();
    let is_open = states.any(|now| now.task == task.id && now.progress == Progress::Open);
    // Without the changes of a proposal, because this is about what happens now.
    let Some(task) = app.plan.graph.task(task.id).filter(|_| is_open) else {
        return Vec::new();
    };
    let mark = task.approach_first.as_ref();
    let setting = app.approach_setting;
    let is_needed = app.needs_approach(task.id);
    let why = if is_needed && !setting.applies_to(mark) {
        let together = app.plan.graph.together(task.id).into_iter();
        let others = together.filter(|task| setting.applies_to(task.approach_first.as_ref()));
        let others: Vec<_> = others.map(|task| task.id).collect();
        let (tasks, need) = match others.len() {
            1 => ("task", "needs"),
            _ => ("tasks", "need"),
        };
        format!("{tasks} {} of its group {need} it", listed(&others))
    } else {
        reason(setting, mark)
    };
    let text = match is_needed {
        true => format!(
            "Approach first: yes, {why}. The worker changes nothing until you approve what it \
             will do."
        ),
        false => format!("Approach first: no, {why}."),
    };
    wrap_lines(&text, width, Style::new().fg(theme::SECONDARY))
}

/// Who decided it for a single task.
fn reason(setting: ApproachSetting, mark: Option<&ApproachMark>) -> String {
    let who = |mark: &ApproachMark| match mark.by {
        Author::User => "chosen by you",
        Author::Planner => "chosen by the planner",
        Author::Mcp => "chosen by a connected agent",
    };
    match (setting, mark) {
        (_, Some(mark)) if mark.is_of_user() => who(mark).into(),
        (ApproachSetting::Always, _) => "your setting is \"always\"".into(),
        (ApproachSetting::Never, _) => "your setting is \"never\"".into(),
        (ApproachSetting::Marked, Some(mark)) => who(mark).into(),
        (ApproachSetting::Marked, None) => "nobody has chosen it".into(),
    }
}

#[cfg(test)]
mod tests;
