//! Turns the draft of an idea into tasks of the plan.

use super::idea::{New, add};
use super::plan::{add_revision, apply, newest};
use super::{Change, Store, drafts, now, planner};
use crate::{Error, Result};
use choreographer_core::graph::{Author, Edit, TaskId};
use choreographer_core::idea::{self, IdeaId};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question;
use rusqlite::params;

/// What became of an idea that the user put into the plan.
#[derive(Debug)]
pub struct Planned {
    pub title: String,
    pub tasks: Vec<TaskId>,
    /// The messages in the idea that closed its open questions.
    pub closed: Vec<ChatMessage>,
    /// What the planner reads about it.
    pub told: ChatMessage,
}

impl Store {
    /// Refuses a draft that cannot go into the plan, and changes nothing. `seen` is the draft that
    /// the user saw.
    pub fn check_idea_plan(&mut self, project: ProjectId, id: IdeaId, seen: &[Edit]) -> Result<()> {
        self.check_open(project, id)?;
        let draft = self.idea_draft(project, id)?;
        let problem = if draft.edits.is_empty() {
            "this idea has no draft that could go into the plan".into()
        } else if draft.edits != seen {
            "the draft has changed since you saw it. Look at it again".into()
        } else if let Some(misfit) = draft.misfit {
            format!("the draft does not fit the plan any more: {misfit}")
        } else {
            return Ok(());
        };
        Err(Error(problem))
    }

