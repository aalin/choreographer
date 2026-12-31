//! All revisions of the drafts of ideas. They are never changed or removed.

use super::{Store, now, plan};
use crate::{Error, Result};
use choreographer_core::graph::Edit;
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectId;
use rusqlite::{Connection, Row, params};

/// A draft as it was after one change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftRevision {
    /// Counts from 1 in each idea.
    pub number: i64,
    /// Empty if this change removed the draft.
    pub edits: Vec<Edit>,
    /// Milliseconds since the Unix epoch. Nothing if it is from before revisions were kept.
    pub at: Option<i64>,
    /// When the user put it into the plan. The idea has no draft from then on, until there is a
    /// newer revision.
    pub planned_at: Option<i64>,
}

impl Store {
    /// The newest revision, or nothing if the idea never had a draft. It can have become tasks, or
    /// have removed the draft.
    pub fn current_draft(&self, project: ProjectId, id: IdeaId) -> Result<Option<DraftRevision>> {
        self.idea_summary(project, id)?;
        let sql = "SELECT * FROM idea_drafts WHERE idea_id = ?1 ORDER BY revision DESC LIMIT 1";
        let mut query = self.db.prepare_cached(sql)?;
        let mut rows = query.query([id.0])?;
        rows.next()?.map(read).transpose()
    }

    /// Any revision of the draft, also an old one.
    pub fn draft_revision(
        &self,
        project: ProjectId,
        id: IdeaId,
        number: i64,
    ) -> Result<DraftRevision> {
        self.idea_summary(project, id)?;
        let sql = "SELECT * FROM idea_drafts WHERE idea_id = ?1 AND revision = ?2";
        let mut query = self.db.prepare_cached(sql)?;
        let mut rows = query.query([id.0, number])?;
        match rows.next()? {
            Some(row) => read(row),
            None => Err(Error(format!(
                "the draft of idea {} has no revision {number}",
                id.0
            ))),
        }
    }

    /// All revisions of the draft, newest first.
    pub fn draft_revisions(&self, project: ProjectId, id: IdeaId) -> Result<Vec<DraftRevision>> {
        self.idea_summary(project, id)?;
        let sql = "SELECT * FROM idea_drafts WHERE idea_id = ?1 ORDER BY revision DESC";
        let mut query = self.db.prepare_cached(sql)?;
        query.query_and_then([id.0], read)?.collect()
    }

