//! Who settled each question, each approach and each review of finished work, when and why. The functions that settle something
//! write this in their own transaction. The user reads the decisions of connected agents in a list.

use super::{Store, StoredAssignment, asking, handed_over, idea, now, question};
use crate::{Error, Result, text};
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::{AssignmentId, Member, group_title};
use choreographer_core::graph::TaskId;
use choreographer_core::idea::{Decision, IdeaId};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::{self as asked, Answer, Part, QuestionId};
use choreographer_core::settled::{
    Answered, Settled, SettledBy, SettledId, SettledPage, SettledRead, Subject, Work,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// How many decisions are read at once.
const PORTION: usize = 50;

/// Who settles something now.
#[derive(Debug, Clone, Copy)]
pub enum By<'a> {
    User,
    Planner,
    /// The user left it to the architect, which gave this reason. It must not be empty.
    Architect {
        reason: &'a str,
    },
    /// An agent that the user connected, with the name that its program gives, and why it decides
    /// like this. The reason must not be empty.
    Connected {
        name: &'a str,
        reason: &'a str,
    },
}

/// What a decision was about, with the ID of its row.
#[derive(Debug, Clone, Copy)]
pub(super) enum Source {
    Worker(i64),
    Approach(i64),
    Planner(i64),
    Idea(i64),
    Review(i64),
}

impl Source {
    pub(super) fn column(self) -> (&'static str, i64) {
        match self {
            Self::Worker(id) => ("worker_question", id),
            Self::Approach(id) => ("approach", id),
            Self::Planner(id) => ("planner_question", id),
            Self::Idea(id) => ("idea_question", id),
            Self::Review(id) => ("review", id),
        }
    }
}

/// A decision that can be recorded. What a connected agent or the architect wrote is clean.
pub(super) struct Settling {
    pub(super) by: SettledBy,
    pub(super) answers: Vec<Answer>,
    reason: String,
}

impl Settling {
    pub(super) fn new(by: By<'_>, answers: &[Answer]) -> Result<Self> {
        let answers = answers.to_vec();
        let reason = match by {
            By::User | By::Planner => {
                let by = match by {
                    By::Planner => SettledBy::Planner,
                    _ => SettledBy::User,
                };
                return Ok(Self {
                    by,
                    answers,
                    reason: String::new(),
                });
            }
            By::Architect { reason } | By::Connected { reason, .. } => text::clean(reason),
        };
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(Error("the reason is empty. Nothing was sent".into()));
        }
        Ok(Self {
            by: match by {
                By::Connected { name, .. } => SettledBy::Connected {
                    name: text::label(name),
                },
                _ => SettledBy::Architect {
                    reason: reason.into(),
                },
            },
            answers: idea::cleaned(&answers),
            reason: reason.into(),
        })
    }

    /// A text that belongs to the decision, cleaned if the user or the planner did not write it.
    pub(super) fn clean(&self, written: &str) -> String {
        match self.by {
            SettledBy::Connected { .. } | SettledBy::Architect { .. } => {
                text::clean(written).trim().into()
            }
            SettledBy::User | SettledBy::Planner => written.trim().into(),
        }
    }

    /// Who says the answer in a conversation.
    pub(super) fn speaker(&self) -> Speaker {
        match self.by {
            SettledBy::User => Speaker::User,
            SettledBy::Planner => Speaker::Planner,
            SettledBy::Architect { .. } => Speaker::Architect,
            SettledBy::Connected { .. } => Speaker::Mcp,
        }
    }

    /// Call it in the transaction of the decision. Fails if this was settled before. If the architect
    /// had it, that ends.
    pub(super) fn record(
        &self,
        transaction: &Connection,
        project: ProjectId,
        source: Source,
    ) -> Result<()> {
        let (column, id) = source.column();
        let (by, agent) = match &self.by {
            SettledBy::User => ("user", None),
            SettledBy::Planner => ("planner", None),
            SettledBy::Architect { .. } => ("architect", None),
            SettledBy::Connected { name } => ("connected", Some(name)),
        };
        let chosen = serde_json::to_string(&self.answers).expect("answers are valid JSON");
        let sql = format!(
            "INSERT INTO settled (project_id, {column}, decided_by, agent, reason, chosen, settled_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        );
        let values = params![project.0, id, by, agent, self.reason, chosen, now()];
        transaction.execute(&sql, values)?;
        handed_over::settled(transaction, source, &self.by)
    }
}

/// Reads who decided from a row that was joined with `settled`. Nothing if that is not known. The
/// row needs the reason if the architect can have decided it, which it can only for questions.
pub(super) fn read_by(row: &Row<'_>) -> rusqlite::Result<Option<SettledBy>> {
    let by: Option<String> = row.get("decided_by")?;
    Ok(match by.as_deref() {
        None => None,
        Some("user") => Some(SettledBy::User),
        Some("planner") => Some(SettledBy::Planner),
        Some("architect") => Some(SettledBy::Architect {
            reason: row.get("reason")?,
        }),
        Some(_) => Some(SettledBy::Connected {
            name: row.get("agent")?,
        }),
    })
}