    /// Adds the milestones and tasks of the draft to the plan, and closes the idea as planned. If
    /// the user never wrote to the planner, this creates it, because somebody has to write the
    /// specifications. After a failure, it wakes the planner, like a message of the user.
    pub fn plan_idea(&mut self, project: ProjectId, id: IdeaId, seen: &[Edit]) -> Result<Planned> {
        self.check_idea_plan(project, id, seen)?;
        let title = self.idea_summary(project, id)?.title;
        let questions = self.open_idea_questions(project, id)?;

        let transaction = self.db.transaction()?;
        let (base, graph) = newest(&transaction, project)?;
        idea::check_draft(seen, &graph).map_err(Error)?;
        let author = Author::Planner;
        let mut next = apply(&transaction, project, &graph, seen, author)?;
        let mut tasks = Vec::new();
        for task in &mut next.tasks {
            if graph.task(task.id).is_none() {
                task.idea = Some(id);
                tasks.push(task.id);
            }
        }
        let change = Change {
            project,
            base,
            edits: seen,
            reason: &format!("From the idea \"{title}\""),
            author,
            run: None,
            causes: &[],
        };
        let revision = add_revision(&transaction, &change, &next)?;

        let mut closed = Vec::new();
        for question in questions {
            let text = format!(
                "The idea is in the plan now, so this question was closed without an answer: {}",
                question::title(&question.parts)
            );
            let message = New {
                closes: Some(question.id),
                is_known: true,
                ..New::by(Speaker::Event, &text)
            };
            closed.push(add(&transaction, id, &message)?);
        }
        let sql = "UPDATE ideas SET is_open = 0, was_planned = 1, draft = '[]', changed_at = ?2
                   WHERE id = ?1";
        transaction.execute(sql, params![id.0, now()])?;
        drafts::set_planned(&transaction, id)?;

        planner::wake(&transaction, project)?;
        let numbers: Vec<_> = tasks.iter().map(|task| format!("#{}", task.0)).collect();
        let added = match numbers.is_empty() {
            true => "It added only milestones.".into(),
            false => format!(
                "Its new tasks: {}. read_task with decisions: true has the \
                 decisions about the idea.",
                numbers.join(", ")
            ),
        };
        let text = format!(
            "The user put the idea \"{title}\" into the plan. {added} The graph is now at revision \
             {revision}."
        );
        let told = planner::add(&transaction, project, Speaker::Event, &text)?;
        transaction.commit()?;
        Ok(Planned {
            title,
            tasks,
            closed,
            told,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::graph::Reference;
    use choreographer_core::idea::IdeaState;
    use std::path::Path;

    fn task(key: &str, milestone: Option<Reference>, depends_on: Vec<Reference>) -> Edit {
        Edit::AddTask {
            key: key.into(),
            milestone,
            title: key.into(),
            description: String::new(),
            depends_on,
        }
    }

    fn change(store: &mut Store, project: ProjectId, edit: Edit) {
        let change = Change {
            project,
            base: store.graph(project).unwrap().0,
            edits: &[edit],
            reason: "x",
            author: Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
    }

    fn setup() -> (tempfile::TempDir, Store, ProjectId, IdeaId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        change(&mut store, project, task("old", None, vec![]));
        let id = store.start_idea(project, "Offline mode", &[]).unwrap();
        (temp, store, project, id)
    }

    #[test]
    fn a_draft_becomes_tasks_once() {
        let (_temp, mut store, project, id) = setup();
        let key = |key: &str| Reference::Key(key.into());
        let draft = [
            Edit::AddMilestone {
                key: "m".into(),
                title: "Trains".into(),
                goal: String::new(),
            },
            task("a", Some(key("m")), vec![Reference::Id(1)]),
            task("b", Some(key("m")), vec![key("a")]),
        ];
        store.set_idea_draft(project, id, &draft).unwrap();
        // What does not touch the draft may change meanwhile.
        change(&mut store, project, task("other", None, vec![]));
        assert!(store.planner(project).unwrap().is_none());
        let planned = store.plan_idea(project, id, &draft).unwrap();

        let (_, graph) = store.graph(project).unwrap();
        let [old, other, a, b] = &graph.tasks[..] else {
            panic!("{graph:?}");
        };
        assert_eq!((old.idea, other.idea), (None, None));
        assert_eq!((a.idea, b.idea), (Some(id), Some(id)));
        assert_eq!(planned.tasks, [a.id, b.id]);
        assert_eq!(a.milestone, Some(graph.milestones[0].id));
        assert_eq!(
            (&a.depends_on, &b.depends_on),
            (&[old.id].into(), &[a.id].into())
        );
        let revision = store.revisions(project).unwrap().pop().unwrap();
        assert_eq!(revision.author, Author::Planner);
        assert_eq!(revision.reason, "From the idea \"Offline mode\"");
        assert!(store.planner(project).unwrap().is_some());
        let unread = store.unread(project).unwrap();
        let numbers = format!("#{}, #{}", a.id.0, b.id.0);
        assert!(unread[0].text.contains(&numbers), "{unread:?}");

        assert!(store.plan_idea(project, id, &draft).is_err());
        let state = store.idea_summary(project, id).unwrap().state;
        assert_eq!(state, IdeaState::Planned);
        store.reopen_idea(project, id).unwrap();
        assert!(store.idea_draft(project, id).unwrap().edits.is_empty());
        for seen in [&draft[..], &[]] {
            let error = store.plan_idea(project, id, seen).unwrap_err().0;
            assert!(error.contains("no draft"), "{error}");
        }
    }

    #[test]
    fn a_draft_that_changed_or_does_not_fit_changes_nothing() {
        let (_temp, mut store, project, id) = setup();
        let seen = [task("a", None, vec![Reference::Id(1)])];
        let newer = [task("b", None, vec![Reference::Id(1)])];
        store.set_idea_draft(project, id, &newer).unwrap();
        for (draft, expected) in [(&seen, "changed since"), (&newer, "does not fit")] {
            if draft == &newer {
                let task = Reference::Id(1);
                change(&mut store, project, Edit::RemoveTask { task });
            }
            let before = (
                store.graph(project).unwrap(),
                store.idea(project, id).unwrap(),
            );
            let error = store.plan_idea(project, id, draft).unwrap_err().0;
            assert!(error.contains(expected), "{error}");
            let after = (
                store.graph(project).unwrap(),
                store.idea(project, id).unwrap(),
            );
            assert_eq!(after, before);
            assert!(store.planner(project).unwrap().is_none());
        }
    }
}