    /// The numbers of the revisions that became tasks, and when, oldest first.
    pub fn planned_drafts(&self, project: ProjectId, id: IdeaId) -> Result<Vec<(i64, i64)>> {
        self.idea_summary(project, id)?;
        let sql = "SELECT revision, planned_at FROM idea_drafts
                   WHERE idea_id = ?1 AND planned_at IS NOT NULL ORDER BY revision";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([id.0], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the idea is from before revisions were kept, so that earlier drafts can be lost.
    pub fn may_lack_drafts(&self, project: ProjectId, id: IdeaId) -> Result<bool> {
        self.idea_summary(project, id)?;
        let sql = "SELECT may_lack_drafts FROM ideas WHERE id = ?1";
        Ok(self.db.query_row(sql, [id.0], |row| row.get(0))?)
    }
}

/// Makes this the draft of the idea, as its next revision.
pub(super) fn add(db: &Connection, id: IdeaId, edits: &[Edit]) -> Result<()> {
    let draft = serde_json::to_string(edits).expect("edits are valid JSON");
    let at = now();
    let sql = "INSERT INTO idea_drafts (idea_id, revision, edits, created_at)
               SELECT ?1, coalesce(max(revision), 0) + 1, ?2, ?3
               FROM idea_drafts WHERE idea_id = ?1";
    db.execute(sql, params![id.0, draft, at])?;
    let sql = "UPDATE ideas SET draft = ?2, changed_at = ?3 WHERE id = ?1";
    db.execute(sql, params![id.0, draft, at])?;
    Ok(())
}

/// Notes that the newest revision became tasks.
pub(super) fn set_planned(db: &Connection, id: IdeaId) -> Result<()> {
    let sql = "UPDATE idea_drafts SET planned_at = ?2 WHERE idea_id = ?1
                   AND revision = (SELECT max(revision) FROM idea_drafts WHERE idea_id = ?1)";
    db.execute(sql, params![id.0, now()])?;
    Ok(())
}

fn read(row: &Row<'_>) -> Result<DraftRevision> {
    Ok(DraftRevision {
        number: row.get("revision")?,
        edits: plan::from_json(&row.get::<_, String>("edits")?)?,
        at: row.get("created_at")?,
        planned_at: row.get("planned_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;
    use std::path::Path;

    fn draft(key: &str) -> [Edit; 1] {
        [Edit::AddTask {
            key: key.into(),
            milestone: None,
            title: key.into(),
            description: String::new(),
            depends_on: Vec::new(),
        }]
    }

    #[test]
    fn every_change_is_a_revision_that_stays() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        let project = store.project_at(Path::new("/project")).unwrap().id;
        let id = store.start_idea(project, "Trains", &[]).unwrap();
        let other = store.start_idea(project, "Ships", &[]).unwrap();
        assert_eq!(store.current_draft(project, id).unwrap(), None);
        // There is nothing to remove yet.
        store.set_idea_draft(project, id, &[]).unwrap();
        assert_eq!(store.current_draft(project, id).unwrap(), None);

        let (a, b) = (draft("a"), draft("b"));
        for edits in [&a[..], &a, &b, &[], &[], &b] {
            store.set_idea_draft(project, id, edits).unwrap();
        }
        store.plan_idea(project, id, &b).unwrap();
        store.reopen_idea(project, id).unwrap();
        // The draft became tasks, so this one is new.
        store.set_idea_draft(project, id, &b).unwrap();
        store.set_idea_draft(project, other, &a).unwrap();

        let expected = [&a[..], &b, &[], &b, &b];
        for (number, edits) in (1..).zip(expected) {
            let found = store.draft_revision(project, id, number).unwrap();
            assert_eq!((found.number, &found.edits[..]), (number, edits));
            assert!(found.at.is_some());
            assert_eq!(found.planned_at.is_some(), number == 4);
        }
        assert!(store.draft_revision(project, id, 6).is_err());
        let current = |id| store.current_draft(project, id).unwrap().unwrap().number;
        assert_eq!((current(id), current(other)), (5, 1));
        assert_eq!(store.planned_drafts(project, id).unwrap()[0].0, 4);
        assert!(!store.may_lack_drafts(project, id).unwrap());
    }

    #[test]
    fn a_draft_from_before_is_the_first_revision_without_a_time() {
        let mut db = Connection::open_in_memory().unwrap();
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("CREATE TABLE idea_drafts"));
        migrate(&mut db, &MIGRATIONS[..before.unwrap()]).unwrap();
        db.execute_batch(
            r#"INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
            INSERT INTO ideas (id, project_id, title, draft, created_at, changed_at) VALUES
                (1, 1, 'Trains', '[{"edit":"add_task","key":"a","title":"a"}]', 0, 5),
                (2, 1, 'Ships', '[]', 0, 5);"#,
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        let (project, [id, other]) = (ProjectId(1), [1, 2].map(IdeaId));
        let first = DraftRevision {
            number: 1,
            edits: draft("a").into(),
            at: None,
            planned_at: None,
        };
        assert_eq!(store.current_draft(project, id).unwrap(), Some(first));
        assert_eq!(store.current_draft(project, other).unwrap(), None);
        assert!(store.may_lack_drafts(project, other).unwrap());
        store.set_idea_draft(project, id, &draft("b")).unwrap();
        assert_eq!(store.current_draft(project, id).unwrap().unwrap().number, 2);
    }
}