impl Store {
    /// Who answered a question of the planner. Nothing if it was not answered, or if that is not
    /// known. The same for the next one.
    pub fn who_answered_planner(&self, question: QuestionId) -> Result<Option<SettledBy>> {
        self.who_settled(Source::Planner(question.0))
    }

    pub fn who_answered_idea(&self, question: QuestionId) -> Result<Option<SettledBy>> {
        self.who_settled(Source::Idea(question.0))
    }

    /// Who settled this, and with which answers. Nothing if nobody did, or if that is not known.
    pub fn settled_with(&self, asked: AskedId) -> Result<Option<(SettledBy, Vec<Answer>)>> {
        let source = match asked {
            AskedId::Worker(id) => Source::Worker(id.0),
            AskedId::Planner(id) => Source::Planner(id.0),
            AskedId::Idea(id) => Source::Idea(id.0),
            AskedId::Approach {
                assignment,
                version,
            } => {
                let sql = "SELECT id FROM approaches WHERE assignment_id = ?1 AND version = ?2";
                let values = params![assignment.0, version];
                let id = self.db.query_row(sql, values, |row| row.get(0));
                match id.optional()? {
                    Some(id) => Source::Approach(id),
                    None => return Ok(None),
                }
            }
        };
        let (column, id) = source.column();
        let sql =
            format!("SELECT decided_by, agent, reason, chosen FROM settled WHERE {column} = ?1");
        let found = self.db.query_row(&sql, [id], |row| {
            let chosen: String = row.get("chosen")?;
            let answers = serde_json::from_str(&chosen).unwrap_or_default();
            Ok(read_by(row)?.map(|by| (by, answers)))
        });
        Ok(found.optional()?.flatten())
    }

    /// The connected agent or the architect whose answer a decision of an idea follows from. Then
    /// neither the user nor the agent of the idea has decided.
    pub fn other_decider(&self, decision: &Decision) -> Result<Option<SettledBy>> {
        let Some(question) = decision.question else {
            return Ok(None);
        };
        let by = self.who_answered_idea(question)?;
        Ok(by.filter(|by| {
            matches!(
                by,
                SettledBy::Connected { .. } | SettledBy::Architect { .. }
            )
        }))
    }

    fn who_settled(&self, source: Source) -> Result<Option<SettledBy>> {
        let (column, id) = source.column();
        let sql = format!("SELECT decided_by, agent, reason FROM settled WHERE {column} = ?1");
        let found = self.db.query_row(&sql, [id], read_by).optional()?;
        Ok(found.flatten())
    }

    /// Adds who answered to the messages that close a question. `source` says whose these are.
    pub(super) fn name_answers(
        &self,
        messages: &mut [ChatMessage],
        source: impl Fn(i64) -> Source,
    ) -> Result<()> {
        for message in messages {
            // An event closes a question without an answer.
            if let Some(asked) = message.closes.filter(|_| message.speaker != Speaker::Event) {
                message.settled_by = self.who_settled(source(asked.0))?;
            }
        }
        Ok(())
    }

    /// Adds the questions that connected agents or the architect answered.
    pub(super) fn read_answered(&self, work: &mut StoredAssignment) -> Result<()> {
        let sql = "SELECT q.parts, q.question, q.options, q.answer,
                       s.decided_by, s.agent, s.reason, s.settled_at
                   FROM questions q JOIN settled s ON s.worker_question = q.id
                   WHERE q.assignment_id = ?1 AND s.decided_by IN ('connected', 'architect')
                   ORDER BY s.id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([work.shown.id.0], |row| {
            Ok(Answered {
                by: read_by(row)?.expect("every row says who decided"),
                at: row.get("settled_at")?,
                question: asked::short(&question::parts(row)?),
                answer: row.get("answer")?,
                reason: row.get("reason")?,
            })
        })?;
        work.shown.answered = rows.collect::<rusqlite::Result<_>>()?;
        Ok(())
    }

    /// The newest decisions of connected agents, or those before `before`.
    pub fn settled_by_connected(
        &self,
        project: ProjectId,
        before: Option<SettledId>,
    ) -> Result<SettledPage> {
        let sql = "SELECT * FROM settled
                   WHERE project_id = ?1 AND decided_by = 'connected' AND id < ?2
                   ORDER BY id DESC LIMIT ?3";
        let before = before.map_or(i64::MAX, |id| id.0);
        let mut query = self.db.prepare(sql)?;
        let mut rows = query.query(params![project.0, before, PORTION as i64 + 1])?;
        let mut page = SettledPage {
            unread: self.unread_settled(project)?,
            ..SettledPage::default()
        };
        while let Some(row) = rows.next()? {
            if page.entries.len() == PORTION {
                page.has_more = true;
                break;
            }
            let (subject, parts) = self.subject(read_source(row)?)?;
            let chosen: String = row.get("chosen")?;
            page.entries.push(Settled {
                id: SettledId(row.get("id")?),
                by: read_by(row)?.expect("every row says who decided"),
                at: row.get("settled_at")?,
                subject,
                parts,
                answers: serde_json::from_str(&chosen).unwrap_or_default(),
                reason: row.get("reason")?,
                is_read: row.get("is_read")?,
            });
        }
        Ok(page)
    }

