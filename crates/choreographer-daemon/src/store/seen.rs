//! Which run opened which image, and when. The files are not in the database.

use super::{RunId, Store};
use crate::Result;
use choreographer_core::activity::EntryId;
use choreographer_core::project::ProjectId;
use choreographer_core::seen::{SeenImage, SeenIn};
use rusqlite::{Row, params};
use std::collections::HashSet;

/// How much is kept for one project.
pub struct Limits {
    pub bytes: i64,
    /// In milliseconds.
    pub age: i64,
}

impl Store {
    pub fn add_seen_image(
        &mut self,
        project: ProjectId,
        entry: EntryId,
        file: &str,
        bytes: usize,
        at: i64,
    ) -> Result<SeenImage> {
        // `planner_of` is empty for the runs of workers and reviewers.
        let sql = "INSERT INTO seen_images
                       (project_id, run_id, entry, file, bytes, message_id, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, (SELECT max(id) FROM messages
                       WHERE project_id = (SELECT planner_of FROM runs WHERE id = ?2)), ?6)
                   RETURNING *";
        let values = params![project.0, entry.run, entry.number, file, bytes as i64, at];
        Ok(self.db.query_row(sql, values, read)?)
    }

    pub fn seen_images(&self, project: ProjectId, of: SeenIn) -> Result<Vec<SeenImage>> {
        let (sql, id) = match of {
            SeenIn::Work { assignment } => (
                "SELECT * FROM seen_images WHERE id IN (
                     SELECT max(s.id) FROM seen_images s JOIN runs r ON r.id = s.run_id
                     WHERE s.project_id = ?1 AND r.assignment_id = ?2 GROUP BY s.file)
                 ORDER BY id DESC",
                assignment.0,
            ),
            SeenIn::Conversation { from } => (
                "SELECT s.* FROM seen_images s JOIN runs r ON r.id = s.run_id
                 WHERE s.project_id = ?1 AND r.planner_of IS NOT NULL AND NOT r.is_architect
                     AND coalesce(s.message_id, 0) >= ?2
                 ORDER BY s.id",
                from,
            ),
        };
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0, id], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The images of one run, in the order in which it opened them.
    pub fn seen_in_run(&self, run: RunId) -> Result<Vec<SeenImage>> {
        let sql = "SELECT * FROM seen_images WHERE run_id = ?1 ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([run.0], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Forgets the images that are too old or too many. Those of work that has not ended have no
    /// largest age, and go last if there are too many. Returns the files of the others.
    pub fn forget_seen_images(
        &mut self,
        project: ProjectId,
        limits: &Limits,
        now: i64,
    ) -> Result<HashSet<String>> {
        let transaction = self.db.transaction()?;
        let files: Vec<(String, i64, i64, bool)> = {
            let sql = "SELECT s.file, max(s.bytes), max(s.created_at),
                           max(coalesce(a.state NOT IN ('done', 'cancelled'), 0)) AS goes_on
                       FROM seen_images s JOIN runs r ON r.id = s.run_id
                           LEFT JOIN assignments a ON a.id = r.assignment_id
                       WHERE s.project_id = ?1
                       GROUP BY s.file ORDER BY goes_on, max(s.id)";
            let mut query = transaction.prepare(sql)?;
            let rows = query.query_map([project.0], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut total: i64 = files.iter().map(|(_, bytes, ..)| bytes).sum();
        let mut kept = HashSet::new();
        for (file, bytes, last, goes_on) in files {
            let is_old = !goes_on && last < now - limits.age;
            if is_old || total > limits.bytes {
                total -= bytes;
                let sql = "DELETE FROM seen_images WHERE project_id = ?1 AND file = ?2";
                transaction.execute(sql, params![project.0, file])?;
            } else {
                kept.insert(file);
            }
        }
        transaction.commit()?;
        Ok(kept)
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<SeenImage> {
    Ok(SeenImage {
        file: row.get("file")?,
        entry: EntryId {
            run: row.get("run_id")?,
            number: row.get("entry")?,
        },
        at: row.get("created_at")?,
        after: row.get("message_id")?,
    })
}
