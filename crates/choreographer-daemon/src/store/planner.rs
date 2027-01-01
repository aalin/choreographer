//! The planner of a project: its session, and the messages from and to it.

use super::settled::Source;
use super::{ALREADY_ANSWERED, Owner, RunId, Store, Talk, architect, asking, end_hint, now, plan};
use crate::config::Provider;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, RunEnd};
use choreographer_core::graph::{TaskId, listed};
use choreographer_core::image::Image;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::{Part, Pointer, QuestionId, check_pointers, describe};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

/// How often a turn may crash before the planner waits for the user.
const MAX_CRASHES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPlanner {
    pub session: Option<String>,
    /// How many tokens the session had after its last completed turn, if the agent reports it.
    pub context: Option<u64>,
    /// What the planner wrote for a new session, when it handed over the last time.
    pub handover: Option<String>,
    /// The planner failed, and waits for a message from the user.
    pub stuck: bool,
}

/// What follows from the end of a planner's turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerEnd {
    /// The planner now waits for the user.
    pub stuck: bool,
    /// Work whose question the planner did not deal with, so that the user has to.
    pub left_to_user: Vec<AssignmentId>,
}

impl Store {
    /// The planner, if the user has ever talked to it or put an idea into the plan.
    pub fn planner(&self, project: ProjectId) -> Result<Option<StoredPlanner>> {
        let sql = "SELECT session, stuck, context, handover FROM planners WHERE project_id = ?1";
        let read = |row: &Row<'_>| {
            Ok(StoredPlanner {
                session: row.get(0)?,
                stuck: row.get(1)?,
                context: row.get::<_, Option<i64>>(2)?.map(|size| size as u64),
                handover: row.get(3)?,
            })
        };
        Ok(self.db.query_row(sql, [project.0], read).optional()?)
    }

    /// Adds a message. Those that are not from the planner itself wait for its next turn.
    pub fn say(&mut self, project: ProjectId, speaker: Speaker, text: &str) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        let message = add(&transaction, project, speaker, text)?;
        transaction.commit()?;
        Ok(message)
    }

    /// Adds a message about an event for the user. The planner is not woken for it.
    pub fn note(&mut self, project: ProjectId, text: &str) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        let message = add(&transaction, project, Speaker::Event, text)?;
        let sql = "UPDATE messages SET delivered = 1 WHERE id = ?1";
        transaction.execute(sql, [message.id])?;
        transaction.commit()?;
        Ok(message)
    }

    /// Adds a message of the user with images.
    pub fn tell(
        &mut self,
        project: ProjectId,
        text: &str,
        images: &[Image],
    ) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        let mut message = add(&transaction, project, Speaker::User, text)?;
        let json = serde_json::to_string(images).expect("images are valid JSON");
        let sql = "UPDATE messages SET images = ?2 WHERE id = ?1";
        transaction.execute(sql, params![message.id, json])?;
        transaction.commit()?;
        message.images = images.to_vec();
        Ok(message)
    }

    /// Adds the user's request for instructions, and ends the hint about them with it.
    pub fn ask_for_instructions(&mut self, project: ProjectId, text: &str) -> Result<ChatMessage> {
        let transaction = self.db.transaction()?;
        let message = add(&transaction, project, Speaker::User, text)?;
        end_hint(&transaction, project)?;
        transaction.commit()?;
        Ok(message)
    }

    /// Notes that the planner could not finish a message.
    pub fn mark_unfinished(&mut self, message: i64) -> Result<ChatMessage> {
        let sql = "UPDATE messages SET unfinished = 1 WHERE id = ?1 RETURNING *";
        Ok(self.db.query_row(sql, [message], read_message)?)
    }

    /// The newest messages, oldest first.
    pub fn chat(&self, project: ProjectId, limit: usize) -> Result<Vec<ChatMessage>> {
        let sql = "SELECT * FROM messages WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map(params![project.0, limit as i64], read_message)?;
        let mut messages: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        messages.reverse();
        self.name_answers(&mut messages, Source::Planner)?;
        Ok(messages)
    }

    /// What the planner has not read yet, oldest first. What the user discusses with the architect is
    /// only there together with a later message of the user.
    pub fn unread(&self, project: ProjectId) -> Result<Vec<ChatMessage>> {
        let kept_back = architect::kept_back(Talk::Planner(project), "");
        let sql = format!(
            "SELECT * FROM messages
             WHERE project_id = ?1 AND delivered = 0 AND NOT {kept_back} ORDER BY id"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], read_message)?;
        let mut messages: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        self.name_answers(&mut messages, Source::Planner)?;
        Ok(messages)
    }

    /// The newest message that a turn of the planner has started with.
    pub fn planner_read(&self, project: ProjectId) -> Result<Option<i64>> {
        let sql = "SELECT read FROM planners WHERE project_id = ?1";
        let read = self.db.query_row(sql, [project.0], |row| row.get(0));
        Ok(read.optional()?.flatten())
    }

    /// Notes that a turn starts with all messages up to this one.
    pub fn set_planner_read(&mut self, project: ProjectId, message: i64) -> Result<()> {
        let sql = "UPDATE planners SET read = ?2 WHERE project_id = ?1";
        self.db.execute(sql, params![project.0, message])?;
        Ok(())
    }

    /// Whether the planner was already asked to specify a task.
    pub fn specification_requested(&self, task: TaskId) -> Result<bool> {
        let sql = "SELECT specification_requested FROM tasks WHERE id = ?1";
        Ok(self.db.query_row(sql, [task.0], |row| row.get(0))?)
    }

    pub fn start_planner_run(&mut self, project: ProjectId, asked: &[TaskId]) -> Result<RunId> {
        let transaction = self.db.transaction()?;
        for task in asked {
            let sql = "UPDATE tasks SET specification_requested = 1 WHERE id = ?1";
            transaction.execute(sql, [task.0])?;
        }
        transaction.execute(
            "INSERT INTO runs (planner_of, started_at) VALUES (?1, ?2)",
            params![project.0, now()],
        )?;
        let run = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(RunId(run))
    }

    /// Ends a turn of the planner, which got the messages up to `last`. Unless it completed,
    /// the next turn gets them again. Questions that it leaves open go to the user.
    pub fn end_planner_run(
        &mut self,
        run: RunId,
        project: ProjectId,
        end: &RunEnd,
        last: Option<i64>,
        cost_usd: Option<f64>,
    ) -> Result<PlannerEnd> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), format!("{end:?}"), cost_usd],
        )?;
        let sql = "SELECT crashes FROM planners WHERE project_id = ?1";
        let crashes: u32 = transaction.query_row(sql, [project.0], |row| row.get(0))?;
        let (crashes, stuck) = after_turn(crashes, end);
        transaction.execute(
            "UPDATE planners SET crashes = ?2, stuck = ?3 WHERE project_id = ?1",
            params![project.0, crashes, stuck],
        )?;
        if *end == RunEnd::Incomplete {
            architect::deliver(&transaction, Talk::Planner(project), last)?;
        }
        if *end == RunEnd::LimitReached {
            // Without a message, nothing else would wake the planner for these tasks again.
            let sql = "UPDATE tasks SET specification_requested = 0 WHERE project_id = ?1";
            transaction.execute(sql, [project.0])?;
        }
        // The questions up to this message are not the planner's any more.
        let given_up = match end {
            _ if stuck => Some(i64::MAX),
            RunEnd::Incomplete => last,
            _ => None,
        };
        let left_to_user = {
            let mut query = transaction.prepare(
                "UPDATE questions SET waits_for = 'user'
                 WHERE answer IS NULL AND waits_for = 'planner' AND message_id <= ?2
                     AND assignment_id IN (SELECT id FROM assignments WHERE project_id = ?1)
                 RETURNING assignment_id",
            )?;
            let rows = query.query_map(params![project.0, given_up], |row| {
                Ok(AssignmentId(row.get(0)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        transaction.commit()?;
        Ok(PlannerEnd {
            stuck,
            left_to_user,
        })
    }

    /// Keeps how large the planner's session is.
    pub fn set_context(&mut self, project: ProjectId, size: Option<u64>) -> Result<()> {
        let sql = "UPDATE planners SET context = ?2 WHERE project_id = ?1";
        let size = size.map(|size| size as i64);
        self.db.execute(sql, params![project.0, size])?;
        Ok(())
    }

    /// Starts a run in which the planner only writes its handover.
    pub fn start_handover(&mut self, project: ProjectId) -> Result<RunId> {
        let sql = "INSERT INTO runs (planner_of, started_at, is_handover) VALUES (?1, ?2, 1)";
        self.db.execute(sql, params![project.0, now()])?;
        Ok(RunId(self.db.last_insert_rowid()))
    }

    pub fn is_handover(&self, run: RunId) -> Result<bool> {
        let sql = "SELECT is_handover FROM runs WHERE id = ?1";
        Ok(self.db.query_row(sql, [run.0], |row| row.get(0))?)
    }

    /// Ends a run for a handover. With a text, the next turn starts a new session. Without one,
    /// the session goes on. No message counts as read, and a failure is no crash of the planner.
    pub fn end_handover(
        &mut self,
        run: RunId,
        project: ProjectId,
        end: &RunEnd,
        handover: Option<&str>,
        cost_usd: Option<f64>,
    ) -> Result<()> {
        let transaction = self.db.transaction()?;
        // Not the same as after a turn, because `unread_choices` looks for the last completed one.
        let ending = format!("Handover: {end:?}");
        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), ending, cost_usd],
        )?;
        if let Some(handover) = handover {
            transaction.execute(
                "UPDATE planners SET handover = ?2, session = NULL, context = NULL
                 WHERE project_id = ?1",
                params![project.0, handover],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// When the planner began to write its last handover, which knows nothing newer.
    pub fn handed_over_at(&self, project: ProjectId) -> Result<Option<i64>> {
        let sql = "SELECT max(started_at) FROM runs
                   WHERE planner_of = ?1 AND is_handover AND ending = ?2";
        let ending = format!("Handover: {:?}", RunEnd::Incomplete);
        Ok(self
            .db
            .query_row(sql, params![project.0, ending], |row| row.get(0))?)
    }

    /// The work whose open question the planner means. `read` is the newest message that its
    /// turn began with, because an answer must not reach a question that it has not seen.
    pub fn question_of(
        &self,
        project: ProjectId,
        task: TaskId,
        read: Option<i64>,
    ) -> Result<AssignmentId> {
        let (_, graph) = self.graph(project)?;
        if graph.task(task).is_none() {
            return Err(Error(format!("there is no task {}", task.0)));
        }
        let none = || Error(format!("task {} has no open question", task.0));
        let assignment = self.task_assignments(project)?.remove(&task);
        let assignment = assignment.ok_or_else(none)?;
        let sql = "SELECT q.answer IS NOT NULL, coalesce(m.delivered = 0 AND m.id > ?2, 0)
                   FROM questions q LEFT JOIN messages m ON m.id = q.message_id
                   WHERE q.assignment_id = ?1 ORDER BY q.id DESC LIMIT 1";
        let newest = self
            .db
            .query_row(sql, params![assignment.0, read.unwrap_or(0)], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        match newest.ok_or_else(none)? {
            (true, _) => Err(Error(ALREADY_ANSWERED.into())),
            (false, true) => Err(Error(format!(
                "task {} has a new question, which you get in your next turn. Its earlier \
                 questions were already answered",
                task.0
            ))),
            (false, false) => Ok(assignment),
        }
    }

    /// Leaves an open question to the user. `options` are those that the recommendation names.
    pub fn pass_on(
        &mut self,
        id: AssignmentId,
        recommendation: &str,
        options: &[Pointer],
    ) -> Result<()> {
        let question = self.assignment(id)?.shown.question;
        let question = question.ok_or_else(|| Error(ALREADY_ANSWERED.into()))?;
        check_pointers(&question.parts, options).map_err(Error)?;
        let options = serde_json::to_string(options).expect("numbers are valid JSON");
        self.db.execute(
            "UPDATE questions SET waits_for = 'user', recommendation = ?2, recommended = ?3
             WHERE id = ?1",
            params![question.id.0, recommendation, options],
        )?;
        Ok(())
    }

    /// Remembers the agent's session, so that the next run can continue it.
    pub fn set_session(
        &mut self,
        owner: Owner,
        provider: Provider,
        session: Option<&str>,
    ) -> Result<()> {
        let (table, key, id) = place(owner);
        let news = match owner {
            // Another session does not know the earlier task.
            Owner::Assignment(_) => {
                ", is_new_to_session = is_new_to_session AND coalesce(session = ?2, 0)"
            }
            Owner::Planner(_) | Owner::Idea(_) | Owner::Architect(_) => "",
        };
        let sql = format!(
            "UPDATE {table} SET session = ?2, session_provider = ?3{news} WHERE {key} = ?1"
        );
        self.db
            .execute(&sql, params![id, session, provider.as_str()])?;
        Ok(())
    }

    /// Forgets a session that `provider` cannot continue, and returns whether it did. Call this
    /// when the next run starts, and not when the settings change: a run that goes on keeps its
    /// session, and so does work that waits if the user changes their mind.
    pub fn forget_other_session(&mut self, owner: Owner, provider: Provider) -> Result<bool> {
        let (table, key, id) = place(owner);
        let news = match owner {
            Owner::Assignment(_) => ", is_new_to_session = 0",
            Owner::Planner(_) | Owner::Idea(_) | Owner::Architect(_) => "",
        };
        let sql = format!(
            "UPDATE {table} SET session = NULL{news}
             WHERE {key} = ?1 AND session IS NOT NULL AND session_provider <> ?2"
        );
        let count = self.db.execute(&sql, params![id, provider.as_str()])?;
        Ok(count > 0)
    }
}

/// How many crashes there were after a turn that ended like this, and whether the agent now waits
/// for the user.
pub(super) fn after_turn(crashes: u32, end: &RunEnd) -> (u32, bool) {
    match end {
        RunEnd::Failed(_) => (0, true),
        RunEnd::Crashed => (crashes + 1, crashes + 1 >= MAX_CRASHES),
        RunEnd::Interrupted | RunEnd::LimitReached => (crashes, false),
        _ => (0, false),
    }
}

/// The table with the session of an owner, the name of its key, and the key.
pub(super) fn place(owner: Owner) -> (&'static str, &'static str, i64) {
    match owner {
        Owner::Assignment(id) => ("assignments", "id", id.0),
        Owner::Planner(id) => ("planners", "project_id", id.0),
        Owner::Idea(id) => ("ideas", "id", id.0),
        Owner::Architect(Talk::Planner(id)) => {
            ("architects", "idea_id IS NULL AND project_id", id.0)
        }
        Owner::Architect(Talk::Idea(id)) => ("architects", "idea_id", id.0),
    }
}

/// Adds a message. One from the user creates the planner, or wakes it after a failure.
pub(super) fn add(
    db: &Connection,
    project: ProjectId,
    speaker: Speaker,
    text: &str,
) -> Result<ChatMessage> {
    if speaker == Speaker::User {
        wake(db, project)?;
    }
    add_message(db, project, speaker, text)
}

/// Creates the planner, or lets it try again after a failure.
pub(super) fn wake(db: &Connection, project: ProjectId) -> Result<()> {
    let sql = "INSERT INTO planners (project_id) VALUES (?1)
               ON CONFLICT DO UPDATE SET stuck = 0, crashes = 0";
    db.execute(sql, [project.0])?;
    Ok(())
}

/// Adds a message and wakes nobody.
pub(super) fn add_message(
    db: &Connection,
    project: ProjectId,
    speaker: Speaker,
    text: &str,
) -> Result<ChatMessage> {
    let at = now();
    db.execute(
        "INSERT INTO messages (project_id, speaker, text, delivered, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            project.0,
            speaker.as_str(),
            text,
            speaker == Speaker::Planner,
            at
        ],
    )?;
    Ok(ChatMessage {
        id: db.last_insert_rowid(),
        speaker,
        text: text.to_owned(),
        at,
        asks: Vec::new(),
        closes: None,
        settled_by: None,
        agent: None,
        revision: None,
        images: Vec::new(),
        is_unfinished: false,
        for_architect: false,
    })
}

/// Sends a worker's question to the planner, unless the planner cannot deal with it.
pub(super) fn send_question(
    transaction: &Transaction<'_>,
    assignment: AssignmentId,
    parts: &[Part],
) -> Result<Option<ChatMessage>> {
    let sql = "SELECT t.project_id, t.id, t.title FROM tasks t
               JOIN planners p ON p.project_id = t.project_id
               WHERE t.assignment_id = ?1 AND NOT p.stuck ORDER BY t.id LIMIT 1";
    let read = |row: &Row<'_>| {
        let title: String = row.get(2)?;
        Ok((ProjectId(row.get(0)?), TaskId(row.get(1)?), title))
    };
    let found = transaction
        .query_row(sql, [assignment.0], read)
        .optional()?;
    let Some((project, task, title)) = found else {
        return Ok(None);
    };
    // Bringing in commits from the main branch is not part of the plan.
    let (_, graph) = plan::newest(transaction, project)?;
    if graph.task(task).is_none() {
        return Ok(None);
    }
    let work = match graph.group_of(task) {
        Some(group) => format!("tasks {}", listed(&group.tasks)),
        None => format!("task {} ({title})", task.0),
    };
    let mut text = format!(
        "The worker on {work} asks:\n\n{}",
        describe(parts, "The worker")
    );
    text += "\n\nUse answer_question or pass_on_question in this turn.";
    add_message(transaction, project, Speaker::Event, &text).map(Some)
}

/// Who answered comes from another table, see [`Store::name_answers`].
pub(super) fn read_message(row: &Row<'_>) -> rusqlite::Result<ChatMessage> {
    let speaker: String = row.get("speaker")?;
    let asks: Option<String> = row.get("asks")?;
    let closes: Option<i64> = row.get("closes")?;
    let images: String = row.get("images")?;
    Ok(ChatMessage {
        id: row.get("id")?,
        speaker: Speaker::parse(&speaker).expect("the schema only allows known speakers"),
        text: row.get("text")?,
        at: row.get("created_at")?,
        asks: asks.map_or_else(Vec::new, |asks| asking::parse(&asks)),
        closes: closes.map(QuestionId),
        settled_by: None,
        agent: None,
        revision: None,
        images: serde_json::from_str(&images).unwrap_or_default(),
        is_unfinished: row.get("unfinished")?,
        for_architect: row.get("for_architect")?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::By;
    use super::*;
    use choreographer_core::assignment::{Found, Misfit, Respondent};
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::question::Answer;
    use choreographer_core::usage::RunKind;
    use std::path::Path;

    fn setup() -> (tempfile::TempDir, Store, ProjectId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        store.say(project, Speaker::User, "Hello").unwrap();
        (temp, store, project)
    }

    fn turn(store: &mut Store, project: ProjectId, end: RunEnd) -> bool {
        let last = store
            .unread(project)
            .unwrap()
            .last()
            .map(|message| message.id);
        let run = store.start_planner_run(project, &[]).unwrap();
        // This arrives while the planner is busy.
        store.say(project, Speaker::Event, "News").unwrap();
        store
            .end_planner_run(run, project, &end, last, None)
            .unwrap()
            .stuck
    }

    fn unread(store: &Store, project: ProjectId) -> Vec<String> {
        let unread = store.unread(project).unwrap().into_iter();
        unread.map(|message| message.text).collect()
    }

    #[test]
    fn a_completed_turn_leaves_only_what_arrived_during_it() {
        let (_temp, mut store, project) = setup();
        assert!(!turn(&mut store, project, RunEnd::Incomplete));
        assert_eq!(unread(&store, project), ["News"]);
    }

    #[test]
    fn a_message_stays_read_although_its_turn_was_interrupted() {
        let (_temp, mut store, project) = setup();
        assert_eq!(store.planner_read(project).unwrap(), None);
        let hello = store.unread(project).unwrap()[0].id;
        store.set_planner_read(project, hello).unwrap();
        turn(&mut store, project, RunEnd::Interrupted);
        assert_eq!(store.planner_read(project).unwrap(), Some(hello));
    }

    #[test]
    fn an_interrupted_turn_gets_its_messages_again() {
        let (_temp, mut store, project) = setup();
        assert!(!turn(&mut store, project, RunEnd::Interrupted));
        assert_eq!(unread(&store, project), ["Hello", "News"]);
    }

    #[test]
    fn a_planner_that_keeps_crashing_waits_for_the_user() {
        let (_temp, mut store, project) = setup();
        let stuck = [1, 2, 3].map(|_| turn(&mut store, project, RunEnd::Crashed));
        assert_eq!(stuck, [false, false, true]);
        assert!(store.planner(project).unwrap().unwrap().stuck);
        store.say(project, Speaker::User, "Try again").unwrap();
        assert!(!store.planner(project).unwrap().unwrap().stuck);
    }

    /// Lets a worker ask something, for a new task or for work that goes on.
    fn ask(store: &mut Store, project: ProjectId, work: Option<AssignmentId>) -> AssignmentId {
        let id = work.unwrap_or_else(|| {
            store
                .add_task(project, "Task", "x", Default::default())
                .unwrap()
        });
        let run = store.start_run(id, RunKind::Work).unwrap();
        let call = WorkerCall::AskQuestion {
            parts: vec![Part::new("Which one?", &["left"])],
        };
        store
            .end_run(run, &RunEnd::Asked, Some(&call), None)
            .unwrap();
        id
    }

    fn waits_for(store: &Store, id: AssignmentId) -> Respondent {
        let question = store.assignment(id).unwrap().shown.question;
        question.unwrap().waits_for
    }

    #[test]
    fn a_question_goes_to_the_planner_and_survives_reopening() {
        let (temp, mut store, project) = setup();
        let id = ask(&mut store, project, None);
        drop(store);
        let store = Store::open(&temp.path().join("test.db")).unwrap();
        assert_eq!(waits_for(&store, id), Respondent::Planner);
        let text = unread(&store, project).pop().unwrap();
        assert!(
            text.contains("task 1 (Task) asks:\n\nWhich one?") && text.contains("1. left"),
            "{text}"
        );
    }

    #[test]
    fn a_question_outside_of_the_graph_goes_to_the_user() {
        let (_temp, mut store, project) = setup();
        let work = store.sync(project, "main", "abc").unwrap();
        // The user's commits do not fit, so a worker has to look at them.
        let run = store.start_run(work, RunKind::Merge).unwrap();
        let end = RunEnd::Outdated(Found::AfterApproval, Misfit::Conflicts(vec!["file".into()]));
        store.end_run(run, &end, None, None).unwrap();
        ask(&mut store, project, Some(work));
        assert_eq!(waits_for(&store, work), Respondent::User);
        assert_eq!(unread(&store, project), ["Hello"]);
        let task = store.assignment(work).unwrap().tasks[0].id;
        assert!(store.question_of(project, task, None).is_err());
    }

    #[test]
    fn only_a_turn_that_ended_for_good_leaves_its_questions_to_the_user() {
        for (end, expected) in [
            (RunEnd::Incomplete, Respondent::User),
            (RunEnd::Failed("x".into()), Respondent::User),
            (RunEnd::Interrupted, Respondent::Planner),
            (RunEnd::Crashed, Respondent::Planner),
        ] {
            let (_temp, mut store, project) = setup();
            let id = ask(&mut store, project, None);
            turn(&mut store, project, end);
            assert_eq!(waits_for(&store, id), expected);
        }
    }

    #[test]
    fn a_question_during_a_turn_stays_with_the_planner_unless_it_gets_stuck() {
        for (end, left) in [
            (RunEnd::Incomplete, false),
            (RunEnd::Failed("x".into()), true),
        ] {
            let (_temp, mut store, project) = setup();
            let last = store.unread(project).unwrap().last().map(|m| m.id);
            let run = store.start_planner_run(project, &[]).unwrap();
            let id = ask(&mut store, project, None);
            let end = store
                .end_planner_run(run, project, &end, last, None)
                .unwrap();
            assert_eq!(end.left_to_user.contains(&id), left);
            assert_eq!(waits_for(&store, id) == Respondent::User, left);
        }
    }

    #[test]
    fn a_late_answer_cannot_reach_a_newer_question() {
        let (_temp, mut store, project) = setup();
        let id = ask(&mut store, project, None);
        let task = store.assignment(id).unwrap().tasks[0].id;
        let read = store.unread(project).unwrap().last().map(|m| m.id);
        assert_eq!(store.question_of(project, task, read).unwrap(), id);

        let question = store.assignment(id).unwrap().shown.question.unwrap();
        store
            .answer(id, question.id, &[Answer::option(1)], By::User)
            .unwrap();
        let error = store.question_of(project, task, read).unwrap_err();
        assert_eq!(error.0, ALREADY_ANSWERED);

        ask(&mut store, project, Some(id));
        let error = store.question_of(project, task, read).unwrap_err();
        assert!(error.0.contains("next turn"), "{error}");
        let read = store.unread(project).unwrap().last().map(|m| m.id);
        assert_eq!(store.question_of(project, task, read).unwrap(), id);
    }

    #[test]
    fn a_question_that_was_passed_on_can_still_be_answered() {
        let (_temp, mut store, project) = setup();
        let id = ask(&mut store, project, None);
        let option = |option| Pointer {
            question: 1,
            option,
        };
        let error = store.pass_on(id, "Take it", &[option(2)]).unwrap_err();
        assert!(error.0.contains("no option 2"), "{error}");
        assert_eq!(waits_for(&store, id), Respondent::Planner);
        store.pass_on(id, "Take left", &[option(1)]).unwrap();
        turn(&mut store, project, RunEnd::Incomplete);
        let work = store.assignment(id).unwrap();
        let question = work.shown.question.unwrap();
        assert_eq!(question.waits_for, Respondent::User);
        assert_eq!(question.recommendation.as_deref(), Some("Take left"));
        assert_eq!(question.recommended, [option(1)]);
        assert_eq!(
            store.question_of(project, work.tasks[0].id, None).unwrap(),
            id
        );
    }

    #[test]
    fn a_task_without_a_question_is_named_in_the_error() {
        let (_temp, mut store, project) = setup();
        let id = store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let task = store.assignment(id).unwrap().tasks[0].id;
        let error = store.question_of(project, task, None).unwrap_err();
        assert_eq!(error.0, "task 1 has no open question");
        let error = store.question_of(project, TaskId(9), None).unwrap_err();
        assert_eq!(error.0, "there is no task 9");
    }
}
