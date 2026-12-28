//! The planner of a project: its session, and the messages from and to it.

use super::{Owner, RunId, Store, now};
use crate::Result;
use choreographer_core::assignment::RunEnd;
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use rusqlite::{OptionalExtension, Row, params};

/// How often a turn may crash before the planner waits for the user.
const MAX_CRASHES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPlanner {
    pub session: Option<String>,
    /// The planner failed, and waits for a message from the user.
    pub stuck: bool,
}

impl Store {
    /// The planner, if the user has ever talked to it.
    pub fn planner(&self, project: ProjectId) -> Result<Option<StoredPlanner>> {
        let sql = "SELECT session, stuck FROM planners WHERE project_id = ?1";
        let read = |row: &Row<'_>| {
            Ok(StoredPlanner {
                session: row.get(0)?,
                stuck: row.get(1)?,
            })
        };
        Ok(self.db.query_row(sql, [project.0], read).optional()?)
    }

    /// Adds a message. Those that are not from the planner itself wait for its next turn.
    pub fn say(&mut self, project: ProjectId, speaker: Speaker, text: &str) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        if speaker == Speaker::User {
            // A message from the user creates the planner, or wakes it after a failure.
            transaction.execute(
                "INSERT INTO planners (project_id) VALUES (?1)
                 ON CONFLICT DO UPDATE SET stuck = 0, crashes = 0",
                [project.0],
            )?;
        }
        let at = now();
        transaction.execute(
            "INSERT INTO messages (project_id, speaker, text, delivered, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                project.0,
                speaker.as_str(),
                text,
                speaker == Speaker::Planner,
                at
            ],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(ChatMessage {
            id,
            speaker,
            text: text.to_owned(),
            at,
        })
    }

    /// The newest messages, oldest first.
    pub fn chat(&self, project: ProjectId, limit: usize) -> Result<Vec<ChatMessage>> {
        let sql = "SELECT * FROM messages WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map(params![project.0, limit as i64], read_message)?;
        let mut messages: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        messages.reverse();
        Ok(messages)
    }

    /// What the planner has not read yet, oldest first.
    pub fn unread(&self, project: ProjectId) -> Result<Vec<ChatMessage>> {
        let sql = "SELECT * FROM messages WHERE project_id = ?1 AND delivered = 0 ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], read_message)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the planner was already asked to specify a task.
    pub fn specification_requested(&self, task: TaskId) -> Result<bool> {
        let sql = "SELECT specification_requested FROM tasks WHERE id = ?1";
        Ok(self.db.query_row(sql, [task.0], |row| row.get(0))?)
    }

    pub fn start_planner_run(&mut self, project: ProjectId, asked: &[TaskId]) -> Result<RunId> {
        let transaction = self.db.transaction()?;
        for task in asked {
            let sql = "UPDATE tasks SET specification_requested = 1 WHERE id = ?1";
            transaction.execute(sql, [task.0])?;
        }
        transaction.execute(
            "INSERT INTO runs (planner_of, started_at) VALUES (?1, ?2)",
            params![project.0, now()],
        )?;
        let run = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(RunId(run))
    }

    /// Ends a turn of the planner, which got the messages up to `last`. Unless it completed,
    /// the next turn gets them again. Returns whether the planner now waits for the user.
    pub fn end_planner_run(
        &mut self,
        run: RunId,
        project: ProjectId,
        end: &RunEnd,
        last: Option<i64>,
        cost_usd: Option<f64>,
    ) -> Result<bool> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), format!("{end:?}"), cost_usd],
        )?;
        let sql = "SELECT crashes FROM planners WHERE project_id = ?1";
        let crashes: u32 = transaction.query_row(sql, [project.0], |row| row.get(0))?;
        let (crashes, stuck) = match end {
            RunEnd::Failed(_) => (0, true),
            RunEnd::Crashed => (crashes + 1, crashes + 1 >= MAX_CRASHES),
            RunEnd::Interrupted => (crashes, false),
            _ => (0, false),
        };
        transaction.execute(
            "UPDATE planners SET crashes = ?2, stuck = ?3 WHERE project_id = ?1",
            params![project.0, crashes, stuck],
        )?;
        if *end == RunEnd::Incomplete {
            let sql = "UPDATE messages SET delivered = 1 WHERE project_id = ?1 AND id <= ?2";
            transaction.execute(sql, params![project.0, last])?;
        }
        transaction.commit()?;
        Ok(stuck)
    }

    /// Remembers the agent's session, so that the next run can continue it.
    pub fn set_session(&mut self, owner: Owner, session: Option<&str>) -> Result<()> {
        let (sql, id) = match owner {
            Owner::Assignment(id) => ("UPDATE assignments SET session = ?2 WHERE id = ?1", id.0),
            Owner::Planner(id) => (
                "UPDATE planners SET session = ?2 WHERE project_id = ?1",
                id.0,
            ),
        };
        self.db.execute(sql, params![id, session])?;
        Ok(())
    }
}

fn read_message(row: &Row<'_>) -> rusqlite::Result<ChatMessage> {
    let speaker: String = row.get("speaker")?;
    Ok(ChatMessage {
        id: row.get("id")?,
        speaker: Speaker::parse(&speaker).expect("the schema only allows known speakers"),
        text: row.get("text")?,
        at: row.get("created_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, Store, ProjectId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        store.say(project, Speaker::User, "Hello").unwrap();
        (temp, store, project)
    }

    fn turn(store: &mut Store, project: ProjectId, end: RunEnd) -> bool {
        let last = store
            .unread(project)
            .unwrap()
            .last()
            .map(|message| message.id);
        let run = store.start_planner_run(project, &[]).unwrap();
        // This arrives while the planner is busy.
        store.say(project, Speaker::Event, "News").unwrap();
        store
            .end_planner_run(run, project, &end, last, None)
            .unwrap()
    }

    fn unread(store: &Store, project: ProjectId) -> Vec<String> {
        let unread = store.unread(project).unwrap().into_iter();
        unread.map(|message| message.text).collect()
    }

    #[test]
    fn a_completed_turn_leaves_only_what_arrived_during_it() {
        let (_temp, mut store, project) = setup();
        assert!(!turn(&mut store, project, RunEnd::Incomplete));
        assert_eq!(unread(&store, project), ["News"]);
    }

    #[test]
    fn an_interrupted_turn_gets_its_messages_again() {
        let (_temp, mut store, project) = setup();
        assert!(!turn(&mut store, project, RunEnd::Interrupted));
        assert_eq!(unread(&store, project), ["Hello", "News"]);
    }

    #[test]
    fn a_planner_that_keeps_crashing_waits_for_the_user() {
        let (_temp, mut store, project) = setup();
        let stuck = [1, 2, 3].map(|_| turn(&mut store, project, RunEnd::Crashed));
        assert_eq!(stuck, [false, false, true]);
        assert!(store.planner(project).unwrap().unwrap().stuck);
        store.say(project, Speaker::User, "Try again").unwrap();
        assert!(!store.planner(project).unwrap().unwrap().stuck);
    }
}
