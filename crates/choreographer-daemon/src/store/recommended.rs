//! What connected agents recommend. See `recommended.rs` in the core.

use super::{Store, StoredAssignment, now};
use crate::Result;
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::Question;
use choreographer_core::question::QuestionId;
use choreographer_core::recommended::{Advice, Decision, Recommendation};
use rusqlite::{Row, params};
use std::slice;

const APPROVE: &str = "approve";
const REQUEST_CHANGES: &str = "request_changes";

impl Store {
    /// Keeps a recommendation, which must be clean and checked. It replaces the earlier one of an
    /// agent with the same name.
    pub fn recommend(&mut self, asked: AskedId, agent: &str, advice: &Advice) -> Result<()> {
        self.keep_recommendation(&asked.to_string(), agent, advice)
    }

    pub(super) fn keep_recommendation(
        &mut self,
        about: &str,
        agent: &str,
        advice: &Advice,
    ) -> Result<()> {
        let decision = advice.decision.map(|decision| match decision {
            Decision::Approve => APPROVE,
            Decision::RequestChanges => REQUEST_CHANGES,
        });
        let answers = serde_json::to_string(&advice.answers).expect("answers are valid JSON");
        self.db.execute(
            "INSERT OR REPLACE INTO recommendations
                 (asked, agent, decision, changes, answers, reason, recommended_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                about,
                agent,
                decision,
                advice.changes,
                answers,
                advice.reason,
                now()
            ],
        )?;
        Ok(())
    }

    /// The oldest first.
    pub(super) fn recommendations(&self, asked: AskedId) -> Result<Vec<Recommendation>> {
        let sql = "SELECT * FROM recommendations WHERE asked = ?1 ORDER BY id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([asked.to_string()], read_recommendation)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds them to questions of one origin, with what came of it if the architect had them.
    pub(super) fn read_recommended(
        &self,
        questions: &mut [Question],
        origin: fn(QuestionId) -> AskedId,
    ) -> Result<()> {
        for question in questions {
            let asked = origin(question.id);
            question.from_connected = self.recommendations(asked)?;
            question.handed_over = self.question_with_architect(asked)?;
        }
        Ok(())
    }

    /// The same for what this work waits for.
    pub(super) fn read_recommended_for(&self, work: &mut StoredAssignment) -> Result<()> {
        if let Some(question) = &mut work.shown.question {
            self.read_recommended(slice::from_mut(question), AskedId::Worker)?;
        }
        if let Some(approach) = &mut work.shown.approach {
            approach.from_connected = self.recommendations(AskedId::Approach {
                assignment: work.shown.id,
                version: approach.version,
            })?;
        }
        Ok(())
    }
}

pub(super) fn read_recommendation(row: &Row<'_>) -> rusqlite::Result<Recommendation> {
    let decision: Option<String> = row.get("decision")?;
    let answers: String = row.get("answers")?;
    Ok(Recommendation {
        agent: row.get("agent")?,
        at: row.get("recommended_at")?,
        advice: Advice {
            decision: decision.map(|decision| match &*decision {
                APPROVE => Decision::Approve,
                _ => Decision::RequestChanges,
            }),
            changes: row.get("changes")?,
            answers: serde_json::from_str(&answers).unwrap_or_default(),
            reason: row.get("reason")?,
        },
    })
}
