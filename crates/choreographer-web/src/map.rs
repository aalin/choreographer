//! What the map of the plan shows besides the states: where running work is and how far it has come,
//! and what waiting proposals would add.

use crate::messages::{Section, Sketch, Steps};
use choreographer_core::assignment::{Assignment, AssignmentId, step_of};
use choreographer_core::graph::{Graph, MilestoneId, Proposal, ProposalId, TaskId};
use choreographer_core::protocol::Plan;

/// The task at which this work is shown: the first of a group. Other work has none.
pub fn stop_of(plan: &Plan, work: AssignmentId) -> Option<TaskId> {
    let tasks = plan.graph.tasks.iter().zip(&plan.states);
    let tasks = tasks.filter(|(_, state)| state.assignment == Some(work));
    let milestones = &plan.graph.milestones;
    let place = |milestone: Option<MilestoneId>| {
        let place = milestones.iter().position(|one| Some(one.id) == milestone);
        // Tasks without a milestone come last.
        place.unwrap_or(milestones.len())
    };
    let first = tasks.min_by_key(|(task, _)| place(task.milestone))?;
    Some(first.0.id)
}

pub fn steps_of(work: &Assignment) -> Option<Steps> {
    let (number, _) = step_of(work)?;
    let count = work.progress.steps.len();
    Some(Steps { number, count })
}

pub fn key_of(milestone: Option<MilestoneId>) -> String {
    match milestone {
        Some(id) => format!("milestone {}", id.0),
        None => "rest".into(),
    }
}

/// Adds the tasks and milestones that waiting proposals would add. `rest` is the title for tasks
/// without a milestone. Needs the sections of all milestones of the plan.
pub fn sketch(plan: &Plan, rest: &str, sections: &mut Vec<Section>) {
    for proposal in &plan.proposals {
        // Otherwise it does not fit any more.
        if let Ok(next) = &proposal.result {
            sketch_one(&plan.graph, rest, proposal, next, sections);
        }
    }
}

fn sketch_one(
    now: &Graph,
    rest: &str,
    proposal: &Proposal,
    next: &Graph,
    sections: &mut Vec<Section>,
) {
    let mut before = None;
    for milestone in &next.milestones {
        let key = key_of(Some(milestone.id));
        if now.milestones.iter().any(|old| old.id == milestone.id) {
            add_to(
                section_at(sections, &key),
                now,
                proposal.id,
                next,
                Some(milestone.id),
            );
            before = Some(key);
            continue;
        }
        // Another proposal can add one with the same number.
        let key = format!("proposal {} {key}", proposal.id.0);
        let mut section = empty(key.clone(), &milestone.title);
        section.proposal = Some(proposal.id);
        add_to(
            Some(&mut section),
            now,
            proposal.id,
            next,
            Some(milestone.id),
        );
        let mut keys = sections.iter().map(|section| &section.key);
        let place = keys.position(|key| Some(key) == before.as_ref());
        sections.insert(place.map_or(0, |place| place + 1), section);
        before = Some(key);
    }
    let key = key_of(None);
    if let Some(section) = section_at(sections, &key) {
        add_to(Some(section), now, proposal.id, next, None);
        return;
    }
    let mut section = empty(key, rest);
    add_to(Some(&mut section), now, proposal.id, next, None);
    if !section.sketches.is_empty() {
        let others = sections.iter().position(|section| section.key == "other");
        sections.insert(others.unwrap_or(sections.len()), section);
    }
}

fn section_at<'a>(sections: &'a mut [Section], key: &str) -> Option<&'a mut Section> {
    sections.iter_mut().find(|section| section.key == key)
}

fn empty(key: String, title: &str) -> Section {
    Section {
        key,
        title: title.into(),
        open: Vec::new(),
        finished: Vec::new(),
        sketches: Vec::new(),
        proposal: None,
    }
}

/// Adds the new tasks of one milestone, or those without one.
fn add_to(
    section: Option<&mut Section>,
    now: &Graph,
    proposal: ProposalId,
    next: &Graph,
    milestone: Option<MilestoneId>,
) {
    let Some(section) = section else { return };
    let mut after = None;
    for task in next.tasks.iter().filter(|task| task.milestone == milestone) {
        if section.open.iter().any(|item| item.task == Some(task.id)) {
            after = Some(task.id);
        } else if now.task(task.id).is_none() {
            section.sketches.push(Sketch {
                proposal,
                task: task.id,
                title: task.title.clone(),
                after,
            });
        }
    }
}
