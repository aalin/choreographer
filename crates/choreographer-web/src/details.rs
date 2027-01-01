//! The details of one task. They are only read on request, so the live connection stays small. The
//! page has the title and the state of every task already.

use crate::markdown;
use crate::messages::{Block, Elapsed, Ending, TaskDetails, TaskTimes, Together};
use crate::{review, settled};
use choreographer_core::assignment::{Assignment, AssignmentState, is_running};
use choreographer_core::graph::{Progress, TaskId};
use choreographer_core::known::Known;
use choreographer_core::times;
use std::collections::BTreeSet;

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
        times: times::work_on(known, id).and_then(times_of),
        is_running: work.is_some_and(is_running),
        steps: progress.map_or_else(Vec::new, |progress| progress.steps.clone()),
        steps_done: progress.map_or(0, |progress| progress.done),
        has_failed: work.is_some_and(|work| work.state == AssignmentState::Failed),
        result: result.filter(|_| summary.is_some()),
        decision: parse(summary.and_then(|work| work.decision.as_deref())),
        summary: parse(summary.and_then(|work| work.summary.as_deref())),
        suggestions: summary.map(review::suggestions).unwrap_or_default(),
        approach: work.and_then(settled::approach),
        answered: work.map(settled::answers).unwrap_or_default(),
        reviewed: work.map(settled::reviewed).unwrap_or_default(),
        description: markdown::parse(&task.description),
        specification: parse(task.specification.as_deref()),
        images: task.images.iter().map(|image| image.name.clone()).collect(),
        model: task.model.as_ref().map(ToString::to_string),
        group,
    })
}

/// Only what counts up is left to the page.
fn times_of(work: &Assignment) -> Option<TaskTimes> {
    let started = times::started(work)?;
    let ended = times::ended(work);
    let over = |duration| Elapsed::Over {
        words: times::words(duration),
    };
    let total = match work.state.is_finished() {
        true => ended.map(|ended| over(ended - started)),
        false => Some(Elapsed::Since { at: started }),
    };
    let agents = match times::agents_since(work) {
        Some(at) => Some(Elapsed::Since { at }),
        // No agent works, so this does not depend on the time now.
        None => times::of_agents(work, 0).filter(|time| *time > 0).map(over),
    };
    Some(TaskTimes {
        started,
        ending: times::ending(work).zip(ended).map(|(words, at)| Ending {
            words: words.into(),
            at,
        }),
        agents: agents.filter(|_| total.is_some()),
        total,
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

#[cfg(test)]
mod tests;
