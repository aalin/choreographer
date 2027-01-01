use super::super::{Change, MIGRATIONS, migrate};
use super::*;
use choreographer_core::graph::{Author, Edit, Reference};
use choreographer_core::protocol::Speaker;
use rusqlite::Connection;
use std::path::Path;

/// The kinds and numbers of what is found.
fn found(store: &Store, project: ProjectId, text: &str) -> Vec<(Kind, i64)> {
    let hits = store.search(project, text).unwrap().into_iter();
    hits.map(|hit| (hit.kind, hit.id)).collect()
}

/// A database from before the search. Every text has the word "Größe".
fn old_store() -> Store {
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &MIGRATIONS[..14]).unwrap();
    db.execute_batch(
        r#"INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0), (2, '/b', 0);
        INSERT INTO assignments (id, project_id, state, prompt, summary, created_at)
            VALUES (5, 1, 'done', '', 'Changed the Größe', 7), (6, 1, 'cancelled', '', 'Größe', 7);
        INSERT INTO tasks (id, project_id, title, description, assignment_id, created_at) VALUES
            (3, 1, 'A', 'Give it a Größe', 5, 0), (4, 1, 'Removed', 'Größe', NULL, 0);
        INSERT INTO revisions (project_id, number, author, reason, edits, graph, created_at) VALUES
            (1, 1, 'planner', '', '[]', '{"milestones":[],"tasks":[{"id":3},{"id":4}]}', 8),
            (1, 2, 'planner', '', '[{"edit":"set_specification","task":3}]',
                '{"milestones":[],"tasks":[{"id":3}]}', 9);
        INSERT INTO questions (id, assignment_id, question, options, answer, asked_at)
            VALUES (1, 5, 'Which one?', '["Größe","none"]', 'none', 0);
        INSERT INTO questions (id, assignment_id, question, options, parts, asked_at)
            VALUES (2, 5, 'short', '[]', '[{"question":"Now?","options":[{"title":"yes",
                "explanation":"Größe first","recommendation":null}]},{"question":"Why?"}]', 0);
        INSERT INTO reviews (id, assignment_id, work_commit, reviewer, approved, comment, created_at)
            VALUES (1, 5, 'c', 'user', 0, 'The Größe is wrong', 0), (2, 5, 'c', 'user', 1, '', 0);
        INSERT INTO messages (id, project_id, speaker, text, delivered, created_at) VALUES
            (1, 1, 'user', 'What about the Größe?', 1, 0), (2, 1, 'event', 'Größe', 1, 0),
            (3, 2, 'user', 'Größe', 1, 0);
        INSERT INTO events (id, project_id, at, message) VALUES (1, 1, 0, 'Task 3: Größe');"#,
    )
    .unwrap();
    migrate(&mut db, MIGRATIONS).unwrap();
    Store::with(db)
}

#[test]
fn text_from_before_the_update_is_found_in_its_own_project() {
    let store = old_store();
    let mut all = found(&store, ProjectId(1), "grosse gro\u{308}ß");
    assert!(all.is_empty(), "ß is no accent");
    all = found(&store, ProjectId(1), "GROß");
    all.sort();
    let expected = [
        (Kind::Conversation, 1),
        (Kind::Conversation, 2),
        (Kind::Instructions, 3),
        (Kind::Questions, 1),
        (Kind::Questions, 2),
        (Kind::Reviews, 1),
        (Kind::Summaries, 5),
        (Kind::Log, 1),
    ];
    assert_eq!(all, expected);
    assert_eq!(
        found(&store, ProjectId(2), "größe"),
        [(Kind::Conversation, 3)]
    );
    let hits = store.search(ProjectId(1), "größe").unwrap();
    for hit in &hits {
        let is_said = hit.kind == Kind::Conversation;
        assert_eq!(hit.task, (!is_said).then_some(TaskId(3)), "{hit:?}");
        let marks = hit.marks.iter().map(|mark| &hit.passage[mark.clone()]);
        assert_eq!(marks.collect::<Vec<_>>(), ["Größe"]);
        // Every text can be read, but only in its own project.
        if !is_said {
            let whole = store.found(ProjectId(1), hit.kind, hit.id).unwrap();
            assert!(whole.text.contains("Größe"));
            assert!(store.found(ProjectId(2), hit.kind, hit.id).is_err());
        }
    }
    let task = hits.iter().find(|hit| hit.kind == Kind::Instructions);
    assert_eq!(task.unwrap().at, 9);
    let hits = store.search(ProjectId(1), "wh now").unwrap();
    assert_eq!(hits[0].passage, "Now? - yes: Größe first Why?");
}

