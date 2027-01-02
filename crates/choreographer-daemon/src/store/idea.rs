//! Ideas with their conversation, questions, decisions and draft. All functions name the project,
//! and refuse an idea of another one. Only an open idea can change.
//!
//! The texts of the agent are cleaned here, so that no way to a client can leave it out.

use super::settled::{Settling, Source};
use super::{By, RunId, Store, Talk, architect, asking, drafts, now, plan, planner};
use crate::{Error, Result, text};
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::{Question, RunEnd};
use choreographer_core::graph::{Author, Edit};
use choreographer_core::idea::{
    self, Decision, DecisionId, Draft, Idea, IdeaId, IdeaState, IdeaSummary,
};
use choreographer_core::image::Image;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::{self, Answer, Part, QuestionId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::Value;

/// With what other tables know about an idea, for [`read_summary`].
const SUMMARIES: &str = "SELECT *, (SELECT count(*) FROM idea_messages q
        WHERE q.idea_id = ideas.id AND q.asks IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM idea_messages WHERE closes = q.id)) AS open_questions,
        (SELECT count(*) FROM handed_over h JOIN idea_messages q ON q.id = h.idea_question
        WHERE q.idea_id = ideas.id AND h.state = 'open'
            AND NOT EXISTS (SELECT 1 FROM idea_messages WHERE closes = q.id))
            AS questions_with_architect,
        (SELECT min(q.created_at) FROM idea_messages q
        WHERE q.idea_id = ideas.id AND q.asks IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM idea_messages WHERE closes = q.id)) AS asked_since,
        CASE WHEN draft != '[]' THEN (SELECT created_at FROM idea_drafts
            WHERE idea_id = ideas.id ORDER BY revision DESC LIMIT 1) END AS drafted_at,
        EXISTS (SELECT 1 FROM runs WHERE idea_id = ideas.id AND NOT is_architect
            AND ended_at IS NULL) AS is_working,
        (SELECT asked_at FROM architects WHERE idea_id = ideas.id) AS architect_since,
        draft != '[]' AS has_draft,
        (SELECT count(*) FROM idea_decisions WHERE idea_id = ideas.id) AS decisions
    FROM ideas";

/// A message that is not stored yet.
pub(super) struct New<'a> {
    pub(super) speaker: Speaker,
    pub(super) text: &'a str,
    /// The agent needs no turn to read it.
    pub(super) is_known: bool,
    pub(super) asks: &'a [Part],
    pub(super) closes: Option<QuestionId>,
    pub(super) images: &'a [Image],
    pub(super) is_unfinished: bool,
    /// The connected agent that writes by itself.
    pub(super) agent: Option<&'a str>,
    pub(super) revision: Option<i64>,
    pub(super) for_architect: bool,
    /// It belongs to what the user discusses with the architect.
    pub(super) with_architect: bool,
}

impl<'a> New<'a> {
    pub(super) fn by(speaker: Speaker, text: &'a str) -> Self {
        Self {
            speaker,
            text,
            is_known: speaker == Speaker::Planner,
            asks: &[],
            closes: None,
            images: &[],
            is_unfinished: false,
            agent: None,
            revision: None,
            for_architect: false,
            with_architect: false,
        }
    }
}

impl Store {
    /// Starts an idea with the first message of the user.
    pub fn start_idea(
        &mut self,
        project: ProjectId,
        text: &str,
        images: &[Image],
    ) -> Result<IdeaId> {
        let transaction = self.db.transaction()?;
        let id = begin(&transaction, project, text, images)?;
        let message = New {
            images,
            ..New::by(Speaker::User, text)
        };
        add(&transaction, id, &message)?;
        transaction.commit()?;
        Ok(id)
    }

