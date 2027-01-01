//! Everything that was asked in a project, open or settled, from the tables of all origins.

use super::settled::read_by;
use super::{Store, asking, question};
use crate::Result;
use choreographer_core::approach::ApproachState;
use choreographer_core::asked::{AskedId, AskedState, Origin, StateFilter};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Respondent};
use choreographer_core::graph::TaskId;
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::Speaker;
use choreographer_core::question::{Part, Pointer, QuestionId};
use choreographer_core::recommended::Recommendation;
use choreographer_core::settled::{SettledBy, Work};
use rusqlite::{Row, params};

/// Which questions and approaches are wanted.
#[derive(Debug, Clone, Copy, Default)]
pub struct AskedFilter {
    pub task: Option<TaskId>,
    pub origin: Option<Origin>,
    pub state: StateFilter,
}

/// A question, or a version of an approach with its questions.
#[derive(Debug)]
pub struct Asked {
    pub id: AskedId,
    pub state: AskedState,
    pub about: About,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The text of an approach. Empty for a question.
    pub text: String,
    pub parts: Vec<Part>,
    pub waits_for: Respondent,
    /// What the planner would answer, if it passed the question on, and the options it means.
    pub recommendation: Option<String>,
    pub recommended: Vec<Pointer>,
    /// What connected agents recommend.
    pub from_connected: Vec<Recommendation>,
    /// The answers in words. Empty if there are none.
    pub answer: String,
    /// What has to be different in an approach.
    pub comment: String,
    /// Nothing if it is not settled, or if that is not known.
    pub settled_at: Option<i64>,
    /// The same.
    pub by: Option<SettledBy>,
    pub reason: String,
}

#[derive(Debug)]
pub enum About {
    /// Of a question of the planner, which belongs to no work.
    Nothing,
    Work(Work),
    Idea {
        id: IdeaId,
        title: String,
    },
}

impl Store {
    /// What was asked in a project, the newest first.
    pub fn asked_in(&self, project: ProjectId, wanted: AskedFilter) -> Result<Vec<Asked>> {
        let origins = [
            Origin::Worker,
            Origin::Planner,
            Origin::Idea,
            Origin::Approach,
        ];
        let only_open = wanted.state == StateFilter::default();
        let mut found = Vec::new();
        for origin in origins {
            if wanted.origin.is_some_and(|only| only != origin) {
                continue;
            }
            found.extend(match origin {
                Origin::Worker => self.asked_by_workers(project, only_open)?,
                Origin::Planner => self.asked_by_planner(project, only_open)?,
                Origin::Idea => self.asked_in_ideas(project, only_open)?,
                Origin::Approach => self.shown_approaches(project, only_open)?,
            });
        }
        found.retain(|asked| {
            let is_about =
                |task| matches!(&asked.about, About::Work(work) if work.tasks.contains(&task));
            wanted.state.has(asked.state) && wanted.task.is_none_or(is_about)
        });
        for asked in &mut found {
            asked.from_connected = self.recommendations(asked.id)?;
        }
        found.sort_by_key(|asked| std::cmp::Reverse((asked.at, asked.id)));
        Ok(found)
    }

    /// What this identifier names in the project.
    pub fn asked_as(&self, project: ProjectId, id: AskedId) -> Result<Option<Asked>> {
        let wanted = AskedFilter {
            origin: Some(id.origin()),
            state: StateFilter::All,
            task: None,
        };
        let mut found = self.asked_in(project, wanted)?.into_iter();
        Ok(found.find(|asked| asked.id == id))
    }

    fn asked_by_workers(&self, project: ProjectId, only_open: bool) -> Result<Vec<Asked>> {
        let sql = "SELECT q.*, q.asked_at AS at, s.decided_by, s.agent, s.reason, s.settled_at
                   FROM questions q JOIN assignments a ON a.id = q.assignment_id
                   LEFT JOIN settled s ON s.worker_question = q.id
                   WHERE a.project_id = ?1 AND NOT (?2 AND q.answer IS NOT NULL)";
        self.read_asked(sql, project, only_open, |row| {
            let answer: Option<String> = row.get("answer")?;
            let state = match answer.as_deref() {
                None => AskedState::Open,
                // Only work that was cancelled leaves an empty one.
                Some("") => AskedState::Closed,
                Some(_) => AskedState::Answered,
            };
            let waits_for: String = row.get("waits_for")?;
            let recommended: String = row.get("recommended")?;
            let id = AskedId::Worker(QuestionId(row.get("id")?));
            Ok(Asked {
                waits_for: Respondent::parse(&waits_for)
                    .expect("the schema only allows known respondents"),
                recommendation: row.get("recommendation")?,
                recommended: serde_json::from_str(&recommended).unwrap_or_default(),
                answer: answer.unwrap_or_default(),
                about: self.about_work(row)?,
                ..read(row, id, state, question::parts(row)?)?
            })
        })
    }

