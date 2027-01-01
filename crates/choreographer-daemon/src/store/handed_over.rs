//! What the user left to the architect to decide. `handed_over_questions.sql` has the table.

use super::plan::newest;
use super::settled::Source;
use super::{RunId, Store, Talk, now, plan};
use crate::{Error, Result, text};
use choreographer_core::asked::AskedId;
use choreographer_core::graph::{HandedOver, HandedOverState, ProposalId};
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::ChatMessage;
use choreographer_core::question::QuestionId;
use choreographer_core::settled::SettledBy;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::fmt;

/// What the architect can decide about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    Proposal(ProposalId),
    /// Never an approach.
    Question(AskedId),
}

impl fmt::Display for Handed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proposal(id) => write!(f, "proposal {}", id.0),
            Self::Question(id) => write!(f, "question {id}"),
        }
    }
}

/// A decision that the architect has to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandOver {
    pub id: i64,
    pub project: ProjectId,
    /// The conversation whose architect decides.
    pub talk: Talk,
    pub what: Handed,
    /// Milliseconds since the Unix epoch.
    pub since: i64,
}

/// Who decided about a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidedBy<'a> {
    User,
    /// The user left it to the architect, which gave this reason.
    Architect {
        reason: &'a str,
    },
}

/// A column of `revisions`: why the architect accepted it, if it did.
pub(super) const ACCEPTED_BY_ARCHITECT: &str = "(
    SELECT h.reason FROM handed_over h JOIN proposals p ON p.id = h.proposal
    WHERE h.project_id = revisions.project_id AND h.state = 'accepted'
        AND p.revision = revisions.number
) AS accepted_by_architect";

const COLUMNS: &str = "id, project_id, handed_at, proposal, worker_question, planner_question,
    idea_question, (SELECT idea_id FROM idea_messages WHERE id = idea_question) AS idea_id";

/// The column of a question, and its value. Nothing for an approach, which cannot be handed over.
fn column(asked: AskedId) -> Option<(&'static str, i64)> {
    let source = match asked {
        AskedId::Worker(id) => Source::Worker(id.0),
        AskedId::Planner(id) => Source::Planner(id.0),
        AskedId::Idea(id) => Source::Idea(id.0),
        AskedId::Approach { .. } => return None,
    };
    Some(source.column())
}

impl Store {
    /// Leaves a proposal, which the user saw on top of `revision`, to the architect.
    pub fn hand_over(&mut self, proposal: ProposalId, revision: i64) -> Result<()> {
        let transaction = self.db.transaction()?;
        let sql = "SELECT project_id FROM proposals WHERE id = ?1 AND state = 'open'";
        let project = transaction.query_row(sql, [proposal.0], |row| row.get(0));
        let project = project.optional()?.map(ProjectId);
        let project = project.ok_or_else(plan::decided)?;
        let sql =
            "SELECT EXISTS (SELECT 1 FROM handed_over WHERE proposal = ?1 AND state = 'open')";
        if transaction.query_row(sql, [proposal.0], |row| row.get(0))? {
            return Err(Error("the architect already has this proposal".into()));
        }
        if newest(&transaction, project)?.0 != revision {
            return Err(Error(
                "the graph has changed. Look at the proposal again".into(),
            ));
        }
        transaction.execute(
            "INSERT INTO handed_over (project_id, proposal, handed_at) VALUES (?1, ?2, ?3)",
            params![project.0, proposal.0, now()],
        )?;
        add_architect(&transaction, project, None)?;
        transaction.commit()?;
        Ok(())
    }

    /// Leaves a question to the architect. The caller has made sure that it waits for the user.
    /// `idea` is the one that it belongs to.
    pub fn hand_over_question(
        &mut self,
        project: ProjectId,
        asked: AskedId,
        idea: Option<IdeaId>,
    ) -> Result<()> {
        let (column, id) = column(asked)
            .ok_or_else(|| Error("an approach cannot be left to the architect".into()))?;
        let transaction = self.db.transaction()?;
        let sql = format!(
            "INSERT INTO handed_over (project_id, {column}, handed_at) VALUES (?1, ?2, ?3)
             ON CONFLICT DO NOTHING"
        );
        if transaction.execute(&sql, params![project.0, id, now()])? == 0 {
            return Err(Error("the architect already has this question".into()));
        }
        add_architect(&transaction, project, idea)?;
        transaction.commit()?;
        Ok(())
    }

