//! Tests of the times that `times.sql` keeps.

use super::{MIGRATIONS, Store, migrate};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Pause, Respondent, RunEnd};
use choreographer_core::graph::Author;
use choreographer_core::protocol::{Speaker, WorkerCall};
use choreographer_core::question::Part;
use choreographer_core::times;
use choreographer_core::usage::RunKind;
use rusqlite::Connection;
use std::path::Path;

#[test]
fn old_work_gets_the_times_that_its_runs_tell() {
    let ours = |sql: &&str| sql.contains("times_state_changed");
    let before = MIGRATIONS.iter().position(ours).unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db, &MIGRATIONS[..before]).unwrap();
    db.execute_batch(
        "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
         INSERT INTO assignments (id, project_id, state, prompt, created_at) VALUES
             (1, 1, 'done', '', 5), (2, 1, 'in_review', '', 5), (3, 1, 'cancelled', '', 5),
             (4, 1, 'approved', '', 5), (5, 1, 'needs_input', '', 5),
             (6, 1, 'needs_input', '', 5);
         INSERT INTO tasks (project_id, title, description, assignment_id, created_at)
             SELECT 1, 'Task', '', id, 5 FROM assignments;
         INSERT INTO runs (assignment_id, kind, started_at, ended_at, ending) VALUES
             (1, 'work', 10, 20, 'Submitted'), (1, 'merge', 30, 40, 'Merged'),
             (2, 'work', 10, 20, 'Submitted'), (2, 'check', 30, 40, 'StillFits'),
             (4, 'work', 10, 20, 'Submitted'),
             (5, 'work', 10, 20, 'Asked'), (6, 'work', 10, 20, 'Asked');
         INSERT INTO messages (id, project_id, speaker, text, delivered, created_at)
             VALUES (1, 1, 'event', 'x', 1, 20);
         INSERT INTO questions (id, assignment_id, question, options, waits_for, message_id,
             asked_at) VALUES (1, 5, 'x', '[]', 'planner', 1, 20), (2, 6, 'x', '[]', 'user', 1, 20);
         UPDATE questions SET waits_for = 'user' WHERE id = 1;
         UPDATE happened SET at = 25 WHERE kind = 'passed_on';",
    )
    .unwrap();
    migrate(&mut db, MIGRATIONS).unwrap();
    let store = Store::with(db);
    let of = |id| {
        let work = store.assignment(AssignmentId(id)).unwrap().shown;
        (
            times::started(&work),
            times::since(&work),
            times::ended(&work),
        )
    };
    assert_eq!(of(1), (Some(10), Some(40), Some(40)), "done");
    assert_eq!(of(2), (Some(10), Some(20), None), "waits for a review");
    assert_eq!(of(3), (None, None, None), "no runs");
    assert_eq!(of(4), (Some(10), None, None), "approved at some time");
    assert_eq!(of(5), (Some(10), Some(25), None), "passed on");
    assert_eq!(of(6), (Some(10), None, None), "passed on before events");
}

#[test]
fn only_a_change_sets_the_time() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&temp.path().join("test.db")).unwrap();
    let project = store.project_at(Path::new("/project")).unwrap().id;
    store.say(project, Speaker::User, "Hello").unwrap();
    let id = store
        .add_task(project, "Task", "x", Default::default())
        .unwrap();
    // Times that no change sets show what stays.
    let reset = |store: &Store| {
        let sql = "UPDATE assignments SET state_since = 1;
                   UPDATE questions SET waits_since = 3;";
        store.db.execute_batch(sql).unwrap();
    };
    let shown = |store: &Store| store.assignment(id).unwrap().shown;
    assert!(shown(&store).state_since.is_some());

    reset(&store);
    let run = store.start_run(id, RunKind::Work).unwrap();
    let work = shown(&store);
    assert_eq!(work.state, AssignmentState::Running);
    assert!(work.state_since.unwrap() > 1);
    assert!(work.runs[0].started_at.is_some() && work.runs[0].ended_at.is_none());

    reset(&store);
    store.set_message(id, "Other").unwrap();
    let same = "UPDATE assignments SET state = state, paused_by = paused_by";
    store.db.execute(same, []).unwrap();
    assert_eq!(shown(&store).state_since, Some(1));

    let parts = vec![Part::new("Which?", &[])];
    let call = WorkerCall::AskQuestion { parts };
    store
        .end_run(run, &RunEnd::Asked, Some(&call), None)
        .unwrap();
    assert!(shown(&store).runs[0].ended_at.is_some());
    reset(&store);
    let question = shown(&store).question.unwrap();
    assert_eq!(
        (question.waits_for, question.since),
        (Respondent::Planner, Some(3))
    );
    store.pass_on(id, "left", &[]).unwrap();
    let work = shown(&store);
    assert!(times::since(&work).unwrap() > 3);
    assert_eq!(work.state_since, Some(1));
    reset(&store);
    store.pass_on(id, "right", &[]).unwrap();
    assert_eq!(times::since(&shown(&store)), Some(3), "it was passed on");

    let pause = Pause {
        by: Author::User,
        reason: None,
        since: None,
    };
    store.pause_work(id, &pause).unwrap();
    assert!(times::since(&shown(&store)).unwrap() > 3);
    store.resume_work(id).unwrap();
    assert_eq!(times::since(&shown(&store)), Some(3));
}
