//! The questions to the architect, its answers and its sessions. `architect.sql` has the table.
//!
//! An answer, or the reason why there is none, is a message that the asking agent has not read. So
//! it starts the next turn of that agent, also after a crash.

use super::idea::{self, New};
use super::{Owner, RunId, Store, Talk, now, planner};
use crate::{Error, Result, text};
use choreographer_core::assignment::RunEnd;
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use rusqlite::{OptionalExtension, Row, Transaction, params};

/// A question that waits for the architect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waiting {
    /// The ID of its message.
    pub question: i64,
    /// Milliseconds since the Unix epoch.
    pub since: i64,
}

/// What the architect said, or the sentence that says why it said nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advice {
    Given(String),
    None(String),
}

impl Store {
    /// Adds a question, which then waits for the architect. The caller has made sure that no other
    /// one does.
    pub fn ask_architect(
        &mut self,
        project: ProjectId,
        talk: Talk,
        question: &str,
    ) -> Result<ChatMessage> {
        if let Talk::Idea(id) = talk {
            self.check_open(project, id)?;
        }
        let transaction = self.db.transaction()?;
        let message = add(
            &transaction,
            project,
            talk,
            Speaker::Planner,
            question,
            true,
        )?;
        transaction.execute(
            "INSERT INTO architects (project_id, idea_id, question, asked_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (project_id, coalesce(idea_id, 0))
                 DO UPDATE SET question = excluded.question, asked_at = excluded.asked_at",
            params![project.0, idea_of(talk), message.id, message.at],
        )?;
        transaction.commit()?;
        Ok(message)
    }

    /// How often the agent asked since the user last wrote or answered in the conversation.
    pub fn asked_in_a_row(&self, talk: Talk) -> Result<usize> {
        let (table, key, id) = messages(talk);
        let sql = format!(
            "SELECT count(*) FROM {table}
             WHERE {key} = ?1 AND speaker = 'planner' AND for_architect
                 AND id > (SELECT coalesce(max(id), 0) FROM {table}
                     WHERE {key} = ?1 AND speaker = 'user')"
        );
        let count: i64 = self.db.query_row(&sql, [id], |row| row.get(0))?;
        Ok(count as usize)
    }

    /// The question of a conversation that the architect has not answered yet.
    pub fn waits_for_architect(&self, talk: Talk) -> Result<Option<Waiting>> {
        let (table, key, id) = planner::place(Owner::Architect(talk));
        let sql = format!(
            "SELECT question, asked_at FROM {table} WHERE {key} = ?1 AND question IS NOT NULL"
        );
        let read = |row: &Row<'_>| {
            Ok(Waiting {
                question: row.get(0)?,
                since: row.get(1)?,
            })
        };
        Ok(self.db.query_row(&sql, [id], read).optional()?)
    }

    /// The conversations of a project whose question waits, the oldest question first.
    pub fn all_waiting_for_architect(&self, project: ProjectId) -> Result<Vec<Talk>> {
        let sql = "SELECT idea_id FROM architects
                   WHERE project_id = ?1 AND question IS NOT NULL ORDER BY asked_at, id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| {
            let idea: Option<i64> = row.get(0)?;
            Ok(idea.map_or(Talk::Planner(project), |id| Talk::Idea(IdeaId(id))))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The text of a message in a conversation.
    pub fn text_in(&self, talk: Talk, message: i64) -> Result<String> {
        let (table, key, id) = messages(talk);
        let sql = format!("SELECT text FROM {table} WHERE {key} = ?1 AND id = ?2");
        Ok(self.db.query_row(&sql, [id, message], |row| row.get(0))?)
    }

    /// Earlier questions to the architect with their answers, the newest first.
    pub fn earlier_advice(&self, talk: Talk, most: usize) -> Result<Vec<(String, String)>> {
        let (table, key, id) = messages(talk);
        // A question without an answer is followed by another one or by nothing.
        let sql = format!(
            "SELECT q.text, a.text FROM {table} a JOIN {table} q ON q.id = (
                 SELECT max(id) FROM {table} WHERE {key} = ?1 AND for_architect AND id < a.id)
             WHERE a.{key} = ?1 AND a.speaker = 'architect' ORDER BY a.id DESC LIMIT ?2"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map(params![id, most as i64], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The session of the architect in a conversation, and its size if that is known.
    pub fn architect_session(&self, talk: Talk) -> Result<(Option<String>, Option<u64>)> {
        let (table, key, id) = planner::place(Owner::Architect(talk));
        let sql = format!("SELECT session, context FROM {table} WHERE {key} = ?1");
        Ok(self.db.query_row(&sql, [id], |row| {
            let size: Option<i64> = row.get(1)?;
            Ok((row.get(0)?, size.map(|size| size as u64)))
        })?)
    }

    /// Starts a run of the architect. A new session begins with it, unless the old one goes on.
    pub fn start_architect_run(
        &mut self,
        project: ProjectId,
        talk: Talk,
        goes_on: bool,
    ) -> Result<RunId> {
        let transaction = self.db.transaction()?;
        if !goes_on {
            forget_session(&transaction, talk)?;
        }
        let sql = "INSERT INTO runs (planner_of, idea_id, started_at, is_architect)
                   VALUES (?1, ?2, ?3, 1)";
        transaction.execute(sql, params![project.0, idea_of(talk), now()])?;
        let run = RunId(transaction.last_insert_rowid());
        transaction.commit()?;
        Ok(run)
    }

    /// Ends a run of the architect, whose session has this size now. After a failure, the next
    /// question starts a new session, because the old one can be the reason.
    pub fn end_architect_run(
        &mut self,
        run: RunId,
        talk: Talk,
        end: &RunEnd,
        size: Option<u64>,
        cost_usd: Option<f64>,
    ) -> Result<()> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), format!("{end:?}"), cost_usd],
        )?;
        match end {
            RunEnd::Failed(_) | RunEnd::Crashed => forget_session(&transaction, talk)?,
            RunEnd::Incomplete => {
                let (table, key, id) = planner::place(Owner::Architect(talk));
                let sql = format!("UPDATE {table} SET context = ?2 WHERE {key} = ?1");
                transaction.execute(&sql, params![id, size.map(|size| size as i64)])?;
            }
            _ => {}
        }
        transaction.commit()?;
        Ok(())
    }

    /// Adds what came of a question, which then waits no more. The agent that asked has not read it.
    /// Nothing happens if the question does not wait any more, for example because its idea was
    /// closed.
    pub fn end_question(
        &mut self,
        project: ProjectId,
        talk: Talk,
        question: i64,
        advice: &Advice,
    ) -> Result<Option<ChatMessage>> {
        let waiting = self.waits_for_architect(talk)?;
        if waiting.is_none_or(|waiting| waiting.question != question) {
            return Ok(None);
        }
        let (speaker, text) = match advice {
            Advice::Given(text) => (Speaker::Architect, text),
            Advice::None(text) => (Speaker::Event, text),
        };
        let transaction = self.db.transaction()?;
        let message = add(&transaction, project, talk, speaker, text, false)?;
        forget_question(&transaction, talk)?;
        transaction.commit()?;
        Ok(Some(message))
    }

    /// Nobody waits for the answer any more.
    pub fn drop_question(&mut self, talk: Talk) -> Result<()> {
        forget_question(&self.db, talk)
    }
}

