//! How to use this.

use super::{draw_from_top, wrap};
use crate::app::App;
use choreographer_core::protocol::Speaker;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

const STEPS: [&str; 5] = [
    "Press m and tell the planner what you want to build.",
    "The planner proposes tasks. Press o to read the proposal, then a to accept it.",
    "Workers do the tasks by themselves, each in its own copy of the project.",
    "Press o when something needs you: a question, or finished work to review.",
    "Run `choreographer promote` in a shell to move your main branch to the approved work.",
];

const KEYS: [(&str, &[(&str, &str)]); 7] = [
    (
        "Everywhere",
        &[
            ("1 2 3, tab", "switch between Work, Plan and Planner"),
            ("o", "go to what needs a decision"),
            ("m", "write to the planner"),
            ("n", "add a task yourself, without the planner"),
            (
                "p",
                "pause or resume: running work goes on, nothing new starts",
            ),
            ("q", "leave: running work finishes in the background"),
            ("S", "stop all work and leave"),
            ("page up/down", "scroll"),
        ],
    ),
    (
        "Work: what the workers do",
        &[
            (
                "\u{2191} \u{2193}",
                "select work and see what its worker did",
            ),
            ("enter", "answer the question, or review finished work"),
            ("r", "retry failed work"),
            ("c", "cancel, or reject finished work"),
            ("esc", "back to the activity of the project"),
        ],
    ),
    (
        "Plan: the tasks and what they depend on",
        &[
            ("g", "switch between the list and the graph"),
            ("arrows", "select a task"),
            ("enter", "go to the work on the task"),
            ("a, x", "accept or reject a proposal"),
        ],
    ),
    (
        "Review of finished work",
        &[
            (
                "\u{2191} \u{2193} \u{2190} \u{2192}",
                "move by line, or by file",
            ),
            ("c", "comment on the line"),
            ("r", "send your comments and request changes"),
            ("a", "approve and merge"),
        ],
    ),
    (
        "Mouse",
        &[
            (
                "click",
                "tabs, tasks, work, lines of a review and the keys at the bottom",
            ),
            ("click again", "open what is selected"),
            ("wheel", "scroll, or move in a list"),
            (
                "drag",
                "move the graph. Shift and the wheel move it sideways",
            ),
            (
                "select text",
                "hold shift, or option or fn in some terminals",
            ),
        ],
    ),
    (
        "States of a task",
        &[
            ("open", "waits for other tasks or for its specification"),
            ("ready", "starts when a worker is free"),
            ("working", "a worker is on it"),
            (
                "asks planner",
                "the planner looks at a question first, but you can answer too",
            ),
            ("needs answer", "the worker asked you something"),
            ("to review", "finished, and you decide"),
            ("done", "merged into choreographer/integration"),
        ],
    ),
    (
        "Usage",
        &[
            (
                "$1.20",
                "what the agents report, not what you pay by subscription",
            ),
            (
                "$1.20+",
                "at least this, because some runs reported nothing",
            ),
        ],
    ),
];

pub fn draw_help(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let mut lines: Vec<Line<'_>> = vec![" How it works".bold().into()];
    for (index, step) in STEPS.iter().enumerate() {
        let text = wrap(&format!("{} {step}", index + 1), width.saturating_sub(2));
        lines.extend(text.into_iter().map(|line| Line::from(format!("  {line}"))));
    }
    for (heading, keys) in KEYS {
        lines.push(Line::default());
        lines.push(format!(" {heading}").bold().into());
        for (key, text) in keys {
            lines.push(Line::from(vec![
                format!("  {key:<14}").cyan(),
                (*text).into(),
            ]));
        }
    }
    draw_from_top(frame, app, " Help ".into(), lines, area);
}

/// Shows the first steps until there is work, and returns the area that is left.
pub fn draw_start(frame: &mut Frame<'_>, app: &App, area: Rect) -> Rect {
    let height = STEPS.len() as u16 + 2;
    // The newest activity must stay visible.
    if !app.assignments.is_empty() || area.height < height + 3 {
        return area;
    }
    let has_asked = app.chat.iter().any(|m| m.speaker == Speaker::User);
    let has_plan = !app.plan.graph.tasks.is_empty();
    let step = match () {
        () if has_plan => 2,
        () if has_asked || !app.plan.proposals.is_empty() => 1,
        () => 0,
    };
    let lines = STEPS.iter().enumerate().map(|(index, text)| {
        let line = |mark: &str| Line::from(format!(" {mark} {} {text}", index + 1));
        match index.cmp(&step) {
            std::cmp::Ordering::Less => line("\u{2713}").green(),
            std::cmp::Ordering::Equal => line("\u{25b8}").bold(),
            std::cmp::Ordering::Greater => line(" ").dark_gray(),
        }
    });
    let [top, rest] =
        Layout::vertical([Constraint::Length(height), Constraint::Fill(1)]).areas(area);
    let block = Block::bordered().title(" How to start ");
    frame.render_widget(Paragraph::new(lines.collect::<Vec<_>>()).block(block), top);
    rest
}
