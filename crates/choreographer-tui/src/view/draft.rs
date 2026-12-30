//! The draft of an idea below its questions and decisions, with what an update has changed, and the
//! tasks that came from it. The names of these are different: `1` is a task of the draft, and
//! `#12` is one of the plan.

use super::ideas::{Settled, with_tail};
use super::{style, with_lead, wrap_lines};
use crate::app::App;
use crate::app::Selection;
use crate::app::draft::{ACCEPT, Change};
use crate::app::ideas::Idea;
use crate::mouse::Target;
use crate::theme::{self, Color};
use choreographer_core::graph::{Edit, Reference};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// From this height on, there is an empty line above the button.
const ROOMY: u16 = 10;

/// "1 task" or "3 tasks".
pub fn tasks(count: usize) -> String {
    match count {
        1 => "1 task".into(),
        _ => format!("{count} tasks"),
    }
}

/// Adds the draft to what is above it.
pub fn add_draft(app: &App, idea: &Idea, width: u16, all: &mut Settled) {
    let draft = &idea.drafted;
    if !idea.has_draft() {
        return;
    }
    let start = all.lines.len();
    all.heading(&format!("DRAFT {}", tasks(draft.tasks())));
    let width = usize::from(width);
    if let Some(misfit) = &draft.misfit {
        let text = format!("It does not fit the plan any more: {misfit}.");
        let failed = Style::new().fg(theme::FAILED);
        all.lines.extend(wrap_lines(&text, width, failed));
        let text = "Ask the agent for a new draft.";
        let hint = Style::new().fg(theme::NEEDS_YOU);
        all.lines.extend(wrap_lines(text, width, hint));
        all.lines.push(Line::default());
    }
    let mut number = 0;
    for (index, edit) in draft.edits.iter().enumerate() {
        if index > 0 {
            all.lines.push(Line::default());
        }
        let change = draft.change(edit).map(|change| match change {
            Change::New => ("new", theme::ADDED),
            Change::Changed => ("changed", theme::CHANGED),
        });
        match edit {
            Edit::AddMilestone { title, goal, .. } => {
                let title = plain(app, &format!("Milestone: {title}"), width, theme::HEADING);
                all.lines.extend(with_change(title, change, width));
                all.lines
                    .extend(app.markdown.format(goal, width).iter().cloned());
            }
            Edit::AddTask {
                title,
                description,
                milestone,
                depends_on,
                ..
            } => {
                number += 1;
                let lead = format!("{number} ").fg(theme::SECONDARY).bold();
                let room = width.saturating_sub(lead.width());
                let title = plain(app, title, room, theme::TEXT);
                let title = title.into_iter().map(Line::bold).collect();
                let mut lines = with_change(title, change, room);
                if let Some(milestone) = milestone {
                    let text = format!("in {}", milestone_name(app, &draft.edits, milestone));
                    lines.extend(plain(app, &text, room, theme::SECONDARY));
                }
                if !depends_on.is_empty() {
                    let text = format!("after {}", task_names(&draft.edits, depends_on));
                    lines.extend(plain(app, &text, room, theme::SECONDARY));
                }
                lines.extend(app.markdown.format(description, room).iter().cloned());
                all.lines.extend(with_lead(lines, lead));
            }
            // No draft has anything else.
            _ => {}
        }
    }
    let removed = draft.removed();
    if !removed.is_empty() {
        all.lines.push(Line::default());
    }
    for title in removed {
        let room = width.saturating_sub(2);
        let title = plain(app, title, room, theme::SECONDARY);
        let lines = with_change(title, Some(("removed", theme::REMOVED)), room);
        all.lines
            .extend(with_lead(lines, "\u{2013} ".fg(theme::REMOVED)));
    }
    all.draft = start..all.lines.len();
}

/// Adds the tasks of the plan that came from this idea. A click shows one in the panes.
pub fn add_tasks(app: &App, idea: &Idea, width: u16, all: &mut Settled) {
    let graph = &app.plan.graph;
    let planned = &idea.drafted.planned;
    if planned.is_empty() {
        return;
    }
    all.heading(&format!("IN THE PLAN {}", tasks(planned.len())));
    for task in planned.iter().filter_map(|id| graph.task(*id)) {
        let text = format!("#{} {}", task.id.0, task.title);
        let start = all.lines.len();
        all.lines
            .extend(plain(app, &text, width.into(), theme::TEXT));
        let target = Target::Show(Selection::Task(task.id));
        let rows = start..all.lines.len();
        all.targets.extend(rows.map(|row| (row, 0..width, target)));
    }
}

/// Wraps a text without Markdown. The numbers of tasks in it are links.
fn plain(app: &App, text: &str, width: usize, color: Color) -> Vec<Line<'static>> {
    // The colors come later, because the lines are kept for all texts that are the same.
    let styles = || vec![(0..text.len(), Style::new())];
    let mut lines = app.markdown.format_plain(text, width, styles).to_vec();
    for span in lines.iter_mut().flat_map(|line| &mut line.spans) {
        span.style = Style::new().fg(color).patch(span.style);
    }
    lines
}

fn with_change(
    lines: Vec<Line<'static>>,
    change: Option<(&str, Color)>,
    width: usize,
) -> Vec<Line<'static>> {
    match change {
        Some((text, color)) => {
            let tail: Span<'static> = format!("({text})").fg(color).bold();
            with_tail(lines, tail, width)
        }
        None => lines,
    }
}

fn milestone_name(app: &App, edits: &[Edit], milestone: &Reference) -> String {
    let title = match milestone {
        Reference::Id(id) => {
            let mut all = app.plan.graph.milestones.iter();
            all.find(|one| one.id.0 == *id).map(|one| &one.title)
        }
        Reference::Key(name) => edits.iter().find_map(|edit| match edit {
            Edit::AddMilestone { key, title, .. } if key == name => Some(title),
            _ => None,
        }),
    };
    title.map_or("a milestone that does not exist".into(), |title| {
        format!("milestone {title}")
    })
}

/// Such as "1, 2 and #12".
fn task_names(edits: &[Edit], depends_on: &[Reference]) -> String {
    let keys = edits.iter().filter_map(|edit| match edit {
        Edit::AddTask { key, .. } => Some(key),
        _ => None,
    });
    let keys: Vec<_> = keys.collect();
    let names = depends_on.iter().map(|on| match on {
        Reference::Id(id) => format!("#{id}"),
        Reference::Key(name) => match keys.iter().position(|key| *key == name) {
            Some(index) => (index + 1).to_string(),
            None => "a task that does not exist".into(),
        },
    });
    let mut names: Vec<_> = names.collect();
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}

/// Draws the button that puts the draft into the plan at the bottom, where it is always visible,
/// and returns the area above it.
pub fn draw_button(frame: &mut Frame<'_>, app: &App, idea: &Idea, area: Rect) -> Rect {
    if !idea.can_be_planned() {
        return area;
    }
    let gap = u16::from(area.height >= ROOMY);
    let [rest, _, line] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ])
    .areas(area);
    let button = style::answer("A", "Put into the plan", style::Look::Likely, 0);
    let place = Rect::new(line.x, line.y, style::width(&button), line.height);
    let place = place.intersection(line);
    let target = Target::Key(ACCEPT.into());
    app.hits.borrow_mut().add(place, target);
    frame.render_widget(Line::from(button), place);
    rest
}