    /// What waits for a decision of the architect, the oldest first.
    pub fn open_hand_overs(&self, project: ProjectId) -> Result<Vec<HandOver>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM handed_over
             WHERE project_id = ?1 AND state = 'open' ORDER BY handed_at, id"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the architect may still decide.
    pub fn is_open_hand_over(&self, id: i64) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM handed_over WHERE id = ?1 AND state = 'open')";
        Ok(self.db.query_row(sql, [id], |row| row.get(0))?)
    }

    /// Ends the hand-overs of questions that do not wait any more, for example because their work was
    /// cancelled or their idea was closed.
    pub fn end_gone_hand_overs(&mut self) -> Result<()> {
        let sql = "UPDATE handed_over SET state = 'taken_back', ended_at = ?1
            WHERE state = 'open' AND (
                EXISTS (SELECT 1 FROM questions WHERE id = worker_question AND answer IS NOT NULL)
                OR EXISTS (SELECT 1 FROM messages WHERE closes = planner_question)
                OR EXISTS (SELECT 1 FROM idea_messages WHERE closes = idea_question)
                OR EXISTS (SELECT 1 FROM idea_messages m JOIN ideas i ON i.id = m.idea_id
                    WHERE m.id = idea_question AND NOT i.is_open))";
        self.db.execute(sql, [now()])?;
        Ok(())
    }

    /// Whether somebody else decided before the architect, or nothing is left to decide.
    pub fn is_taken_back(&self, id: i64) -> Result<bool> {
        let sql = "SELECT state = 'taken_back' FROM handed_over WHERE id = ?1";
        Ok(self.db.query_row(sql, [id], |row| row.get(0))?)
    }

    /// Notes which run decides, so that this is known after a crash.
    pub fn start_hand_over(&mut self, id: i64, run: RunId) -> Result<()> {
        let sql = "UPDATE handed_over SET run_id = ?2 WHERE id = ?1";
        self.db.execute(sql, [id, run.0])?;
        Ok(())
    }

    /// What this run was for, also if it has been decided. Nothing if it answered a question.
    pub fn hand_over_of(&self, run: RunId) -> Result<Option<HandOver>> {
        let sql = format!("SELECT {COLUMNS} FROM handed_over WHERE run_id = ?1");
        Ok(self.db.query_row(&sql, [run.0], read).optional()?)
    }

    /// Gives the decision back to the user, with the advice of the architect.
    pub fn leave_to_user(&mut self, id: i64, advice: &str) -> Result<bool> {
        self.end_hand_over(id, "left", advice)
    }

    /// Gives the decision back to the user, with a sentence that says why there is none. Returns
    /// false if the architect did not have it any more.
    pub fn hand_over_failed(&mut self, id: i64, why: &str) -> Result<bool> {
        self.end_hand_over(id, "failed", why)
    }

    fn end_hand_over(&mut self, id: i64, state: &str, reason: &str) -> Result<bool> {
        let sql = "UPDATE handed_over SET state = ?2, reason = ?3, ended_at = ?4
                   WHERE id = ?1 AND state = 'open'";
        let values = params![id, state, text::clean(reason), now()];
        Ok(self.db.execute(sql, values)? > 0)
    }

    /// The open proposals that the architect has or had, with what came of it last.
    pub fn handed_over(&self, project: ProjectId) -> Result<Vec<HandedOver>> {
        let sql = "SELECT h.proposal, h.state, h.handed_at, coalesce(h.reason, '') AS reason
                   FROM handed_over h JOIN proposals p ON p.id = h.proposal
                   WHERE h.project_id = ?1 AND p.state = 'open'
                       AND h.id = (SELECT max(id) FROM handed_over WHERE proposal = p.id)
                   ORDER BY p.id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| {
            let proposal = ProposalId(row.get("proposal")?);
            Ok(read_state(row)?.map(|state| HandedOver { proposal, state }))
        })?;
        let all = rows.filter_map(rusqlite::Result::transpose);
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// The same for an open question. Nothing if the architect never had it.
    pub(super) fn question_with_architect(
        &self,
        asked: AskedId,
    ) -> Result<Option<HandedOverState>> {
        let Some((column, id)) = column(asked) else {
            return Ok(None);
        };
        let sql = format!(
            "SELECT state, handed_at, coalesce(reason, '') AS reason FROM handed_over
             WHERE {column} = ?1 ORDER BY id DESC LIMIT 1"
        );
        let mut query = self.db.prepare_cached(&sql)?;
        Ok(query.query_row([id], read_state).optional()?.flatten())
    }

    /// Adds a message about an event to a conversation. Its agent is not woken.
    pub fn note_in(&mut self, project: ProjectId, talk: Talk, text: &str) -> Result<ChatMessage> {
        match talk {
            Talk::Planner(_) => self.note(project, text),
            Talk::Idea(idea) => self.note_in_idea(project, idea, text),
        }
    }
}

