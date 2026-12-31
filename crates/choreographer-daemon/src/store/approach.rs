//! What a worker wants to do before it changes anything, and the decision about it.
//!
//! Whether the work is still before the approval follows from the newest version alone, so a crash
//! can neither lose an approval nor skip it.

use super::settled::{Settling, Source, read_by};
use super::{By, Store, StoredAssignment, now};
use crate::{Error, Result};
use choreographer_core::approach::{self, Approach, ApproachState};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::question::{self, Answer, Part};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// What becomes of a version, in the words that are stored.
struct Decided {
    state: ApproachState,
    answers: String,
    comment: String,
    /// What the worker is told.
    prompt: String,
}

impl Store {
    /// Approves the version that was read, with the answers to all of its questions. Nothing
    /// was changed yet, so the work starts again from the newest integrated commit.
    pub fn approve_approach(
        &mut self,
        id: AssignmentId,
        version: u32,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<()> {
        let parts = self.waiting_version(id, version)?.parts;
        let settling = Settling::new(by, answers)?;
        let answers = question::write(&parts, &settling.answers).map_err(Error)?;
        let decided = Decided {
            state: ApproachState::Approved,
            comment: String::new(),
            prompt: approach::approved(&parts, &answers, &settling.by),
            answers,
        };
        self.decide(id, version, &decided, &settling)
    }

    /// Asks for another version. Some answers or all of them can be missing.
    pub fn comment_approach(
        &mut self,
        id: AssignmentId,
        version: u32,
        comment: &str,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<()> {
        let settling = Settling::new(by, answers)?;
        let comment = settling.clean(comment);
        if comment.is_empty() {
            return Err(Error("say what has to be different".into()));
        }
        let parts = self.waiting_version(id, version)?.parts;
        let answers = question::write_some(&parts, &settling.answers).map_err(Error)?;
        let decided = Decided {
            state: ApproachState::Commented,
            prompt: approach::commented(&parts, &answers, &comment, &settling.by),
            comment,
            answers,
        };
        self.decide(id, version, &decided, &settling)
    }

    /// Begins approved work at `base`, and keeps what the worker is told about it.
    pub fn begin_approved(&mut self, id: AssignmentId, base: &str, prompt: &str) -> Result<()> {
        let sql = "UPDATE assignments SET base = ?2, read_base = ?2, prompt = ?3 WHERE id = ?1";
        self.db.execute(sql, params![id.0, base, prompt])?;
        Ok(())
    }

    /// The version that is decided about, if it is still the newest and waits.
    fn waiting_version(&self, id: AssignmentId, version: u32) -> Result<Approach> {
        let work = self.assignment(id)?.shown;
        let refused = |why: &str| Err(Error(format!("{why}. Nothing was sent")));
        match work.approach {
            None => refused("this work has no approach"),
            Some(newest) if newest.version != version => {
                refused("there is another version of this approach now. Read it first")
            }
            Some(newest) if newest.state != ApproachState::Waiting => {
                refused("this approach was already decided")
            }
            Some(_) if work.state != AssignmentState::NeedsInput => {
                refused("this work does not wait for a decision any more")
            }
            Some(newest) => Ok(*newest),
        }
    }

    fn decide(
        &mut self,
        id: AssignmentId,
        version: u32,
        decided: &Decided,
        settling: &Settling,
    ) -> Result<()> {
        let project = self.assignment(id)?.project;
        let Decided {
            state,
            answers,
            comment,
            prompt,
        } = decided;
        let transaction = self.db.transaction()?;
        let approach = transaction.query_row(
            "UPDATE approaches SET state = ?3, answers = ?4, comment = ?5, decided_at = ?6
             WHERE assignment_id = ?1 AND version = ?2 RETURNING id",
            params![id.0, version, state.as_str(), answers, comment, now()],
            |row| row.get(0),
        )?;
        settling.record(&transaction, project, Source::Approach(approach))?;
        // Without a base, the next run starts from the integration branch.
        transaction.execute(
            "UPDATE assignments SET state = 'queued', prompt = ?2,
                 base = CASE WHEN ?3 THEN NULL ELSE base END WHERE id = ?1",
            params![id.0, prompt, *state == ApproachState::Approved],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Adds the newest version, if this work needs an approach.
    pub(super) fn read_approach(&self, work: &mut StoredAssignment) -> Result<()> {
        if !work.shown.approach_first {
            return Ok(());
        }
        if let Some((approach, base)) = newest(&self.db, work.shown.id)? {
            work.shown.approach = Some(Box::new(approach));
            work.approach_base = base;
        }
        Ok(())
    }
}

/// Whether the worker must not change anything yet.
pub(super) fn is_before_approval(db: &Connection, id: AssignmentId) -> Result<bool> {
    let sql = "SELECT approach_first AND coalesce((SELECT state FROM approaches
                   WHERE assignment_id = a.id ORDER BY version DESC LIMIT 1), '') <> 'approved'
               FROM assignments a WHERE id = ?1";
    Ok(db.query_row(sql, [id.0], |row| row.get(0))?)
}

/// Keeps a new version, which waits for the user.
pub(super) fn add(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    text: &str,
    parts: &[Part],
) -> Result<()> {
    let parts = serde_json::to_string(parts).expect("questions are valid JSON");
    transaction.execute(
        "INSERT INTO approaches (assignment_id, version, text, parts, base, created_at)
         SELECT id, 1 + (SELECT count(*) FROM approaches WHERE assignment_id = a.id), ?2, ?3, base,
             ?4 FROM assignments a WHERE id = ?1",
        params![id.0, text.trim(), parts, now()],
    )?;
    Ok(())
}

/// The newest version, with the commit that the worker read for it.
fn newest(db: &Connection, id: AssignmentId) -> Result<Option<(Approach, Option<String>)>> {
    let sql = "SELECT a.*, s.decided_by, s.agent FROM approaches a
               LEFT JOIN settled s ON s.approach = a.id
               WHERE a.assignment_id = ?1 ORDER BY a.version DESC LIMIT 1";
    let mut query = db.prepare_cached(sql)?;
    let found = query.query_row([id.0], |row| {
        let state: String = row.get("state")?;
        let approach = Approach {
            version: row.get("version")?,
            text: row.get("text")?,
            parts: super::asking::parse(&row.get::<_, String>("parts")?),
            state: ApproachState::parse(&state).expect("the schema only allows known states"),
            answers: row.get("answers")?,
            comment: row.get("comment")?,
            at: row.get("created_at")?,
            settled_by: read_by(row)?,
            from_connected: Vec::new(),
        };
        Ok((approach, row.get("base")?))
    });
    Ok(found.optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::approach::ApproachSetting;
    use choreographer_core::assignment::RunEnd;
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::usage::RunKind;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, Store, AssignmentId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        let always = ApproachSetting::Always;
        let id = store.add_task(project, "Task", "x", always).unwrap();
        (temp, store, id)
    }

    fn end(store: &mut Store, id: AssignmentId, end: &RunEnd, report: Option<&WorkerCall>) {
        let run = store.start_run(id, RunKind::Work).unwrap();
        store.end_run(run, end, report, None).unwrap();
    }

    fn hand_in(store: &mut Store, id: AssignmentId, text: &str) {
        store.set_base(id, "old").unwrap();
        let call = WorkerCall::SubmitApproach {
            text: text.into(),
            parts: vec![Part::new("Which?", &["left", "right"])],
        };
        end(store, id, &RunEnd::ApproachSubmitted, Some(&call));
    }

    #[test]
    fn a_comment_leads_to_a_second_version_and_old_ones_cannot_be_decided() {
        let (_temp, mut store, id) = setup();
        assert!(store.approve_approach(id, 1, &[], By::User).is_err());
        hand_in(&mut store, id, "First");
        let work = store.assignment(id).unwrap().shown;
        assert_eq!(work.waiting_approach().unwrap().version, 1);
        assert_eq!(work.question, None);

        let error = store.approve_approach(id, 1, &[], By::User).unwrap_err();
        assert!(error.0.contains("is missing"), "{error}");
        assert!(store.comment_approach(id, 1, " ", &[], By::User).is_err());
        store
            .comment_approach(id, 1, "Simpler", &[], By::User)
            .unwrap();
        let work = store.assignment(id).unwrap();
        assert_eq!(work.shown.state, AssignmentState::Queued);
        assert!(work.shown.is_before_approval());
        assert!(work.prompt.contains("Simpler"), "{}", work.prompt);
        // It did not see what was merged since, so it reads the same files again.
        assert_eq!(work.base.as_deref(), Some("old"));
        let error = store
            .comment_approach(id, 1, "Again", &[], By::User)
            .unwrap_err();
        assert!(error.0.contains("already decided"), "{error}");

        hand_in(&mut store, id, "Second");
        let answers = [Answer::option(2)];
        let error = store
            .approve_approach(id, 1, &answers, By::User)
            .unwrap_err();
        assert!(error.0.contains("another version"), "{error}");
        store.approve_approach(id, 2, &answers, By::User).unwrap();
        let work = store.assignment(id).unwrap();
        assert!(!work.shown.is_before_approval());
        assert!(work.prompt.contains("The answer to your question: right"));
        assert_eq!((work.base, work.approach_base), (None, Some("old".into())));
        assert_eq!(work.shown.approach.unwrap().text, "Second");
        let sql = "SELECT text || comment FROM approaches ORDER BY version";
        let mut query = store.db.prepare(sql).unwrap();
        let all = query.query_map([], |row| row.get(0)).unwrap();
        let all: Vec<String> = all.map(|text| text.unwrap()).collect();
        assert_eq!(all, ["FirstSimpler", "Second"]);
    }

    #[test]
    fn a_crash_neither_loses_the_approval_nor_skips_it() {
        let (temp, mut store, id) = setup();
        end(&mut store, id, &RunEnd::Crashed, None);
        assert!(store.assignment(id).unwrap().shown.is_before_approval());
        hand_in(&mut store, id, "Plan");
        store
            .approve_approach(id, 1, &[Answer::option(1)], By::User)
            .unwrap();
        // Before the work has a new base, and after it.
        end(&mut store, id, &RunEnd::Crashed, None);
        drop(store);
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let work = store.assignment(id).unwrap();
        assert_eq!(
            (work.base, work.shown.state),
            (None, AssignmentState::Queued)
        );
        store.begin_approved(id, "new", &work.prompt).unwrap();
        end(&mut store, id, &RunEnd::Interrupted, None);
        let work = store.assignment(id).unwrap();
        assert!(!work.shown.is_before_approval());
        assert!(work.prompt.contains("approved your approach"));
        assert_eq!(work.base.as_deref(), Some("new"));
    }

    #[test]
    fn cancelled_work_cannot_be_approved() {
        let (_temp, mut store, id) = setup();
        hand_in(&mut store, id, "Plan");
        store.cancel(id).unwrap();
        let answers = [Answer::option(1)];
        let error = store
            .approve_approach(id, 1, &answers, By::User)
            .unwrap_err();
        assert!(error.0.contains("does not wait"), "{error}");
        assert_eq!(store.assignment(id).unwrap().shown.waiting_approach(), None);
    }
}
