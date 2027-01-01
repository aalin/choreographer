//! What the planner asks the user. A question is a message in the conversation, and the message
//! that closes it is one, too.

use super::settled::{Settling, Source};
use super::{By, Store, planner};
use crate::{Error, Result};
use choreographer_core::asked::{AskedId, AskedState};
use choreographer_core::assignment::Question;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::{self, Answer, Part, QuestionId};
use rusqlite::{Connection, params};

/// How many questions can wait for the user at the same time.
const MAX_OPEN: usize = 3;
/// How the messages begin that close a question without an answer.
const DISMISSED: &str = "The user dismissed the question without an answer";
const WITHDRAWN: &str = "The planner withdrew its question";

impl Store {
    /// The questions that wait for the user, oldest first.
    pub fn open_questions(&self, project: ProjectId) -> Result<Vec<Question>> {
        let sql = "SELECT id, asks, created_at FROM messages q
                   WHERE project_id = ?1 AND asks IS NOT NULL
                       AND NOT EXISTS (SELECT 1 FROM messages WHERE closes = q.id)
                   ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| {
            let asks: String = row.get(1)?;
            Ok(Question {
                since: row.get(2)?,
                ..Question::new(QuestionId(row.get(0)?), parse(&asks))
            })
        })?;
        let mut questions = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        self.read_recommended(&mut questions, AskedId::Planner)?;
        Ok(questions)
    }

    /// Asks the user something, unless too much waits for them already.
    pub fn ask_user(&mut self, project: ProjectId, parts: &[Part]) -> Result<ChatMessage> {
        question::check(parts).map_err(Error)?;
        check_count(&self.open_questions(project)?)?;
        let text = question::describe(parts, "The planner");
        let asks = serde_json::to_string(parts).expect("questions are valid JSON");
        let transaction = self.db.transaction()?;
        let mut message = planner::add(&transaction, project, Speaker::Planner, &text)?;
        let sql = "UPDATE messages SET asks = ?2 WHERE id = ?1";
        transaction.execute(sql, params![message.id, asks])?;
        transaction.commit()?;
        parts.clone_into(&mut message.asks);
        Ok(message)
    }

    /// Answers an open question. Like every message of the user, an answer of the user wakes a stuck
    /// planner, and so does one that the user left to the architect.
    pub fn answer_planner(
        &mut self,
        project: ProjectId,
        id: QuestionId,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<ChatMessage> {
        let question = self.open_question(project, id)?;
        let settling = Settling::new(by, answers)?;
        let answer = question::write(&question.parts, &settling.answers).map_err(Error)?;
        let transaction = self.db.transaction()?;
        if matches!(by, By::Architect { .. }) {
            planner::wake(&transaction, project)?;
        }
        let speaker = settling.speaker();
        let mut message = close(&transaction, project, id, speaker, &answer, false)?;
        message.settled_by = Some(settling.by.clone());
        settling.record(&transaction, project, Source::Planner(id.0))?;
        transaction.commit()?;
        Ok(message)
    }

    /// Closes an open question without an answer. The planner reads about it in its next turn.
    pub fn dismiss(&mut self, project: ProjectId, id: QuestionId) -> Result<ChatMessage> {
        let text = dismissed(&self.open_question(project, id)?);
        self.close(project, id, &text, false)
    }

    /// Takes an open question back. The planner knows it, so this does not wake it.
    pub fn withdraw(&mut self, project: ProjectId, id: QuestionId) -> Result<ChatMessage> {
        let text = withdrawn(&self.open_question(project, id)?);
        self.close(project, id, &text, true)
    }

    /// What the planner asked with a message, open or not.
    pub fn asked(&self, id: QuestionId) -> Result<Vec<Part>> {
        let sql = "SELECT asks FROM messages WHERE id = ?1";
        let asks: Option<String> = self.db.query_row(sql, [id.0], |row| row.get(0))?;
        Ok(asks.map_or_else(Vec::new, |asks| parse(&asks)))
    }

    fn open_question(&self, project: ProjectId, id: QuestionId) -> Result<Question> {
        let mut open = self.open_questions(project)?.into_iter();
        let question = open.find(|question| question.id == id);
        question.ok_or_else(|| not_open(id))
    }

    /// Closes a question that nobody has answered.
    fn close(
        &mut self,
        project: ProjectId,
        id: QuestionId,
        text: &str,
        is_known: bool,
    ) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        let message = close(&transaction, project, id, Speaker::Event, text, is_known)?;
        transaction.commit()?;
        Ok(message)
    }
}

/// Adds the message that closes a question. `is_known` says that the planner needs no turn to read
/// it.
fn close(
    transaction: &Connection,
    project: ProjectId,
    id: QuestionId,
    speaker: Speaker,
    text: &str,
    is_known: bool,
) -> Result<ChatMessage> {
    let mut message = planner::add(transaction, project, speaker, text)?;
    let sql = "UPDATE messages SET closes = ?2, delivered = ?3 WHERE id = ?1";
    transaction.execute(sql, params![message.id, id.0, is_known])?;
    message.closes = Some(id);
    Ok(message)
}

