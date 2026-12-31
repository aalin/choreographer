//! The details of one task and the newest output of its worker. Both are only read on request, so
//! the live connection stays small. The page has the title and the state of every task already.

use crate::chat::cut;
use crate::markdown;
use crate::messages::{Block, Entry, Said, TaskDetails, ToPage, Together};
use choreographer_core::activity::{self, CallState, Output, What};
use choreographer_core::assignment::{Assignment, AssignmentState, is_running};
use choreographer_core::doing::{doing, short};
use choreographer_core::graph::{Progress, TaskId};
use choreographer_core::known::Known;
use std::collections::BTreeSet;
use std::path::Path;

/// How many entries of the output the page shows.
const ENTRIES: usize = 20;
/// The most characters of a text of the agent, of a line, and of a result.
const TEXT: usize = 1200;
const LINE: usize = 200;
const RESULT: usize = 80;

/// Nothing if the task is not in the plan of this project.
pub fn task(known: Known<'_>, id: TaskId) -> Option<TaskDetails> {
    let plan = known.plan;
    let task = plan.graph.task(id)?;
    let is_done = |id: TaskId| {
        let mut states = plan.states.iter();
        states.any(|state| state.task == id && state.progress == Progress::Satisfied)
    };
    // One worker does the tasks of a group, so they do not wait for each other. This is also how
    // their state is found.
    let together = plan.graph.together(id);
    let is_inside = |id: TaskId| together.iter().any(|task| task.id == id);
    let needs: BTreeSet<_> = together
        .iter()
        .flat_map(|task| &task.depends_on)
        .copied()
        .filter(|other| !is_done(id) && !is_done(*other) && !is_inside(*other))
        .collect();
    let needed_by = plan.graph.tasks.iter().filter(|other| {
        let is_open = !is_done(id) && !is_done(other.id) && !is_inside(other.id);
        is_open && other.depends_on.contains(&id)
    });
    let mut milestones = plan.graph.milestones.iter();
    let milestone = milestones.find(|one| Some(one.id) == task.milestone);
    let group = plan.graph.group_of(id).map(|group| Together {
        tasks: group.tasks.iter().copied().collect(),
        text: group.text.clone(),
    });
    let work = known.work_on(id);
    let running = work.filter(|work| work.state == AssignmentState::Running);
    let progress = running.map(|work| &work.progress);
    let member = work.and_then(|work| work.group.iter().find(|member| member.task == id));
    let result = member.and_then(|member| {
        let result = member.result?;
        Some(match member.reason.as_str() {
            "" => result.to_string(),
            reason => format!("{result}: {reason}"),
        })
    });
    let summary = work.filter(|work| has_ended(work));
    Some(TaskDetails {
        task: id,
        milestone: milestone.map(|milestone| milestone.title.clone()),
        waits_for: needs.into_iter().collect(),
        needed_by: needed_by.map(|task| task.id).collect(),
        work: work.map(|work| work.id),
        is_running: work.is_some_and(is_running),
        steps: progress.map_or_else(Vec::new, |progress| progress.steps.clone()),
        steps_done: progress.map_or(0, |progress| progress.done),
        has_failed: work.is_some_and(|work| work.state == AssignmentState::Failed),
        result: result.filter(|_| summary.is_some()),
        summary: parse(summary.and_then(|work| work.summary.as_deref())),
        description: markdown::parse(&task.description),
        specification: parse(task.specification.as_deref()),
        images: task.images.iter().map(|image| image.name.clone()).collect(),
        model: task.model.as_ref().map(ToString::to_string),
        group,
    })
}

fn parse(text: Option<&str>) -> Vec<Block> {
    markdown::parse(text.unwrap_or_default())
}

/// Whether the summary is about the work as it is now. A worker that goes on writes another one.
fn has_ended(work: &Assignment) -> bool {
    match work.state {
        AssignmentState::Reviewing
        | AssignmentState::InReview
        | AssignmentState::Approved
        | AssignmentState::Done
        | AssignmentState::Failed => true,
        AssignmentState::Queued
        | AssignmentState::Running
        | AssignmentState::NeedsInput
        | AssignmentState::Cancelled => false,
    }
}

/// The newest entries in short, the newest one last.
pub fn output(entries: &[activity::Entry], project: &Path) -> ToPage {
    let first = entries.len().saturating_sub(ENTRIES);
    let entries = entries[first..].iter().map(|entry| Entry {
        id: format!("{} {}", entry.id.run, entry.id.number),
        said: said(entry, project),
    });
    ToPage::Output {
        entries: entries.collect(),
    }
}

fn said(entry: &activity::Entry, project: &Path) -> Said {
    if let What::Message { text } = &entry.what
        && entry.subagent.is_none()
    {
        let text = match text.char_indices().nth(TEXT) {
            Some((end, _)) => markdown::parse(&format!("{}\u{2026}", &text[..end])),
            None => markdown::parse(text),
        };
        return Said::Text { text };
    }
    let line = entry.line();
    let state = match &entry.what {
        What::Ended { error: Some(_), .. } => Some(CallState::Failed),
        _ => entry.state(),
    };
    let words = match state {
        Some(CallState::Running) => doing(&line, project),
        _ => short(&line, project),
    };
    let words = match entry.subagent {
        Some(_) => format!("subagent: {words}"),
        None => words,
    };
    Said::Line {
        words: cut(&words, LINE),
        result: result(&entry.what).map(|result| cut(&result, RESULT)),
        state,
        images: match &entry.what {
            What::Call(call) => call.images.clone(),
            _ => Vec::new(),
        },
    }
}

/// What came out of it in a few words.
fn result(what: &What) -> Option<String> {
    match what {
        What::Call(call) => {
            if let Some(summary) = &call.summary {
                return Some(summary.clone());
            }
            if call.changes.is_empty() {
                return last_line(&call.output);
            }
            let sum = |count: fn(&activity::FileChange) -> usize| -> usize {
                call.changes.iter().map(count).sum()
            };
            let (added, removed) = (sum(|file| file.added), sum(|file| file.removed));
            Some(format!("+{added} \u{2212}{removed}"))
        }
        What::Command { output, .. } => last_line(output),
        What::Message { .. } | What::Note { .. } | What::Ended { .. } => None,
    }
}

/// Where most programs say how it went.
fn last_line(output: &Output) -> Option<String> {
    let mut lines = output.start.iter().chain(&output.end).rev();
    let line = lines.find(|line| !line.trim().is_empty())?;
    Some(line.trim().to_owned())
}

#[cfg(test)]
mod tests;
