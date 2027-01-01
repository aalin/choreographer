//! Reading the open question of an assignment.

use choreographer_core::assignment::{Question, Respondent};
use choreographer_core::question::{Choice, Part, QuestionId};
use rusqlite::Row;

/// The open question in a row of an assignment, if it has one.
pub(super) fn read(row: &Row<'_>) -> rusqlite::Result<Option<Question>> {
    let Some(id) = row.get("question_id")? else {
        return Ok(None);
    };
    let waits_for: String = row.get("waits_for")?;
    let recommended: String = row.get("recommended")?;
    Ok(Some(Question {
        id: QuestionId(id),
        parts: parts(row)?,
        waits_for: Respondent::parse(&waits_for).expect("the schema only allows known respondents"),
        since: row.get("waits_since")?,
        recommendation: row.get("recommendation")?,
        recommended: serde_json::from_str(&recommended).unwrap_or_default(),
        // They come from other tables.
        from_connected: Vec::new(),
        handed_over: None,
    }))
}

/// What was asked, in a row with the columns of `questions`.
pub(super) fn parts(row: &Row<'_>) -> rusqlite::Result<Vec<Part>> {
    let parts: Option<String> = row.get("parts")?;
    let mut parts: Vec<Part> = parts
        .and_then(|parts| serde_json::from_str(&parts).ok())
        .unwrap_or_default();
    if parts.is_empty() {
        let options: String = row.get("options")?;
        let options: Vec<String> = serde_json::from_str(&options).unwrap_or_default();
        parts.push(Part {
            question: row.get("question")?,
            options: options.into_iter().map(Choice::new).collect(),
            multiple: false,
        });
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::super::{Answered, By, MIGRATIONS, Store, migrate};
    use choreographer_core::assignment::{AssignmentId, AssignmentState, Respondent};
    use choreographer_core::question::{Answer, Part, QuestionId};
    use choreographer_core::settled::SettledBy;
    use rusqlite::Connection;

    /// A database from before questions had several parts, with an open question.
    fn old_store() -> Store {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..11]).unwrap();
        db.execute_batch(
            r#"INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, created_at)
                 VALUES (1, 1, 'needs_input', '', 0);
             INSERT INTO tasks (id, project_id, title, description, assignment_id, created_at)
                 VALUES (1, 1, 'Task', '', 1, 0);
             INSERT INTO questions (id, assignment_id, question, options, answer, asked_at)
                 VALUES (3, 1, 'Before?', '[]', 'yes', 0);
             INSERT INTO questions (id, assignment_id, question, options, recommendation, asked_at)
                 VALUES (4, 1, 'Which one?', '["left","right"]', 'Take left', 0);"#,
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        Store::with(db)
    }

    #[test]
    fn an_old_question_is_shown_and_answered_after_the_update() {
        let (mut store, id) = (old_store(), AssignmentId(1));
        let question = store.assignment(id).unwrap().shown.question.unwrap();
        assert_eq!(question.id, QuestionId(4));
        assert_eq!(
            question.parts,
            [Part::new("Which one?", &["left", "right"])]
        );
        assert_eq!(question.waits_for, Respondent::User);
        assert_eq!(question.recommendation.as_deref(), Some("Take left"));
        assert_eq!(question.recommended, []);

        store
            .answer(id, question.id, &[Answer::option(2)], By::User)
            .unwrap();
        let work = store.assignment(id).unwrap();
        assert_eq!(work.shown.state, AssignmentState::Queued);
        assert_eq!(work.shown.question, None);
        assert_eq!(
            work.prompt,
            "The answer to your question, from the user: right"
        );
        let answers = store.answers(id).unwrap();
        let expected = [
            ("Before?", "yes", None),
            ("Which one?", "right", Some(SettledBy::User)),
        ];
        let expected = expected.map(|(question, answer, by)| Answered {
            question: question.into(),
            answer: answer.into(),
            by,
        });
        assert_eq!(answers, expected);
    }

    #[test]
    fn an_answer_to_an_older_question_is_refused() {
        let (mut store, id) = (old_store(), AssignmentId(1));
        let answers = [Answer::option(1)];
        let error = store
            .answer(id, QuestionId(3), &answers, By::User)
            .unwrap_err();
        assert!(error.0.contains("asks something else"), "{error}");
        assert!(store.assignment(id).unwrap().shown.question.is_some());
        store.answer(id, QuestionId(4), &answers, By::User).unwrap();
        let error = store
            .answer(id, QuestionId(4), &answers, By::User)
            .unwrap_err();
        assert_eq!(error.0, "this question was already answered");
    }
}