    /// All ideas of a project in short form, oldest first.
    pub fn ideas(&self, project: ProjectId) -> Result<Vec<IdeaSummary>> {
        let sql = format!("{SUMMARIES} WHERE project_id = ?1 ORDER BY id");
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], read_summary)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn idea_summary(&self, project: ProjectId, id: IdeaId) -> Result<IdeaSummary> {
        let sql = format!("{SUMMARIES} WHERE project_id = ?1 AND id = ?2");
        let found = self
            .db
            .query_row(&sql, [project.0, id.0], read_summary)
            .optional()?;
        found.ok_or_else(|| Error(format!("there is no idea {} in this project", id.0)))
    }

    pub fn project_of_idea(&self, id: IdeaId) -> Result<ProjectId> {
        let sql = "SELECT project_id FROM ideas WHERE id = ?1";
        let read = |row: &Row<'_>| row.get(0).map(ProjectId);
        Ok(self.db.query_row(sql, [id.0], read)?)
    }

    /// Everything about an idea, and whether its draft still fits the newest graph.
    pub fn idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Idea> {
        Ok(Idea {
            summary: self.idea_summary(project, id)?,
            messages: self.idea_messages(id, false)?,
            questions: self.open_idea_questions(project, id)?,
            decisions: self.idea_decisions(project, id)?,
            draft: self.idea_draft(project, id)?,
            // Only the daemon knows these, see `State::read_idea`.
            agent_now: None,
            agent_text: String::new(),
        })
    }

    /// Ends the discussion for the user. A planned idea stays planned, also if it was opened again.
    pub fn close_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<()> {
        self.set_open(project, id, false)
    }

    pub fn reopen_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<()> {
        self.set_open(project, id, true)
    }

    fn set_open(&mut self, project: ProjectId, id: IdeaId, is_open: bool) -> Result<()> {
        self.idea_summary(project, id)?;
        let sql = "UPDATE ideas SET is_open = ?2, changed_at = ?3 WHERE id = ?1 AND is_open <> ?2";
        self.db.execute(sql, params![id.0, is_open, now()])?;
        Ok(())
    }

    /// Adds a message of the user.
    pub fn tell_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
        images: &[Image],
    ) -> Result<ChatMessage> {
        let message = New {
            images,
            ..New::by(Speaker::User, text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// Adds what a connected agent writes by itself. `revision` is the draft that it is about. A
    /// failed agent stays asleep until the user writes.
    pub fn advise_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        agent: &str,
        revision: Option<i64>,
        text: &str,
    ) -> Result<ChatMessage> {
        let message = New {
            agent: Some(agent),
            revision,
            ..New::by(Speaker::Mcp, text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// How often connected agents wrote in the idea since the user last wrote or answered there.
    /// Their answers do not count.
    pub fn advice_in_a_row(&self, project: ProjectId, id: IdeaId) -> Result<usize> {
        self.idea_summary(project, id)?;
        let sql = "SELECT count(*) FROM idea_messages
                   WHERE idea_id = ?1 AND speaker = 'mcp' AND closes IS NULL
                       AND id > (SELECT coalesce(max(id), 0) FROM idea_messages
                           WHERE idea_id = ?1 AND speaker = 'user')";
        let count: i64 = self.db.query_row(sql, [id.0], |row| row.get(0))?;
        Ok(count as usize)
    }

    /// Adds a message of the agent. `is_unfinished` says that it was interrupted.
    pub fn say_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
        is_unfinished: bool,
    ) -> Result<ChatMessage> {
        let text = text::clean(text);
        let message = New {
            is_unfinished,
            ..New::by(Speaker::Planner, &text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// Notes that the agent could not finish a message.
    pub fn mark_idea_unfinished(&mut self, id: IdeaId, message: i64) -> Result<ChatMessage> {
        let sql = "UPDATE idea_messages SET unfinished = 1 WHERE idea_id = ?1 AND id = ?2
                   RETURNING *";
        let values = [id.0, message];
        Ok(self.db.query_row(sql, values, read_message)?)
    }

    /// The open ideas whose agent has something to read and did not fail, oldest first.
    pub fn waiting_ideas(&self, project: ProjectId) -> Result<Vec<IdeaId>> {
        // `unread_of_idea` says what of an exchange with the architect counts. That never comes
        // alone, so the other messages are enough here.
        let sql = "SELECT id FROM ideas WHERE project_id = ?1 AND is_open AND problem IS NULL
                       AND EXISTS (SELECT 1 FROM idea_messages
                           WHERE idea_id = ideas.id AND NOT delivered AND NOT with_architect)
                   ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| Ok(IdeaId(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The session of the agent, and how many tokens it had after its last completed turn, if that
    /// is known.
    pub fn idea_session(&self, id: IdeaId) -> Result<(Option<String>, Option<u64>)> {
        let sql = "SELECT session, context FROM ideas WHERE id = ?1";
        Ok(self.db.query_row(sql, [id.0], |row| {
            let size: Option<i64> = row.get(1)?;
            Ok((row.get(0)?, size.map(|size| size as u64)))
        })?)
    }

    /// Starts a turn of the agent. A new session begins with it, unless the old one goes on.
    pub fn start_idea_run(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        goes_on: bool,
    ) -> Result<RunId> {
        let transaction = self.db.transaction()?;
        if !goes_on {
            let sql = "UPDATE ideas SET session = NULL, context = NULL WHERE id = ?1";
            transaction.execute(sql, [id.0])?;
        }
        let sql = "INSERT INTO runs (planner_of, idea_id, started_at) VALUES (?1, ?2, ?3)";
        transaction.execute(sql, [project.0, id.0, now()])?;
        let run = RunId(transaction.last_insert_rowid());
        transaction.commit()?;
        Ok(run)
    }

    /// Ends a turn of the agent, whose session has this size now. Also possible if the idea was
    /// closed meanwhile.
    pub fn end_idea_run(
        &mut self,
        run: RunId,
        id: IdeaId,
        end: &RunEnd,
        size: Option<u64>,
        cost_usd: Option<f64>,
    ) -> Result<()> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), format!("{end:?}"), cost_usd],
        )?;
        let sql = "SELECT crashes FROM ideas WHERE id = ?1";
        let crashes = transaction.query_row(sql, [id.0], |row| row.get(0))?;
        let (crashes, is_stuck) = planner::after_turn(crashes, end);
        let problem = is_stuck.then(|| match end {
            RunEnd::Failed(reason) => text::clean(reason),
            _ => "it crashed several times".into(),
        });
        let sql = "UPDATE ideas SET crashes = ?2, problem = ?3 WHERE id = ?1";
        transaction.execute(sql, params![id.0, crashes, problem])?;
        if *end == RunEnd::Incomplete {
            let sql = "UPDATE ideas SET context = ?2 WHERE id = ?1";
            transaction.execute(sql, params![id.0, size.map(|size| size as i64)])?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// What no completed turn of the agent has included yet, oldest first.
    pub fn unread_of_idea(&self, project: ProjectId, id: IdeaId) -> Result<Vec<ChatMessage>> {
        self.idea_summary(project, id)?;
        self.idea_messages(id, true)
    }

    /// Notes that a completed turn of the agent has included all messages up to `last`.
    pub fn set_idea_delivered(&mut self, project: ProjectId, id: IdeaId, last: i64) -> Result<()> {
        self.idea_summary(project, id)?;
        architect::deliver(&self.db, Talk::Idea(id), Some(last))
    }

    /// The questions of an idea that wait for the user, oldest first.
    pub fn open_idea_questions(&self, project: ProjectId, id: IdeaId) -> Result<Vec<Question>> {
        self.idea_summary(project, id)?;
        let sql = "SELECT id, asks, created_at FROM idea_messages q
                   WHERE idea_id = ?1 AND asks IS NOT NULL
                       AND NOT EXISTS (SELECT 1 FROM idea_messages WHERE closes = q.id)
                   ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| {
            let asks: String = row.get(1)?;
            Ok(Question {
                since: row.get(2)?,
                ..Question::new(QuestionId(row.get(0)?), asking::parse(&asks))
            })
        })?;
        let mut questions = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        self.read_recommended(&mut questions, AskedId::Idea)?;
        Ok(questions)
    }

    /// Asks the user something, unless too much of this idea waits for them already.
    pub fn ask_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        parts: &[Part],
    ) -> Result<ChatMessage> {
        let parts: Vec<Part> = cleaned(parts);
        question::check(&parts).map_err(Error)?;
        asking::check_count(&self.open_idea_questions(project, id)?)?;
        let text = question::describe(&parts, "The planner");
        let message = New {
            asks: &parts,
            ..New::by(Speaker::Planner, &text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// Answers all parts of an open question. Only an answer of the user, or one that
    /// the user left to the architect, wakes an agent that failed.
    pub fn answer_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<ChatMessage> {
        let parts = self.open_idea_question(project, id, question)?.parts;
        let settling = Settling::new(by, answers)?;
        let text = question::write(&parts, &settling.answers).map_err(Error)?;
        self.check_open(project, id)?;
        let transaction = self.db.transaction()?;
        let message = New {
            closes: Some(question),
            ..New::by(settling.speaker(), &text)
        };
        let mut message = add(&transaction, id, &message)?;
        message.settled_by = Some(settling.by.clone());
        settling.record(&transaction, project, Source::Idea(question.0))?;
        touch(&transaction, id)?;
        transaction.commit()?;
        Ok(message)
    }

    /// Closes an open question for the user without an answer. The agent reads about it.
    pub fn dismiss_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
    ) -> Result<ChatMessage> {
        let text = asking::dismissed(&self.open_idea_question(project, id, question)?);
        let message = New {
            closes: Some(question),
            ..New::by(Speaker::Event, &text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// Takes an open question back for the agent, which needs no turn to read about it.
    pub fn withdraw_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
    ) -> Result<ChatMessage> {
        let text = asking::withdrawn(&self.open_idea_question(project, id, question)?);
        let message = New {
            closes: Some(question),
            is_known: true,
            ..New::by(Speaker::Event, &text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// Adds a message about an event for the user. The agent is not woken for it.
    pub fn note_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
    ) -> Result<ChatMessage> {
        let message = New {
            is_known: true,
            ..New::by(Speaker::Event, text)
        };
        self.add_to_idea(project, id, &message)
    }

    /// The decisions so far, oldest first.
    pub fn idea_decisions(&self, project: ProjectId, id: IdeaId) -> Result<Vec<Decision>> {
        self.idea_summary(project, id)?;
        let sql = "SELECT * FROM idea_decisions WHERE idea_id = ?1 ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let mut rows = query.query([id.0])?;
        let mut decisions = Vec::new();
        while let Some(row) = rows.next()? {
            decisions.push(Decision {
                id: DecisionId(row.get("id")?),
                text: row.get("text")?,
                by: plan::author(row)?,
                question: row.get::<_, Option<i64>>("question_id")?.map(QuestionId),
            });
        }
        Ok(decisions)
    }

    /// Adds a decision. `question` is the one of this idea that it follows from.
    pub fn add_decision(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
        by: Author,
        question: Option<QuestionId>,
    ) -> Result<DecisionId> {
        let text = text::clean(text);
        idea::check_decision(&text, by).map_err(Error)?;
        self.check_open(project, id)?;
        if let Some(question) = question {
            let sql = "SELECT EXISTS (SELECT 1 FROM idea_messages
                       WHERE id = ?1 AND idea_id = ?2 AND asks IS NOT NULL)";
            let is_known: bool = self
                .db
                .query_row(sql, [question.0, id.0], |row| row.get(0))?;
            if !is_known {
                return Err(Error(format!("this idea has no question {}", question.0)));
            }
        }
        let transaction = self.db.transaction()?;
        transaction.execute(
            "INSERT INTO idea_decisions (idea_id, text, author, question_id)
             VALUES (?1, ?2, ?3, ?4)",
            params![id.0, text.trim(), by.as_str(), question.map(|one| one.0)],
        )?;
        let decision = DecisionId(transaction.last_insert_rowid());
        touch(&transaction, id)?;
        transaction.commit()?;
        Ok(decision)
    }

    /// Changes the text of a decision, and who made it.
    pub fn change_decision(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        decision: DecisionId,
        text: &str,
        by: Author,
    ) -> Result<()> {
        let text = text::clean(text);
        idea::check_decision(&text, by).map_err(Error)?;
        self.check_open(project, id)?;
        let transaction = self.db.transaction()?;
        let count = transaction.execute(
            "UPDATE idea_decisions SET text = ?3, author = ?4 WHERE id = ?1 AND idea_id = ?2",
            params![decision.0, id.0, text.trim(), by.as_str()],
        )?;
        check_found(count, decision)?;
        touch(&transaction, id)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_decision(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        decision: DecisionId,
    ) -> Result<()> {
        self.check_open(project, id)?;
        let transaction = self.db.transaction()?;
        let sql = "DELETE FROM idea_decisions WHERE id = ?1 AND idea_id = ?2";
        check_found(transaction.execute(sql, [decision.0, id.0])?, decision)?;
        touch(&transaction, id)?;
        transaction.commit()?;
        Ok(())
    }

    /// The newest draft, and whether it still fits the newest graph.
    pub fn idea_draft(&mut self, project: ProjectId, id: IdeaId) -> Result<Draft> {
        self.idea_summary(project, id)?;
        let sql = "SELECT draft FROM ideas WHERE id = ?1";
        let draft: String = self.db.query_row(sql, [id.0], |row| row.get(0))?;
        let edits: Vec<Edit> = plan::from_json(&draft)?;
        let misfit = self.draft_fits(project, &edits).err().map(|error| error.0);
        Ok(Draft { edits, misfit })
    }

    /// Replaces the draft, if the new one fits the newest graph. An empty one removes it. Each
    /// change is a new revision.
    pub fn set_idea_draft(&mut self, project: ProjectId, id: IdeaId, edits: &[Edit]) -> Result<()> {
        let edits: Vec<Edit> = cleaned(edits);
        self.check_open(project, id)?;
        self.draft_fits(project, &edits)?;
        if self.idea_draft(project, id)?.edits == edits {
            return Ok(());
        }
        let transaction = self.db.transaction()?;
        drafts::add(&transaction, id, &edits)?;
        transaction.commit()?;
        Ok(())
    }

    fn draft_fits(&mut self, project: ProjectId, edits: &[Edit]) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        let (_, graph) = self.graph(project)?;
        idea::check_draft(edits, &graph).map_err(Error)?;
        self.would_apply(project, edits, Author::Planner)
    }

    pub fn check_open(&self, project: ProjectId, id: IdeaId) -> Result<()> {
        let state = match self.idea_summary(project, id)?.state {
            IdeaState::Open => return Ok(()),
            IdeaState::Planned => "planned",
            IdeaState::Closed => "closed",
        };
        Err(Error(format!(
            "idea {} is {state}. Open it again first",
            id.0
        )))
    }

    fn open_idea_question(
        &self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
    ) -> Result<Question> {
        let mut open = self.open_idea_questions(project, id)?.into_iter();
        let found = open.find(|one| one.id == question);
        found.ok_or_else(|| asking::not_open(question))
    }

    fn idea_messages(&self, id: IdeaId, only_unread: bool) -> Result<Vec<ChatMessage>> {
        let kept_back = architect::kept_back(Talk::Idea(id), "");
        let sql = format!(
            "SELECT * FROM idea_messages
             WHERE idea_id = ?1 AND NOT (?2 AND (delivered OR {kept_back})) ORDER BY id"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map(params![id.0, only_unread], read_message)?;
        let mut messages: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        self.name_answers(&mut messages, Source::Idea)?;
        Ok(messages)
    }

    fn add_to_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        message: &New<'_>,
    ) -> Result<ChatMessage> {
        self.check_open(project, id)?;
        let transaction = self.db.transaction()?;
        let message = add(&transaction, id, message)?;
        touch(&transaction, id)?;
        transaction.commit()?;
        Ok(message)
    }
}

/// Creates an idea without messages, which has its name from the first one.
pub(super) fn begin(
    db: &Connection,
    project: ProjectId,
    text: &str,
    images: &[Image],
) -> Result<IdeaId> {
    let mut title = idea::title(text);
    if title.is_empty() {
        title = images.first().map_or("", |image| &image.name).into();
    }
    db.execute(
        "INSERT INTO ideas (project_id, title, created_at, changed_at) VALUES (?1, ?2, ?3, ?3)",
        params![project.0, title, now()],
    )?;
    Ok(IdeaId(db.last_insert_rowid()))
}

/// Adds a message. One from the user to the agent wakes that after a failure.
pub(super) fn add(db: &Connection, id: IdeaId, message: &New<'_>) -> Result<ChatMessage> {
    let text = message.text.trim();
    if text.is_empty() && message.images.is_empty() {
        return Err(Error("the message is empty".into()));
    }
    let asks = (!message.asks.is_empty())
        .then(|| serde_json::to_string(message.asks).expect("questions are valid JSON"));
    let images = serde_json::to_string(message.images).expect("images are valid JSON");
    let sql = "INSERT INTO idea_messages
                   (idea_id, speaker, text, delivered, asks, closes, images, unfinished, created_at,
                       agent, revision, for_architect, with_architect)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) RETURNING *";
    let values = params![
        id.0,
        message.speaker.as_str(),
        text,
        message.is_known,
        asks,
        message.closes.map(|question| question.0),
        images,
        message.is_unfinished,
        now(),
        message.agent,
        message.revision,
        message.for_architect,
        message.with_architect
    ];
    let is_for_user = message.speaker == Speaker::Architect && message.closes.is_some();
    if (message.speaker == Speaker::User && !message.for_architect) || is_for_user {
        let sql = "UPDATE ideas SET problem = NULL, crashes = 0 WHERE id = ?1";
        db.execute(sql, [id.0])?;
    }
    Ok(db.query_row(sql, values, read_message)?)
}

/// Only messages in ideas have these columns.
fn read_message(row: &Row<'_>) -> rusqlite::Result<ChatMessage> {
    Ok(ChatMessage {
        agent: row.get("agent")?,
        revision: row.get("revision")?,
        ..planner::read_message(row)?
    })
}

pub(super) fn touch(db: &Connection, id: IdeaId) -> Result<()> {
    let sql = "UPDATE ideas SET changed_at = ?2 WHERE id = ?1";
    db.execute(sql, params![id.0, now()])?;
    Ok(())
}

fn check_found(count: usize, decision: DecisionId) -> Result<()> {
    match count {
        0 => Err(Error(format!("this idea has no decision {}", decision.0))),
        _ => Ok(()),
    }
}

fn read_summary(row: &Row<'_>) -> rusqlite::Result<IdeaSummary> {
    let was_planned = row.get("was_planned")?;
    Ok(IdeaSummary {
        id: IdeaId(row.get("id")?),
        title: row.get("title")?,
        state: match (row.get("is_open")?, was_planned) {
            (true, _) => IdeaState::Open,
            (false, true) => IdeaState::Planned,
            (false, false) => IdeaState::Closed,
        },
        was_planned,
        created_at: row.get("created_at")?,
        changed_at: row.get("changed_at")?,
        open_questions: row.get::<_, i64>("open_questions")? as usize,
        questions_with_architect: row.get::<_, i64>("questions_with_architect")? as usize,
        has_draft: row.get("has_draft")?,
        is_working: row.get("is_working")?,
        problem: row.get("problem")?,
        architect_since: row.get("architect_since")?,
        asked_since: row.get("asked_since")?,
        drafted_at: row.get("drafted_at")?,
        decisions: row.get::<_, i64>("decisions")? as usize,
    })
}

/// The same with all texts cleaned, also those that are deep inside.
pub(super) fn cleaned<T: serde::Serialize + serde::de::DeserializeOwned>(values: &[T]) -> Vec<T> {
    fn clean(value: &mut Value) {
        match value {
            Value::String(text) => *text = text::clean(text),
            Value::Array(values) => values.iter_mut().for_each(clean),
            Value::Object(fields) => fields.values_mut().for_each(clean),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(values).expect("what an agent sends is valid JSON");
    clean(&mut value);
    serde_json::from_value(value).expect("only texts have changed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::plan::Change;
    use choreographer_core::graph::Reference;
    use choreographer_core::image::ImageId;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, Store, ProjectId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        (temp, store, project)
    }

    fn task(key: &str, depends_on: Vec<Reference>) -> Edit {
        Edit::AddTask {
            key: key.into(),
            milestone: None,
            title: format!("Task {key}"),
            description: String::new(),
            depends_on,
        }
    }

    fn change(store: &mut Store, project: ProjectId, edits: &[Edit]) {
        let base = store.graph(project).unwrap().0;
        let change = Change {
            project,
            base,
            edits,
            reason: "x",
            author: Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
    }

    fn texts(messages: &[ChatMessage]) -> Vec<&str> {
        messages.iter().map(|one| one.text.as_str()).collect()
    }

    #[test]
    fn an_idea_says_since_when_its_oldest_question_and_its_draft_wait() {
        let (_temp, mut store, project) = setup();
        let id = store.start_idea(project, "x", &[]).unwrap();
        let which = [Part::new("Which one?", &["left", "right"])];
        let first = store.ask_in_idea(project, id, &which).unwrap().id;
        let second = store.ask_in_idea(project, id, &which).unwrap().id;
        for at in [100, 300] {
            let edits = [task("a", Vec::new())];
            store.set_idea_draft(project, id, &edits).unwrap();
            let sql = "UPDATE idea_drafts SET created_at = ?1
                       WHERE revision = (SELECT max(revision) FROM idea_drafts)";
            store.db.execute(sql, [at]).unwrap();
        }
        for (question, at) in [(first, 200), (second, 400)] {
            let sql = "UPDATE idea_messages SET created_at = ?2 WHERE id = ?1";
            store.db.execute(sql, [question, at]).unwrap();
        }
        let times = |store: &Store| {
            let idea = store.idea_summary(project, id).unwrap();
            (idea.asked_since, idea.drafted_at)
        };
        assert_eq!(times(&store), (Some(200), Some(300)));
        let dismiss = |store: &mut Store, question| {
            let question = QuestionId(question);
            store.dismiss_in_idea(project, id, question).unwrap();
        };
        dismiss(&mut store, first);
        assert_eq!(times(&store), (Some(400), Some(300)));
        dismiss(&mut store, second);
        store.set_idea_draft(project, id, &[]).unwrap();
        assert_eq!(times(&store), (None, None));
    }

    #[test]
    fn an_idea_counts_the_open_questions_that_the_architect_has() {
        let (_temp, mut store, project) = setup();
        let id = store.start_idea(project, "x", &[]).unwrap();
        let other = store.start_idea(project, "y", &[]).unwrap();
        let which = [Part::new("Which one?", &["left", "right"])];
        let mut ask = || QuestionId(store.ask_in_idea(project, id, &which).unwrap().id);
        let questions = [ask(), ask()];
        store.ask_in_idea(project, other, &which).unwrap();
        let counts = |store: &Store| {
            let ideas = store.ideas(project).unwrap().into_iter();
            let counts = ideas.map(|idea| (idea.open_questions, idea.questions_with_architect));
            counts.collect::<Vec<_>>()
        };
        for question in questions {
            let asked = AskedId::Idea(question);
            store.hand_over_question(project, asked, Some(id)).unwrap();
        }
        assert_eq!(counts(&store), [(2, 2), (1, 0)]);
        let handed = store.open_hand_overs(project).unwrap();
        store.leave_to_user(handed[0].id, "Ask").unwrap();
        assert_eq!(counts(&store), [(2, 1), (1, 0)]);
        store.dismiss_in_idea(project, id, questions[1]).unwrap();
        assert_eq!(counts(&store), [(1, 0), (1, 0)]);
    }

    #[test]
    fn an_idea_is_the_same_after_reopening() {
        let (temp, mut store, project) = setup();
        let image = store.add_image(project, "sketch.png", "a.png").unwrap();
        let images = [image];
        let id = store
            .start_idea(project, "\n Offline mode \nfor trains", &images)
            .unwrap();
        store
            .say_in_idea(project, id, "Let us \u{1b}[31msee", false)
            .unwrap();
        let which = [Part::new("Which \u{1b}[1mone?", &["left", "right"])];
        let first = QuestionId(store.ask_in_idea(project, id, &which).unwrap().id);
        let second = QuestionId(store.ask_in_idea(project, id, &which).unwrap().id);
        let answer = [Answer::option(2)];
        store
            .answer_idea(project, id, first, &answer, By::User)
            .unwrap();
        assert!(
            store
                .answer_idea(project, id, first, &answer, By::User)
                .is_err()
        );
        store
            .add_decision(project, id, "Right", Author::User, Some(first))
            .unwrap();
        let own = store
            .add_decision(project, id, "SQLite", Author::Planner, None)
            .unwrap();
        store
            .change_decision(project, id, own, "Files", Author::Planner)
            .unwrap();
        let draft = [
            task("b", vec![Reference::Key("a".into())]),
            task("a", vec![]),
        ];
        store.set_idea_draft(project, id, &draft).unwrap();
        let before = store.idea(project, id).unwrap();
        assert_eq!(before.summary.decisions, before.decisions.len());
        drop(store);

        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let idea = store.idea(project, id).unwrap();
        assert_eq!(idea, before);
        assert_eq!(idea.summary.title, "Offline mode");
        assert_eq!(idea.summary.open_questions, 1);
        assert_eq!(store.ideas(project).unwrap(), [idea.summary]);
        assert_eq!(idea.messages[0].images, images);
        assert_eq!(idea.messages[1].text, "Let us see");
        assert_eq!(idea.messages[4].closes, Some(first));
        assert_eq!(idea.questions[0].id, second);
        assert_eq!(idea.questions[0].parts[0].question, "Which one?");
        assert_eq!(idea.decisions[0].question, Some(first));
        assert_eq!(
            (idea.decisions[1].text.as_str(), idea.decisions[1].by),
            ("Files", Author::Planner)
        );
        assert_eq!(
            (&idea.draft.edits[..], idea.draft.misfit),
            (&draft[..], None)
        );
        assert!(store.graph(project).unwrap().1.tasks.is_empty());
        let files = store.forget_unused_images(project).unwrap();
        assert!(files.contains("a.png"), "the idea still needs it");
    }

    #[test]
    fn ideas_and_the_normal_chat_stay_apart() {
        let (_temp, mut store, project) = setup();
        let parts = [Part::new("Which one?", &[])];
        store.say(project, Speaker::User, "Hello").unwrap();
        store.ask_user(project, &parts).unwrap();
        let [one, two] = ["One", "Two"].map(|text| store.start_idea(project, text, &[]).unwrap());
        let ask = |store: &mut Store| store.ask_in_idea(project, one, &parts);
        let asked = [(); 3].map(|()| QuestionId(ask(&mut store).unwrap().id));
        let error = ask(&mut store).unwrap_err().0;
        assert!(error.contains("withdraw_question"), "{error}");

        assert_eq!(store.chat(project, 9).unwrap().len(), 2);
        assert_eq!(texts(&store.unread(project).unwrap()), ["Hello"]);
        assert_eq!(store.open_questions(project).unwrap().len(), 1);
        let other = store.idea(project, two).unwrap();
        assert_eq!(texts(&other.messages), ["Two"]);
        assert!(other.questions.is_empty());
        assert!(store.dismiss_in_idea(project, two, asked[0]).is_err());

        // Only what the agent does not know waits for its next turn.
        store.set_idea_delivered(project, one, asked[2].0).unwrap();
        store.withdraw_in_idea(project, one, asked[0]).unwrap();
        assert!(store.unread_of_idea(project, one).unwrap().is_empty());
        store.dismiss_in_idea(project, one, asked[1]).unwrap();
        let unread = store.unread_of_idea(project, one).unwrap();
        assert!(unread[0].text.contains("dismissed"), "{unread:?}");
        assert_eq!(unread.len(), 1);
        assert_eq!(texts(&store.unread_of_idea(project, two).unwrap()), ["Two"]);
    }

    #[test]
    fn a_draft_only_adds_what_fits_the_newest_graph() {
        let (_temp, mut store, project) = setup();
        change(&mut store, project, &[task("old", vec![])]);
        let old = store.graph(project).unwrap().1.tasks[0].id.0;
        let id = store.start_idea(project, "Idea", &[]).unwrap();
        // The new task would get this number.
        let unknown = [task("new", vec![Reference::Id(old + 1)])];
        let error = store.set_idea_draft(project, id, &unknown).unwrap_err().0;
        assert!(error.contains("\"new\" depends on task 2"), "{error}");
        let remove = Edit::RemoveTask {
            task: Reference::Id(old),
        };
        let error = store
            .set_idea_draft(project, id, std::slice::from_ref(&remove))
            .unwrap_err()
            .0;
        assert!(error.contains("only add"), "{error}");
        let circle = [task("new", vec![Reference::Key("new".into())])];
        assert!(store.set_idea_draft(project, id, &circle).is_err());
        assert!(store.idea_draft(project, id).unwrap().edits.is_empty());

        let draft = [task("new", vec![Reference::Id(old)])];
        store.set_idea_draft(project, id, &draft).unwrap();
        assert_eq!(store.idea_draft(project, id).unwrap().misfit, None);
        change(&mut store, project, &[remove]);
        let read = store.idea_draft(project, id).unwrap();
        assert_eq!(read.edits, draft);
        assert!(read.misfit.unwrap().contains("depends on task 1"));
    }

    #[test]
    fn an_idea_of_another_project_is_refused() {
        let (_temp, mut store, project) = setup();
        let id = store.start_idea(project, "Idea", &[]).unwrap();
        let parts = [Part::new("Which one?", &[])];
        let question = QuestionId(store.ask_in_idea(project, id, &parts).unwrap().id);
        let decision = store
            .add_decision(project, id, "x", Author::User, None)
            .unwrap();
        let before = store.idea(project, id).unwrap();
        let other = store.project_at(Path::new("/other")).unwrap().id;
        assert!(store.ideas(other).unwrap().is_empty());
        let answer = [Answer::own("x")];
        for result in [
            store.idea(other, id).map(drop),
            store.tell_idea(other, id, "x", &[]).map(drop),
            store.say_in_idea(other, id, "x", false).map(drop),
            store.unread_of_idea(other, id).map(drop),
            store.set_idea_delivered(other, id, 9),
            store.ask_in_idea(other, id, &parts).map(drop),
            store
                .answer_idea(other, id, question, &answer, By::User)
                .map(drop),
            store.dismiss_in_idea(other, id, question).map(drop),
            store.withdraw_in_idea(other, id, question).map(drop),
            store
                .add_decision(other, id, "x", Author::User, None)
                .map(drop),
            store.change_decision(other, id, decision, "y", Author::User),
            store.remove_decision(other, id, decision),
            store.set_idea_draft(other, id, &[]),
            store.close_idea(other, id),
            store.reopen_idea(other, id),
        ] {
            let error = result.unwrap_err().0;
            assert!(error.contains("no idea 1 in this project"), "{error}");
        }
        assert_eq!(store.idea(project, id).unwrap(), before);
    }

    #[test]
    fn only_an_open_idea_changes_and_a_planned_one_stays_planned() {
        let (_temp, mut store, project) = setup();
        let image = Image {
            id: ImageId(1),
            name: "sketch.png".into(),
            file: "a.png".into(),
        };
        let id = store.start_idea(project, "", &[image]).unwrap();
        let state = |store: &Store| store.idea_summary(project, id).unwrap().state;
        assert_eq!(store.idea_summary(project, id).unwrap().title, "sketch.png");
        store.close_idea(project, id).unwrap();
        assert_eq!(state(&store), IdeaState::Closed);
        let error = store.tell_idea(project, id, "x", &[]).unwrap_err().0;
        assert!(error.contains("closed. Open it again"), "{error}");
        assert!(store.set_idea_draft(project, id, &[]).is_err());
        store.reopen_idea(project, id).unwrap();
        store.tell_idea(project, id, "x", &[]).unwrap();

        let sql = "UPDATE ideas SET is_open = 0, was_planned = 1";
        store.db.execute(sql, []).unwrap();
        store.close_idea(project, id).unwrap();
        assert_eq!(state(&store), IdeaState::Planned);
        assert!(store.tell_idea(project, id, "x", &[]).is_err());
        store.reopen_idea(project, id).unwrap();
        assert_eq!(state(&store), IdeaState::Open);
        store.close_idea(project, id).unwrap();
        assert_eq!(state(&store), IdeaState::Planned);
    }
}