/// The message is cleaned here, because all of them have words of an agent.
fn add(
    db: &Transaction<'_>,
    project: ProjectId,
    talk: Talk,
    speaker: Speaker,
    text: &str,
    for_architect: bool,
) -> Result<ChatMessage> {
    let text = text::clean(text);
    let text = text.trim();
    if text.is_empty() {
        return Err(Error("the text is empty".into()));
    }
    match talk {
        Talk::Planner(_) => {
            let mut message = planner::add_message(db, project, speaker, text)?;
            if for_architect {
                let sql = "UPDATE messages SET for_architect = 1 WHERE id = ?1";
                db.execute(sql, [message.id])?;
                message.for_architect = true;
            }
            Ok(message)
        }
        Talk::Idea(id) => {
            let message = New {
                for_architect,
                ..New::by(speaker, text)
            };
            let message = idea::add(db, id, &message)?;
            idea::touch(db, id)?;
            Ok(message)
        }
    }
}

fn forget_session(db: &rusqlite::Connection, talk: Talk) -> Result<()> {
    let (table, key, id) = planner::place(Owner::Architect(talk));
    let sql = format!("UPDATE {table} SET session = NULL, context = NULL WHERE {key} = ?1");
    db.execute(&sql, [id])?;
    Ok(())
}

fn forget_question(db: &rusqlite::Connection, talk: Talk) -> Result<()> {
    let (table, key, id) = planner::place(Owner::Architect(talk));
    let sql = format!("UPDATE {table} SET question = NULL, asked_at = NULL WHERE {key} = ?1");
    db.execute(&sql, [id])?;
    Ok(())
}

fn idea_of(talk: Talk) -> Option<i64> {
    match talk {
        Talk::Planner(_) => None,
        Talk::Idea(id) => Some(id.0),
    }
}

/// The table with the messages of a conversation, the name of its key, and the key.
fn messages(talk: Talk) -> (&'static str, &'static str, i64) {
    match talk {
        Talk::Planner(id) => ("messages", "project_id", id.0),
        Talk::Idea(id) => ("idea_messages", "idea_id", id.0),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn messages_from_before_there_was_an_architect_stay_and_are_found() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        let ours = |sql: &&str| sql.contains("CREATE TABLE architects");
        let before = MIGRATIONS.iter().position(ours).unwrap();
        migrate(&mut db, &MIGRATIONS[..before]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO messages (id, project_id, speaker, text, delivered, created_at) VALUES
                 (1, 1, 'user', 'Apples', 1, 0), (2, 1, 'mcp', 'Pears', 1, 0);
             INSERT INTO messages (id, project_id, speaker, text, delivered, created_at, closes)
                 VALUES (3, 1, 'event', 'Plums', 1, 0, 1);
             INSERT INTO ideas (id, project_id, title, created_at, changed_at)
                 VALUES (1, 1, 'Trains', 0, 0);
             INSERT INTO idea_messages (id, idea_id, speaker, text, delivered, created_at)
                 VALUES (1, 1, 'mcp', 'Use steel', 1, 0);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        let (project, idea) = (ProjectId(1), IdeaId(1));

        let chat = store.chat(project, 9).unwrap();
        let speakers: Vec<_> = chat.iter().map(|message| message.speaker).collect();
        assert_eq!(speakers, [Speaker::User, Speaker::Mcp, Speaker::Event]);
        let messages = store.idea(project, idea).unwrap().messages;
        assert_eq!(messages[0].speaker, Speaker::Mcp);

        for talk in [Talk::Planner(project), Talk::Idea(idea)] {
            let asked = store.ask_architect(project, talk, "Cherries?").unwrap();
            let advice = Advice::Given("Bananas".into());
            let answer = store.end_question(project, talk, asked.id, &advice);
            assert_eq!(answer.unwrap().unwrap().speaker, Speaker::Architect);
        }
        for text in ["Apples", "Pears", "Plums", "Cherries", "Bananas"] {
            assert_eq!(store.search(project, text).unwrap().len(), 1, "{text}");
        }
    }
}
