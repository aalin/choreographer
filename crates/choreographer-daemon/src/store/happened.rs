//! What connected agents can follow. The triggers in `happened.sql` record it. Here it is read, and
//! those who wait for it are woken.

use super::Store;
use crate::Result;
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::events::EventKind;
use choreographer_core::graph::TaskId;
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectId;
use rusqlite::{Connection, params};
use std::sync::{Arc, Condvar};

/// How many events are read at once. They always fit into one answer.
const PORTION: usize = 50;
/// How many of the newest events are read if the agent has no cursor.
const NEWEST: usize = 20;

/// Which events are wanted.
#[derive(Debug, Clone, Default)]
pub struct EventFilter {
    pub kinds: Vec<EventKind>,
    /// Only those of work on it.
    pub task: Option<TaskId>,
    /// Only its drafts and questions.
    pub idea: Option<IdeaId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Happened {
    pub id: i64,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub kind: EventKind,
    pub asked: Option<AskedId>,
    pub assignment: Option<AssignmentId>,
    pub draft: Option<DraftChange>,
}

/// A new revision of the draft of an idea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftChange {
    pub idea: IdeaId,
    pub revision: i64,
}

/// Events in their order.
#[derive(Debug)]
pub struct EventPage {
    pub events: Vec<Happened>,
    /// Everything up to this event was looked at.
    pub last: i64,
    /// More of the wanted ones follow.
    pub has_more: bool,
    /// How many were not wanted.
    pub left_out: usize,
}

/// Wakes everybody who waits, whenever an event is added. That is before its transaction ends, but
/// whoever wakes up needs the state's lock first, which the writer still holds.
pub(super) fn watch(db: &Connection) -> Arc<Condvar> {
    let arrived = Arc::new(Condvar::new());
    let wakes = arrived.clone();
    db.update_hook(Some(move |_, _: &str, table: &str, _| {
        if table == "happened" {
            wakes.notify_all();
        }
    }));
    arrived
}

impl Store {
    /// Is notified after each new event. Wait for it with the lock that protects this store.
    pub fn arrived(&self) -> Arc<Condvar> {
        self.arrived.clone()
    }

    /// The newest event of a project, or 0.
    pub fn last_event(&self, project: ProjectId) -> Result<i64> {
        let sql = "SELECT coalesce(max(id), 0) FROM happened WHERE project_id = ?1";
        Ok(self.db.query_row(sql, [project.0], |row| row.get(0))?)
    }

    /// The event after which the newest of the wanted ones begin.
    pub fn before_newest(&self, project: ProjectId, wanted: &EventFilter) -> Result<i64> {
        let page = self.read_events(project, 0, wanted, usize::MAX)?;
        let first = page.events.len().saturating_sub(NEWEST);
        Ok(page.events.get(first).map_or(page.last, |one| one.id - 1))
    }

    /// The first of the wanted events after this one.
    pub fn events_after(
        &self,
        project: ProjectId,
        after: i64,
        wanted: &EventFilter,
    ) -> Result<EventPage> {
        self.read_events(project, after, wanted, PORTION)
    }

    fn read_events(
        &self,
        project: ProjectId,
        after: i64,
        wanted: &EventFilter,
        most: usize,
    ) -> Result<EventPage> {
        // The tasks come from the work itself, because `tasks` only knows the newest attempt.
        let sql = "SELECT h.*, (?3 IS NULL OR coalesce(a.for_task = ?3, 0) OR EXISTS (
                       SELECT 1 FROM json_each(a.members) m WHERE m.value ->> 'task' = ?3
                   )) AND (?4 IS NULL OR coalesce(h.idea_id = ?4, 0) OR EXISTS (
                       SELECT 1 FROM idea_messages q
                       WHERE q.idea_id = ?4 AND h.asked = 'idea-' || q.id
                   )) AS is_about
                   FROM happened h LEFT JOIN assignments a ON a.id = h.assignment_id
                   WHERE h.project_id = ?1 AND h.id > ?2 ORDER BY h.id";
        let mut query = self.db.prepare_cached(sql)?;
        let task = wanted.task.map(|task| task.0);
        let idea = wanted.idea.map(|idea| idea.0);
        let mut rows = query.query(params![project.0, after, task, idea])?;
        let mut page = EventPage {
            events: Vec::new(),
            last: after,
            has_more: false,
            left_out: 0,
        };
        while let Some(row) = rows.next()? {
            let id = row.get("id")?;
            let kind: String = row.get("kind")?;
            let kind = EventKind::parse(&kind).expect("the schema only allows known kinds");
            if !wanted.kinds.contains(&kind) || !row.get::<_, bool>("is_about")? {
                page.left_out += 1;
                page.last = id;
                continue;
            }
            if page.events.len() == most {
                page.has_more = true;
                break;
            }
            let asked: Option<String> = row.get("asked")?;
            page.events.push(Happened {
                id,
                at: row.get("at")?,
                kind,
                asked: asked.map(|id| id.parse().expect("the triggers write identifiers")),
                assignment: row
                    .get::<_, Option<i64>>("assignment_id")?
                    .map(AssignmentId),
                draft: match row.get::<_, Option<i64>>("idea_id")? {
                    None => None,
                    Some(idea) => Some(DraftChange {
                        idea: IdeaId(idea),
                        revision: row.get("revision")?,
                    }),
                },
            });
            page.last = id;
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests;