    fn asked_by_planner(&self, project: ProjectId, only_open: bool) -> Result<Vec<Asked>> {
        let sql = "SELECT q.id, q.asks, q.created_at AS at, c.speaker, c.text,
                       c.created_at AS closed_at, s.decided_by, s.agent, s.reason, s.settled_at
                   FROM messages q LEFT JOIN messages c ON c.closes = q.id
                   LEFT JOIN settled s ON s.planner_question = q.id
                   WHERE q.project_id = ?1 AND q.asks IS NOT NULL AND NOT (?2 AND c.id IS NOT NULL)";
        self.read_asked(sql, project, only_open, |row| {
            read_message(row, AskedId::Planner(QuestionId(row.get("id")?)))
        })
    }

    fn asked_in_ideas(&self, project: ProjectId, only_open: bool) -> Result<Vec<Asked>> {
        let sql = "SELECT q.id, q.asks, q.created_at AS at, c.speaker, c.text,
                       c.created_at AS closed_at, s.decided_by, s.agent, s.reason, s.settled_at,
                       i.id AS idea, i.title, i.is_open
                   FROM idea_messages q JOIN ideas i ON i.id = q.idea_id
                   LEFT JOIN idea_messages c ON c.closes = q.id
                   LEFT JOIN settled s ON s.idea_question = q.id
                   WHERE i.project_id = ?1 AND q.asks IS NOT NULL AND NOT (?2 AND c.id IS NOT NULL)";
        self.read_asked(sql, project, only_open, |row| {
            let mut asked = read_message(row, AskedId::Idea(QuestionId(row.get("id")?)))?;
            // It can be answered again when the user opens the idea again.
            if asked.state == AskedState::Open && !row.get::<_, bool>("is_open")? {
                asked.state = AskedState::Closed;
            }
            asked.about = About::Idea {
                id: IdeaId(row.get("idea")?),
                title: row.get("title")?,
            };
            Ok(asked)
        })
    }

    fn shown_approaches(&self, project: ProjectId, only_open: bool) -> Result<Vec<Asked>> {
        let sql = "SELECT p.*, p.created_at AS at, a.state AS work_state, s.decided_by, s.agent,
                       s.reason, coalesce(s.settled_at, p.decided_at) AS settled_at
                   FROM approaches p JOIN assignments a ON a.id = p.assignment_id
                   LEFT JOIN settled s ON s.approach = p.id
                   WHERE a.project_id = ?1 AND NOT (?2 AND p.state <> 'waiting')";
        self.read_asked(sql, project, only_open, |row| {
            let state: String = row.get("state")?;
            let work_state: String = row.get("work_state")?;
            let state = match ApproachState::parse(&state)
                .expect("the schema only allows known states")
            {
                ApproachState::Approved => AskedState::Approved,
                ApproachState::Commented => AskedState::Commented,
                ApproachState::Waiting if work_state == AssignmentState::NeedsInput.as_str() => {
                    AskedState::Open
                }
                ApproachState::Waiting => AskedState::Closed,
            };
            let id = AskedId::Approach {
                assignment: AssignmentId(row.get("assignment_id")?),
                version: row.get("version")?,
            };
            let parts = asking::parse(&row.get::<_, String>("parts")?);
            Ok(Asked {
                text: row.get("text")?,
                answer: row.get("answers")?,
                comment: row.get("comment")?,
                about: self.about_work(row)?,
                ..read(row, id, state, parts)?
            })
        })
    }

    fn read_asked(
        &self,
        sql: &str,
        project: ProjectId,
        only_open: bool,
        read: impl Fn(&Row<'_>) -> Result<Asked>,
    ) -> Result<Vec<Asked>> {
        let mut query = self.db.prepare(sql)?;
        let mut rows = query.query(params![project.0, only_open])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            found.push(read(row)?);
        }
        Ok(found)
    }

    fn about_work(&self, row: &Row<'_>) -> Result<About> {
        let id = AssignmentId(row.get("assignment_id")?);
        Ok(About::Work(self.settled_work(id)?))
    }
}

/// What the rows of all origins have.
fn read(row: &Row<'_>, id: AskedId, state: AskedState, parts: Vec<Part>) -> Result<Asked> {
    Ok(Asked {
        id,
        state,
        about: About::Nothing,
        at: row.get("at")?,
        text: String::new(),
        parts,
        waits_for: Respondent::User,
        recommendation: None,
        recommended: Vec::new(),
        from_connected: Vec::new(),
        answer: String::new(),
        comment: String::new(),
        settled_at: row.get("settled_at")?,
        by: read_by(row)?,
        reason: row.get::<_, Option<String>>("reason")?.unwrap_or_default(),
    })
}

/// A question in a conversation, with the message that closed it.
fn read_message(row: &Row<'_>, id: AskedId) -> Result<Asked> {
    let speaker: Option<String> = row.get("speaker")?;
    let text: Option<String> = row.get("text")?;
    let text = text.unwrap_or_default();
    let state = match speaker.as_deref() {
        None => AskedState::Open,
        Some(speaker) if speaker == Speaker::Event.as_str() => asking::closing(&text),
        Some(_) => AskedState::Answered,
    };
    let parts = asking::parse(&row.get::<_, String>("asks")?);
    Ok(Asked {
        settled_at: row.get("closed_at")?,
        answer: match state {
            AskedState::Answered => text,
            _ => String::new(),
        },
        ..read(row, id, state, parts)?
    })
}