/// What came of it, for the clients. Nothing if the user decided something else meanwhile.
fn read_state(row: &Row<'_>) -> rusqlite::Result<Option<HandedOverState>> {
    let state: String = row.get("state")?;
    let reason = row.get("reason")?;
    Ok(match state.as_str() {
        "open" => Some(HandedOverState::Deciding {
            since: row.get("handed_at")?,
        }),
        "left" => Some(HandedOverState::LeftToUser { advice: reason }),
        "failed" => Some(HandedOverState::Failed { why: reason }),
        _ => None,
    })
}

/// The session of the architect is kept there.
fn add_architect(db: &Connection, project: ProjectId, idea: Option<IdeaId>) -> Result<()> {
    let sql = "INSERT INTO architects (project_id, idea_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING";
    db.execute(sql, params![project.0, idea.map(|idea| idea.0)])?;
    Ok(())
}

/// Ends the hand-over of a proposal that was accepted or rejected. Nothing happens without one.
pub(super) fn decided(
    db: &Connection,
    proposal: ProposalId,
    state: &str,
    by: DecidedBy<'_>,
) -> Result<()> {
    let (state, reason) = match by {
        DecidedBy::User => ("taken_back", None),
        DecidedBy::Architect { reason } => (state, Some(reason)),
    };
    let sql = "UPDATE handed_over SET state = ?2, reason = ?3, ended_at = ?4
               WHERE proposal = ?1 AND state = 'open'";
    db.execute(sql, params![proposal.0, state, reason, now()])?;
    Ok(())
}

/// Ends the hand-over of a question that was answered. Nothing happens without one.
pub(super) fn settled(db: &Connection, source: Source, by: &SettledBy) -> Result<()> {
    if matches!(source, Source::Approach(_) | Source::Review(_)) {
        return Ok(());
    }
    let (column, id) = source.column();
    let (state, reason) = match by {
        SettledBy::Architect { reason } => ("answered", Some(reason)),
        SettledBy::User | SettledBy::Planner | SettledBy::Connected { .. } => ("taken_back", None),
    };
    let sql = format!(
        "UPDATE handed_over SET state = ?2, reason = ?3, ended_at = ?4
         WHERE {column} = ?1 AND state = 'open'"
    );
    db.execute(&sql, params![id, state, reason, now()])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<HandOver> {
    let project = ProjectId(row.get("project_id")?);
    let idea: Option<i64> = row.get("idea_id")?;
    let question = |column: &str, origin: fn(QuestionId) -> AskedId| {
        let id: Option<i64> = row.get(column)?;
        Ok::<_, rusqlite::Error>(id.map(|id| Handed::Question(origin(QuestionId(id)))))
    };
    let proposal: Option<i64> = row.get("proposal")?;
    let what = proposal
        .map(|id| Handed::Proposal(ProposalId(id)))
        .or(question("worker_question", AskedId::Worker)?)
        .or(question("planner_question", AskedId::Planner)?)
        .or(question("idea_question", AskedId::Idea)?);
    Ok(HandOver {
        id: row.get("id")?,
        project,
        talk: idea.map_or(Talk::Planner(project), |id| Talk::Idea(IdeaId(id))),
        what: what.expect("the schema wants one of them"),
        since: row.get("handed_at")?,
    })
}