#[test]
fn new_changed_and_removed_text_is_found_rightly() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let project = store.project_at(Path::new("/a")).unwrap().id;
    let other = store.project_at(Path::new("/b")).unwrap().id;
    let message = store.say(project, Speaker::User, "Blue whales").unwrap().id;
    let entry = store.log(project, "Whales came").unwrap().id;
    let hits = [(Kind::Conversation, message), (Kind::Log, entry)];
    assert_eq!(found(&store, project, "whal"), hits);
    assert_eq!(found(&store, project, "BL wha"), hits[..1]);
    assert_eq!(found(&store, other, "whal"), []);

    // Only the newest text of a task counts.
    let work = store
        .add_task(project, "Title", "Count dolphins", Default::default())
        .unwrap();
    let task = store.assignment(work).unwrap().tasks[0].id;
    assert_eq!(
        found(&store, project, "dolphins"),
        [(Kind::Instructions, task.0)]
    );
    store.cancel(work).unwrap();
    let mut change = |edit: Edit| {
        let (base, _) = store.graph(project).unwrap();
        let change = Change {
            project,
            base,
            edits: &[edit],
            reason: "x",
            author: Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
        ["dolphins", "seals"].map(|text| found(&store, project, text).len())
    };
    let id = Reference::Id(task.0);
    let specify: Edit = serde_json::from_value(serde_json::json!({
        "edit": "set_specification", "task": task.0, "specification": "Count seals"
    }))
    .unwrap();
    assert_eq!(change(specify), [0, 1]);
    assert_eq!(change(Edit::RemoveTask { task: id }), [0, 0]);

    let batch = |store: &Store, sql: &str| store.db.execute_batch(sql).unwrap();
    batch(&store, "UPDATE messages SET text = 'Red crabs'");
    assert_eq!(found(&store, project, "whal"), hits[1..]);
    assert_eq!(found(&store, project, "crab"), hits[..1]);
    batch(&store, "DELETE FROM messages; DELETE FROM events");
    assert_eq!(found(&store, project, "whal"), []);
    assert_eq!(found(&store, project, "crab"), []);

    // Work, until another attempt replaces it.
    let mut store = old_store();
    batch(
        &store,
        "UPDATE assignments SET summary = 'Crabs' WHERE id = 5;
         UPDATE questions SET answer = 'Crabs' WHERE id = 2;
         INSERT INTO reviews (id, assignment_id, work_commit, reviewer, approved, comment,
             created_at) VALUES (3, 5, 'c', 'agent', 1, 'Crabs', 0);",
    );
    let work = [
        (Kind::Questions, 2),
        (Kind::Reviews, 3),
        (Kind::Summaries, 5),
    ];
    assert_eq!(found(&store, ProjectId(1), "crabs"), work);
    let task = r#"{"id":3,"title":"A","description":"","depends_on":[]}"#;
    let graph = format!(r#"{{"milestones":[],"tasks":[{task}]}}"#);
    batch(
        &store,
        &format!("UPDATE revisions SET graph = '{graph}' WHERE number = 2"),
    );
    store
        .assign(ProjectId(1), TaskId(3), Default::default(), None)
        .unwrap();
    assert_eq!(found(&store, ProjectId(1), "crabs"), []);
}

#[test]
fn what_the_user_types_is_never_a_query_language() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let project = store.project_at(Path::new("/a")).unwrap().id;
    store
        .say(
            project,
            Speaker::User,
            "Rock and \"roll\" (is) not over-rated near me",
        )
        .unwrap();
    for text in [
        "\"",
        "\"rock",
        "rock\"\"",
        "rock*",
        "*",
        "-rock",
        "rock -",
        "rock AND",
        "AND",
        "NOT",
        "(rock",
        "rock)",
        "not:rock",
        "^rock",
        "rock + roll",
        "NEAR(rock",
        "{",
        "rock\0",
        "'",
        "over-rat",
        "\u{903}",
        "\u{301}",
        ";",
        "%",
        "\u{2}rock",
        "",
    ] {
        let hits = store.search(project, text).unwrap();
        let has_word = text.contains("ro") || text.contains("over");
        assert!(hits.len() == 1 || !has_word, "{text:?}");
    }
}

#[test]
fn a_message_comes_with_those_around_it() {
    let store = old_store();
    let id = |row: usize| 10 + row as i64;
    for row in 0..200 {
        let project = 1 + row % 2;
        let sql = "INSERT INTO messages (id, project_id, speaker, text, delivered, created_at)
                   VALUES (?1, ?2, 'user', 'x', 1, 0)";
        store.db.execute(sql, [id(row), project as i64]).unwrap();
    }
    let around = store.chat_around(ProjectId(1), 11 + 1).unwrap();
    assert_eq!(
        around.messages[..3]
            .iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        [1, 2, 10]
    );
    assert_eq!(around.messages.len(), 4 + AFTER);
    let last = around.messages.last().unwrap().id;
    assert_eq!(around.next, Some(last + 2));
    assert_eq!(
        store.chat_around(ProjectId(1), last + 2).unwrap().next,
        None
    );
    assert!(store.chat_around(ProjectId(2), 12).is_err());
}