    /// How many decisions of connected agents the user has not read.
    pub fn unread_settled(&self, project: ProjectId) -> Result<usize> {
        let sql = "SELECT count(*) FROM settled
                   WHERE project_id = ?1 AND decided_by = 'connected' AND NOT is_read";
        let count: i64 = self.db.query_row(sql, [project.0], |row| row.get(0))?;
        Ok(count as usize)
    }

    /// Notes what the user has read. It stays in the list.
    pub fn mark_settled_read(&mut self, project: ProjectId, read: SettledRead) -> Result<()> {
        let (first, last) = match read {
            SettledRead::One(id) => (id.0, id.0),
            SettledRead::UpTo(id) => (0, id.0),
        };
        let sql = "UPDATE settled SET is_read = 1
                   WHERE project_id = ?1 AND decided_by = 'connected' AND id BETWEEN ?2 AND ?3";
        if self.db.execute(sql, [project.0, first, last])? == 0 {
            return Err(Error(format!(
                "this project has no decision {last} of a connected agent"
            )));
        }
        Ok(())
    }

    /// What a decision was about, and what was asked.
    fn subject(&self, source: Source) -> Result<(Subject, Vec<Part>)> {
        Ok(match source {
            Source::Worker(id) => {
                let sql = "SELECT assignment_id, parts, question, options FROM questions
                           WHERE id = ?1";
                let (work, parts) = self.db.query_row(sql, [id], |row| {
                    Ok((AssignmentId(row.get(0)?), question::parts(row)?))
                })?;
                let subject = Subject::WorkerQuestion {
                    work: self.settled_work(work)?,
                    question: QuestionId(id),
                };
                (subject, parts)
            }
            Source::Approach(id) => {
                let sql = "SELECT assignment_id, version, state = 'approved', comment, parts
                           FROM approaches WHERE id = ?1";
                let (work, version, is_approved, comment, parts) =
                    self.db.query_row(sql, [id], |row| {
                        let parts: String = row.get(4)?;
                        let work = AssignmentId(row.get(0)?);
                        Ok((work, row.get(1)?, row.get(2)?, row.get(3)?, parts))
                    })?;
                let subject = Subject::Approach {
                    work: self.settled_work(work)?,
                    version,
                    is_approved,
                    comment,
                };
                (subject, asking::parse(&parts))
            }
            Source::Planner(id) => {
                let question = QuestionId(id);
                (Subject::PlannerQuestion { question }, self.asked(question)?)
            }
            Source::Idea(id) => {
                let sql = "SELECT i.id, i.title, m.asks FROM idea_messages m
                           JOIN ideas i ON i.id = m.idea_id WHERE m.id = ?1";
                self.db.query_row(sql, [id], |row| {
                    let subject = Subject::IdeaQuestion {
                        idea: IdeaId(row.get(0)?),
                        title: row.get(1)?,
                        question: QuestionId(id),
                    };
                    Ok((subject, asking::parse(&row.get::<_, String>(2)?)))
                })?
            }
            Source::Review(id) => {
                let sql = "SELECT assignment_id, work_commit, approved, comment FROM reviews
                           WHERE id = ?1";
                let (work, commit, is_approved, changes) = self.db.query_row(sql, [id], |row| {
                    let work = AssignmentId(row.get(0)?);
                    Ok((work, row.get(1)?, row.get(2)?, row.get(3)?))
                })?;
                let subject = Subject::FinishedWork {
                    work: self.settled_work(work)?,
                    commit,
                    is_approved,
                    changes,
                };
                (subject, Vec::new())
            }
        })
    }

    /// The tasks come from the work itself, because `tasks` only knows the newest attempt.
    pub(crate) fn settled_work(&self, assignment: AssignmentId) -> Result<Work> {
        let sql = "SELECT for_task, members FROM assignments WHERE id = ?1";
        let (task, members) = self.db.query_row(sql, [assignment.0], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, String>(1)?))
        })?;
        let members: Vec<Member> = serde_json::from_str(&members).unwrap_or_default();
        let members = members.iter().map(|member| member.task);
        let tasks: Vec<_> = task.map(TaskId).into_iter().chain(members).collect();
        let mut query = self
            .db
            .prepare_cached("SELECT title FROM tasks WHERE id = ?1")?;
        let titles = tasks
            .iter()
            .map(|task| query.query_row([task.0], |row| row.get(0)));
        let titles: Vec<String> = titles.collect::<rusqlite::Result<_>>()?;
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        Ok(Work {
            assignment,
            title: group_title(&titles),
            tasks,
        })
    }
}

fn read_source(row: &Row<'_>) -> rusqlite::Result<Source> {
    let kinds: [fn(i64) -> Source; 5] = [
        Source::Worker,
        Source::Approach,
        Source::Planner,
        Source::Idea,
        Source::Review,
    ];
    for kind in kinds {
        if let Some(id) = row.get(kind(0).column().0)? {
            return Ok(kind(id));
        }
    }
    unreachable!("the schema wants one of them")
}

#[cfg(test)]
mod tests;
