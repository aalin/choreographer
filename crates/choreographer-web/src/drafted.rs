//! The draft of an idea, as the page shows it: `1` is a task of the draft, and `#12` is one of the
//! plan. The page itself compares it with what the user has seen, see `page/src/drafted.ts`.

use crate::devices::hex;
use crate::markdown;
use crate::messages::{After, DraftPart, IdeaDraft, PlannedTask, ToPage};
use choreographer_core::draft::{as_seen, milestone_title, misfit, number_of};
use choreographer_core::graph::{Edit, Reference, Task, TaskId};
use choreographer_core::idea::IdeaId;
use choreographer_core::protocol::Plan;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// The draft and the tasks of the plan that came from the idea. `edits` are empty if nobody can put
/// them into the plan.
pub fn shown(idea: IdeaId, edits: &[Edit], plan: &Plan) -> ToPage {
    ToPage::IdeaDraft {
        draft: (!edits.is_empty()).then(|| IdeaDraft {
            mark: mark(edits),
            misfit: misfit(edits, plan),
            parts: edits
                .iter()
                .filter_map(|edit| part(edit, edits, plan))
                .collect(),
        }),
        planned: tasks_of(idea, plan)
            .map(|task| PlannedTask {
                task: task.id,
                title: task.title.clone(),
            })
            .collect(),
    }
}

/// The tasks of the plan that came from the idea.
pub fn tasks_of(idea: IdeaId, plan: &Plan) -> impl Iterator<Item = &Task> {
    let all = plan.graph.tasks.iter();
    all.filter(move |task| task.idea == Some(idea))
}

/// Stays the same as long as the draft does, also in another run of the program.
pub fn mark(content: &(impl Serialize + ?Sized)) -> String {
    let text = serde_json::to_vec(content).expect("a draft can be written as JSON");
    hex(&Sha256::digest(text))
}

fn part(edit: &Edit, edits: &[Edit], plan: &Plan) -> Option<DraftPart> {
    let mark = mark(&as_seen(edit));
    match edit {
        Edit::AddMilestone { key, title, goal } => Some(DraftPart {
            key: format!("milestone {key}"),
            mark,
            number: None,
            title: title.clone(),
            milestone: None,
            after: Vec::new(),
            text: markdown::parse(goal),
        }),
        Edit::AddTask {
            key,
            title,
            description,
            milestone,
            depends_on,
        } => Some(DraftPart {
            key: format!("task {key}"),
            mark,
            number: number_of(edits, key),
            title: title.clone(),
            milestone: milestone.as_ref().map(|milestone| {
                let title = milestone_title(edits, &plan.graph, milestone);
                title.map_or("a milestone that does not exist".into(), |title| {
                    format!("milestone {title}")
                })
            }),
            after: depends_on.iter().map(|on| after(on, edits)).collect(),
            text: markdown::parse(description),
        }),
        // No draft has anything else.
        _ => None,
    }
}

fn after(on: &Reference, edits: &[Edit]) -> After {
    match on {
        Reference::Id(id) => After::Plan { task: TaskId(*id) },
        Reference::Key(name) => match number_of(edits, name) {
            Some(number) => After::Draft { number },
            None => After::Missing {},
        },
    }
}