/// Refuses another question if these already wait for the user.
pub(super) fn check_count(open: &[Question]) -> Result<()> {
    if open.len() < MAX_OPEN {
        return Ok(());
    }
    Err(Error(format!(
        "nothing was asked, because {} of your questions wait for the user, and that is the most. \
         Wait for an answer, or take one back with withdraw_question:\n{}",
        open.len(),
        list(open)
    )))
}

pub(super) fn dismissed(question: &Question) -> String {
    // The user sees only the first line.
    format!(
        "{DISMISSED}: {}\n\nIt was your question {}.",
        question::title(&question.parts),
        question.id.0
    )
}

pub(super) fn withdrawn(question: &Question) -> String {
    let title = question::title(&question.parts);
    format!("{WITHDRAWN}: {title}")
}

/// What such a message says about its question.
pub(super) fn closing(text: &str) -> AskedState {
    if text.starts_with(DISMISSED) {
        AskedState::Dismissed
    } else if text.starts_with(WITHDRAWN) {
        AskedState::Withdrawn
    } else {
        AskedState::Closed
    }
}

pub(super) fn not_open(id: QuestionId) -> Error {
    Error(format!("question {} is not open any more", id.0))
}

/// The questions with their numbers, one in each line.
pub fn list(questions: &[Question]) -> String {
    let lines = questions
        .iter()
        .map(|one| format!("- {}: {}", one.id.0, question::title(&one.parts)));
    lines.collect::<Vec<_>>().join("\n")
}

pub(super) fn parse(asks: &str) -> Vec<Part> {
    serde_json::from_str(asks).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::assignment::RunEnd;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, Store, ProjectId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        store.say(project, Speaker::User, "Hello").unwrap();
        (temp, store, project)
    }

    fn ask(store: &mut Store, project: ProjectId, question: &str) -> QuestionId {
        let parts = [Part::new(question, &["left", "right"])];
        QuestionId(store.ask_user(project, &parts).unwrap().id)
    }

    fn unread(store: &Store, project: ProjectId) -> Vec<String> {
        let unread = store.unread(project).unwrap().into_iter();
        unread.map(|message| message.text).collect()
    }

    #[test]
    fn a_question_survives_reopening_and_a_crash_and_is_answered_once() {
        let (temp, mut store, project) = setup();
        let run = store.start_planner_run(project, &[]).unwrap();
        let id = ask(&mut store, project, "Which **one**?");
        assert_eq!(unread(&store, project), ["Hello"], "it is not for itself");
        store
            .end_planner_run(run, project, &RunEnd::Failed("x".into()), None, None)
            .unwrap();
        drop(store);

        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let open = store.open_questions(project).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(
            (open[0].id, question::title(&open[0].parts)),
            (id, "Which one?".into())
        );
        let answer = Answer {
            comment: "Now".into(),
            ..Answer::option(2)
        };
        let error = store
            .answer_planner(project, id, &[Answer::option(3)], By::User)
            .unwrap_err();
        assert!(error.0.contains("no option 3"), "{error}");
        let message = store
            .answer_planner(project, id, &[answer], By::User)
            .unwrap();
        assert_eq!((message.speaker, message.closes), (Speaker::User, Some(id)));
        assert_eq!(unread(&store, project), ["Hello", "right\nComment: Now"]);
        assert!(!store.planner(project).unwrap().unwrap().stuck);

        for error in [
            store.answer_planner(project, id, &[Answer::option(1)], By::User),
            store.dismiss(project, id),
            store.withdraw(project, id),
        ] {
            assert!(error.unwrap_err().0.contains("not open any more"));
        }
        assert_eq!(unread(&store, project).len(), 2);
        assert_eq!(store.chat(project, 9).unwrap().last(), Some(&message));
    }

    #[test]
    fn only_a_few_questions_wait_and_only_their_own_project_can_close_them() {
        let (_temp, mut store, project) = setup();
        let ids = ["One?", "Two?", "Three?"].map(|text| ask(&mut store, project, text));
        let parts = [Part::new("Four?", &[])];
        let error = store.ask_user(project, &parts).unwrap_err();
        assert!(error.0.contains("withdraw_question"), "{error}");
        assert!(
            error.0.contains(&format!("- {}: Two?", ids[1].0)),
            "{error}"
        );

        let other = store.project_at(Path::new("/other")).unwrap().id;
        assert!(store.withdraw(other, ids[0]).is_err());
        store.withdraw(project, ids[0]).unwrap();
        assert_eq!(unread(&store, project), ["Hello"], "it knows this already");
        store.dismiss(project, ids[1]).unwrap();
        let text = unread(&store, project).pop().unwrap();
        assert!(
            text.contains("dismissed") && text.contains("Two?"),
            "{text}"
        );
        assert_eq!(store.open_questions(project).unwrap().len(), 1);
        store.ask_user(project, &parts).unwrap();
    }
}
