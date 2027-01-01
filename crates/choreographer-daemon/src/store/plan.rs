//! The graph of a project, its history, and changes that wait for the user.

use super::handed_over::{self, ACCEPTED_BY_ARCHITECT, DecidedBy};
use super::{RunId, Store, images, now, usage};
use crate::reuse::{self, Earlier};
use crate::{Error, Result};
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::{AssignmentId, AssignmentState, Member, RunEnd, TaskResult};
use choreographer_core::cause::Cause;
use choreographer_core::graph::{
    Author, Edit, Graph, MilestoneId, Numbers, Progress, Proposal, ProposalId, Reference, Revision,
    Task, TaskId, listed, on_hold,
};
use choreographer_core::image::{Image, ImageId};
use choreographer_core::project::ProjectId;
use choreographer_core::scheduler::{WorkState, WorkStates};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::collections::HashMap;

/// A change to a graph, with everything that the history needs to explain it.
pub struct Change<'a> {
    pub project: ProjectId,
    /// The revision that the author looked at.
    pub base: i64,
    pub edits: &'a [Edit],
    pub reason: &'a str,
    pub author: Author,
    pub run: Option<RunId>,
    /// The findings and decisions behind it. They have no effect on whether it needs approval.
    pub causes: &'a [Cause],
}

/// What became of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Applied(i64),
    NeedsApproval(ProposalId),
}

impl Store {
    /// The newest graph. A project without a plan has an empty one, with revision 0.
    pub fn graph(&self, project: ProjectId) -> Result<(i64, Graph)> {
        newest(&self.db, project)
    }

    pub fn graph_at(&self, project: ProjectId, revision: i64) -> Result<Graph> {
        let sql = "SELECT graph FROM revisions WHERE project_id = ?1 AND number = ?2";
        let graph: Option<String> = self
            .db
            .query_row(sql, [project.0, revision], |row| row.get(0))
            .optional()?;
        let graph = graph.ok_or_else(|| Error(format!("there is no revision {revision}")))?;
        from_json(&graph)
    }

    /// The history of the graph, oldest first.
    pub fn revisions(&self, project: ProjectId) -> Result<Vec<Revision>> {
        let sql = format!(
            "SELECT number, author, reason, causes, edits, created_at, {ACCEPTED_BY_ARCHITECT}
             FROM revisions WHERE project_id = ?1 ORDER BY number"
        );
        let mut query = self.db.prepare(&sql)?;
        let mut rows = query.query([project.0])?;
        let mut revisions = Vec::new();
        while let Some(row) = rows.next()? {
            revisions.push(Revision {
                number: row.get("number")?,
                author: author(row)?,
                reason: row.get("reason")?,
                causes: causes(row)?,
                edits: from_json(&row.get::<_, String>("edits")?)?,
                accepted_by_architect: row.get("accepted_by_architect")?,
                at: row.get("created_at")?,
            });
        }
        Ok(revisions)
    }

    pub fn progress(&self, project: ProjectId) -> Result<HashMap<TaskId, Progress>> {
        progress(&self.db, project)
    }

    pub fn work_states(&self, project: ProjectId) -> Result<WorkStates> {
        work_states(&self.db, project)
    }

    /// The newest assignment of each task that ever had one, unless it was merged without that
    /// task.
    pub fn task_assignments(&self, project: ProjectId) -> Result<HashMap<TaskId, AssignmentId>> {
        let sql = format!(
            "SELECT t.id, a.id FROM tasks t JOIN assignments a ON a.id = t.assignment_id
             WHERE t.project_id = ?1 AND NOT {OPEN_AGAIN}"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], |row| {
            Ok((TaskId(row.get(0)?), AssignmentId(row.get(1)?)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The commits with finished work, and their tasks. They need not be merged.
    pub fn finished_work(&self, project: ProjectId) -> Result<HashMap<String, Vec<TaskId>>> {
        let sql = format!(
            "SELECT a.work_commit, t.id FROM assignments a
             JOIN tasks t ON t.assignment_id = a.id
             WHERE a.project_id = ?1 AND a.work_commit IS NOT NULL AND NOT {OPEN_AGAIN}
             ORDER BY t.id"
        );
        let mut query = self.db.prepare(&sql)?;
        let mut rows = query.query([project.0])?;
        let mut finished: HashMap<_, Vec<_>> = HashMap::new();
        while let Some(row) = rows.next()? {
            let tasks = finished.entry(row.get(0)?).or_default();
            tasks.push(TaskId(row.get(1)?));
        }
        Ok(finished)
    }

    /// Applies a change, or keeps it for the user if it needs approval.
    pub fn change(&mut self, change: &Change<'_>) -> Result<Decision> {
        let transaction = self.db.transaction()?;
        let (revision, graph) = newest(&transaction, change.project)?;
        if change.base != revision {
            return Err(Error(format!(
                "the graph has changed since revision {base}. Read revision {revision} first: \
                 read_history with since: {base} returns only what changed",
                base = change.base
            )));
        }
        let next = apply(
            &transaction,
            change.project,
            &graph,
            change.edits,
            change.author,
        )?;
        if change.author == Author::User || !change.edits.iter().any(Edit::needs_approval) {
            let revision = add_revision(&transaction, change, &next)?;
            transaction.commit()?;
            return Ok(Decision::Applied(revision));
        }
        // It would work, but the user decides. Undo it, which also frees the new numbers.
        transaction.rollback()?;
        self.db.execute(
            "INSERT INTO proposals (project_id, author, run_id, reason, edits, created_at, causes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                change.project.0,
                change.author.as_str(),
                change.run.map(|run| run.0),
                change.reason,
                to_json(change.edits),
                now(),
                causes_json(change.causes)
            ],
        )?;
        let id = ProposalId(self.db.last_insert_rowid());
        Ok(Decision::NeedsApproval(id))
    }

    /// Changes that wait for the user, oldest first. Each comes with the graph that it would
    /// lead to now, or the reason why it does not fit any more.
    pub fn proposals(&mut self, project: ProjectId) -> Result<Vec<Proposal>> {
        let transaction = self.db.transaction()?;
        let (revision, graph) = newest(&transaction, project)?;
        let mut proposals = Vec::new();
        {
            let sql =
                "SELECT * FROM proposals WHERE project_id = ?1 AND state = 'open' ORDER BY id";
            let mut query = transaction.prepare(sql)?;
            let mut rows = query.query([project.0])?;
            while let Some(row) = rows.next()? {
                let edits: Vec<Edit> = from_json(&row.get::<_, String>("edits")?)?;
                proposals.push(Proposal {
                    id: ProposalId(row.get("id")?),
                    author: author(row)?,
                    reason: row.get("reason")?,
                    causes: causes(row)?,
                    created_at: Some(row.get("created_at")?),
                    revision,
                    result: Err(String::new()),
                    edits,
                });
            }
        }
        for proposal in &mut proposals {
            let result = apply(
                &transaction,
                project,
                &graph,
                &proposal.edits,
                proposal.author,
            );
            proposal.result = result.map_err(|error| error.0);
        }
        transaction.rollback()?;
        Ok(proposals)
    }

    /// Refuses edits that do not fit the newest graph, and changes nothing.
    pub(super) fn would_apply(
        &mut self,
        project: ProjectId,
        edits: &[Edit],
        author: Author,
    ) -> Result<()> {
        let transaction = self.db.transaction()?;
        let (_, graph) = newest(&transaction, project)?;
        apply(&transaction, project, &graph, edits, author)?;
        transaction.rollback()?;
        Ok(())
    }

    /// Applies a proposal that the user saw on top of `revision`.
    pub fn accept(
        &mut self,
        id: ProposalId,
        revision: i64,
        by: DecidedBy<'_>,
    ) -> Result<(ProjectId, i64)> {
        let transaction = self.db.transaction()?;
        let sql = "SELECT * FROM proposals WHERE id = ?1 AND state = 'open'";
        let found = transaction.query_row(sql, [id.0], |row| {
            Ok((
                ProjectId(row.get("project_id")?),
                row.get::<_, String>("author")?,
                row.get::<_, Option<i64>>("run_id")?,
                row.get::<_, String>("reason")?,
                row.get::<_, String>("edits")?,
                row.get::<_, Option<String>>("causes")?,
            ))
        });
        let (project, author, run, reason, edits, causes) =
            found.optional()?.ok_or_else(decided)?;
        let causes = read_causes(causes)?;
        let edits: Vec<Edit> = from_json(&edits)?;
        let (current, graph) = newest(&transaction, project)?;
        if current != revision {
            return Err(Error(
                "the graph has changed. Look at the proposal again".into(),
            ));
        }
        let author = known_author(&author)?;
        let next = apply(&transaction, project, &graph, &edits, author)?;
        let change = Change {
            project,
            base: revision,
            edits: &edits,
            reason: &reason,
            author,
            run: run.map(RunId),
            causes: &causes,
        };
        let number = add_revision(&transaction, &change, &next)?;
        let sql = "UPDATE proposals SET state = 'accepted', revision = ?2 WHERE id = ?1";
        transaction.execute(sql, [id.0, number])?;
        handed_over::decided(&transaction, id, "accepted", by)?;
        transaction.commit()?;
        Ok((project, number))
    }

    pub fn reject(
        &mut self,
        id: ProposalId,
        comment: &str,
        by: DecidedBy<'_>,
    ) -> Result<ProjectId> {
        let transaction = self.db.transaction()?;
        let sql = "UPDATE proposals SET state = 'rejected', comment = ?2
                   WHERE id = ?1 AND state = 'open' RETURNING project_id";
        let row = transaction.query_row(sql, params![id.0, comment], |row| row.get(0));
        let project = row.optional()?.map(ProjectId).ok_or_else(decided)?;
        handed_over::decided(&transaction, id, "rejected", by)?;
        transaction.commit()?;
        Ok(project)
    }

    pub fn project_of_proposal(&self, id: ProposalId) -> Result<ProjectId> {
        let sql = "SELECT project_id FROM proposals WHERE id = ?1";
        let row = self.db.query_row(sql, [id.0], |row| row.get(0));
        Ok(ProjectId(row?))
    }

    /// Adds a task that the user wrote and gives it to a worker.
    pub fn add_task(
        &mut self,
        project: ProjectId,
        title: &str,
        description: &str,
        approaches: ApproachSetting,
    ) -> Result<AssignmentId> {
        let transaction = self.db.transaction()?;
        let (base, graph) = newest(&transaction, project)?;
        let edits = [Edit::AddTask {
            key: "task".into(),
            milestone: None,
            title: title.into(),
            description: description.into(),
            depends_on: Vec::new(),
        }];
        let next = apply(&transaction, project, &graph, &edits, Author::User)?;
        let task = next.tasks.last().expect("a task was added").id;
        let change = Change {
            project,
            base,
            edits: &edits,
            reason: "Written by hand",
            author: Author::User,
            run: None,
            causes: &[],
        };
        add_revision(&transaction, &change, &next)?;
        let id = assign(&transaction, project, &next, task, approaches)?;
        transaction.commit()?;
        Ok(id)
    }

    /// Moves a task for the user. Returns what was done in words, or nothing if the task was
    /// already there.
    pub fn move_task(
        &mut self,
        project: ProjectId,
        task: TaskId,
        before: Option<TaskId>,
    ) -> Result<Option<String>> {
        let edit = Edit::MoveTask {
            task: Reference::Id(task.0),
            before: before.map(|before| Reference::Id(before.0)),
        };
        self.choose(project, edit, |graph| match before {
            Some(before) => {
                let before = name(graph, before);
                format!("moved {} before {before}", name_moved(graph, task))
            }
            None => format!("moved {} to the end", name_moved(graph, task)),
        })
    }

    /// Puts a task on hold for the user, or changes the reason.
    pub fn hold_task(
        &mut self,
        project: ProjectId,
        task: TaskId,
        reason: &str,
    ) -> Result<Option<String>> {
        let edit = Edit::HoldTask {
            task: Reference::Id(task.0),
            reason: reason.into(),
        };
        self.choose(project, edit, |graph| {
            let reason = graph.task(task).and_then(|task| task.on_hold.as_deref());
            let on_hold = on_hold(reason.unwrap_or_default());
            format!("put {} {on_hold}", name(graph, task))
        })
    }

    pub fn release_task(&mut self, project: ProjectId, task: TaskId) -> Result<Option<String>> {
        let edit = Edit::ReleaseTask {
            task: Reference::Id(task.0),
        };
        self.choose(project, edit, |graph| {
            format!("released {}", name(graph, task))
        })
    }

    /// Chooses an offered model for a task, or without a name the setting for workers.
    pub fn choose_model(
        &mut self,
        project: ProjectId,
        task: TaskId,
        model: Option<String>,
    ) -> Result<Option<String>> {
        let what = match &model {
            Some(name) => format!("the model {name}"),
            None => "the default model".into(),
        };
        let task_id = task;
        let task = Reference::Id(task.0);
        self.choose(project, Edit::SetModel { task, model }, |graph| {
            format!("chose {what} for {}", name(graph, task_id))
        })
    }

    /// Decides for the user whether the worker of a task shows its approach first.
    pub fn set_approach_first(
        &mut self,
        project: ProjectId,
        task: TaskId,
        is_wanted: bool,
    ) -> Result<Option<String>> {
        let edit = Edit::SetApproachFirst {
            task: Reference::Id(task.0),
            is_wanted,
        };
        self.choose(project, edit, |graph| {
            let name = name(graph, task);
            match is_wanted {
                true => format!("asked for an approach before the work on {name}"),
                false => format!("let {name} start without an approach"),
            }
        })
    }

    /// Dissolves the group of a task for the user.
    pub fn ungroup_tasks(&mut self, project: ProjectId, task: TaskId) -> Result<Option<String>> {
        let (_, graph) = self.graph(project)?;
        let tasks = graph.group_of(task).map(|group| listed(&group.tasks));
        let edit = Edit::UngroupTasks {
            task: Reference::Id(task.0),
        };
        self.choose(project, edit, |_| {
            let tasks = tasks.unwrap_or_default();
            format!("dissolved the group of tasks {tasks}")
        })
    }

    /// Makes an edit for the user on top of the newest graph, whatever changed since they saw it.
    /// `describe` says what was done, given the new graph. Returns that text, or nothing if the
    /// edit changes nothing.
    pub(super) fn choose(
        &mut self,
        project: ProjectId,
        edit: Edit,
        describe: impl FnOnce(&Graph) -> String,
    ) -> Result<Option<String>> {
        let transaction = self.db.transaction()?;
        let (base, graph) = newest(&transaction, project)?;
        let edits = [edit];
        let next = apply(&transaction, project, &graph, &edits, Author::User).map_err(|error| {
            // The user made no list of edits.
            Error(error.0.trim_start_matches("edit 1: ").into())
        })?;
        if next == graph {
            return Ok(None);
        }
        let done = describe(&next);
        let mut reason = done.clone();
        reason[..1].make_ascii_uppercase();
        let change = Change {
            project,
            base,
            edits: &edits,
            reason: &reason,
            author: Author::User,
            run: None,
            causes: &[],
        };
        add_revision(&transaction, &change, &next)?;
        transaction.commit()?;
        Ok(Some(done))
    }

    /// The reasons of the revisions in which the user moved a task, put it on hold, released it,
    /// changed its images, chose its model or whether it needs an approach, or dissolved its group,
    /// and which the planner does not know yet, oldest first. Like messages, they count as known once
    /// a turn that began after them has completed. Rejected work is left out, although its tasks are
    /// put on hold, because the planner gets a message about it.
    pub fn unread_choices(&self, project: ProjectId) -> Result<Vec<String>> {
        let sql = "SELECT reason, edits FROM revisions
                   WHERE project_id = ?1 AND author = 'user' AND created_at >= coalesce(
                       (SELECT started_at FROM runs
                        WHERE planner_of = ?1 AND idea_id IS NULL AND NOT is_architect
                            AND ending = ?2
                        ORDER BY id DESC LIMIT 1), 0)
                   ORDER BY number";
        let mut query = self.db.prepare(sql)?;
        let completed = format!("{:?}", RunEnd::Incomplete);
        let mut rows = query.query(params![project.0, completed])?;
        let mut choices = Vec::new();
        while let Some(row) = rows.next()? {
            let edits: Vec<Edit> = from_json(&row.get::<_, String>("edits")?)?;
            let is_choice = |edit: &Edit| {
                use Edit::{
                    HoldTask, MoveTask, ReleaseTask, SetApproachFirst, SetImages, SetModel,
                    UngroupTasks,
                };
                matches!(
                    edit,
                    MoveTask { .. }
                        | HoldTask { .. }
                        | ReleaseTask { .. }
                        | SetImages { .. }
                        | SetModel { .. }
                        | SetApproachFirst { .. }
                        | UngroupTasks { .. }
                )
            };
            let reason: String = row.get("reason")?;
            if edits.iter().any(is_choice) && !reason.starts_with(REJECTED) {
                choices.push(reason);
            }
        }
        Ok(choices)
    }

    /// Creates an assignment for a task that is ready, and for all others of its group. `approaches`
    /// is the user's setting. If a session of finished work fits, the new work takes it over. That
    /// needs `settings`, those of the agent that will do it.
    pub fn assign(
        &mut self,
        project: ProjectId,
        task: TaskId,
        approaches: ApproachSetting,
        settings: Option<&str>,
    ) -> Result<AssignmentId> {
        let transaction = self.db.transaction()?;
        let (_, graph) = newest(&transaction, project)?;
        let id = assign(&transaction, project, &graph, task, approaches)?;
        if let Some(settings) = settings {
            let earlier = earlier(&transaction, project)?;
            if let Some(work) = reuse::choose(&graph, task, settings, now(), &earlier) {
                take_session(&transaction, id, work)?;
            }
        }
        transaction.commit()?;
        Ok(id)
    }

    /// What the worker of finished work has seen: the commit that it started from, if that is known,
    /// and the pair of commits between which its work lies now. It has not seen what is different
    /// between the first two.
    pub fn seen_by(&self, id: AssignmentId) -> Result<Option<(String, String, String)>> {
        let sql = "SELECT coalesce(read_base, base), base, coalesce(work_commit, base)
                   FROM assignments WHERE id = ?1 AND base IS NOT NULL";
        let seen = self.db.query_row(sql, [id.0], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        });
        Ok(seen.optional()?)
    }
}

/// All work of a project that still has its session, with the last run of that. A session that only
/// resolved conflicts is left out, because it does not know the task like the one that did it.
fn earlier(transaction: &Transaction<'_>, project: ProjectId) -> Result<Vec<Earlier>> {
    let mut query = transaction.prepare(
        "SELECT a.id, a.state, a.for_task, a.members, a.session, r.ended_at, r.largest_context,
             r.settings
         FROM assignments a
         JOIN runs r ON r.id = (SELECT max(id) FROM runs WHERE session = a.session)
         WHERE a.project_id = ?1 AND a.resolver IS NULL",
    )?;
    let mut rows = query.query([project.0])?;
    let mut earlier = Vec::new();
    while let Some(row) = rows.next()? {
        let state: String = row.get(1)?;
        let context: Option<i64> = row.get(6)?;
        earlier.push(Earlier {
            assignment: AssignmentId(row.get(0)?),
            state: AssignmentState::parse(&state).expect("the schema only allows known states"),
            tasks: usage::tasks(row.get(2)?, row.get(3)?)?,
            session: row.get(4)?,
            ended_at: row.get(5)?,
            context: context.map(|size| size as u64),
            settings: row.get(7)?,
        });
    }
    Ok(earlier)
}

/// Moves a session to new work, so that nothing else can take it.
fn take_session(transaction: &Transaction<'_>, id: AssignmentId, from: &Earlier) -> Result<()> {
    transaction.execute(
        "UPDATE assignments SET session = ?2, learned_from = ?3, is_new_to_session = 1,
             session_provider = (SELECT session_provider FROM assignments WHERE id = ?3)
         WHERE id = ?1",
        params![id.0, from.session, from.assignment.0],
    )?;
    let sql = "UPDATE assignments SET session = NULL WHERE id = ?1";
    transaction.execute(sql, [from.assignment.0])?;
    Ok(())
}

/// Whether the work `a` is merged, but its worker did not do the task `t`. That task is open again.
const OPEN_AGAIN: &str = "(a.state = 'done' AND EXISTS (
    SELECT 1 FROM json_each(a.members) member
    WHERE json_extract(member.value, '$.task') = t.id
        AND json_extract(member.value, '$.result') = 'not_done'))";

/// Makes all tasks of a cancelled assignment available again. They lose their specifications and
/// their group, because the daemon would otherwise start them again at once.
pub(super) fn reopen(transaction: &Transaction<'_>, assignment: AssignmentId) -> Result<()> {
    let tasks = tasks_of(transaction, assignment)?;
    let reason = format!("Work on {} was cancelled", numbered(&tasks));
    open_again(
        transaction,
        assignment,
        &tasks,
        &reason,
        Graph::dissolve,
        &[],
    )
}

/// How the reason of a revision begins in which the user rejected work. No other choice of the
/// user begins like this.
const REJECTED: &str = "Rejected the work on ";

/// Does the same as `reopen` for work that the user rejected, and puts its tasks on hold with the
/// reason in the same revision.
pub(super) fn reject(
    transaction: &Transaction<'_>,
    assignment: AssignmentId,
    reason: &str,
) -> Result<()> {
    let (_, graph) = newest(transaction, project_of(transaction, assignment)?)?;
    let mut tasks = tasks_of(transaction, assignment)?;
    // New commits on the main branch are not part of the plan.
    tasks.retain(|id| graph.task(*id).is_some());
    let hold = |id: &TaskId| Edit::HoldTask {
        task: Reference::Id(id.0),
        reason: reason.into(),
    };
    let holds: Vec<_> = tasks.iter().map(hold).collect();
    let mut text = format!("{REJECTED}{}", numbered(&tasks));
    if !reason.is_empty() {
        text += &format!(": {reason}");
    }
    open_again(
        transaction,
        assignment,
        &tasks,
        &text,
        Graph::dissolve,
        &holds,
    )
}

fn tasks_of(transaction: &Transaction<'_>, assignment: AssignmentId) -> Result<Vec<TaskId>> {
    let mut query = transaction.prepare("SELECT id FROM tasks WHERE assignment_id = ?1")?;
    let tasks = query.query_map([assignment.0], |row| Ok(TaskId(row.get(0)?)))?;
    Ok(tasks.collect::<rusqlite::Result<_>>()?)
}

fn project_of(transaction: &Transaction<'_>, assignment: AssignmentId) -> Result<ProjectId> {
    let sql = "SELECT project_id FROM assignments WHERE id = ?1";
    let project = transaction.query_row(sql, [assignment.0], |row| row.get(0))?;
    Ok(ProjectId(project))
}

/// Such as "task 5" or "tasks 1, 2 and 3".
pub(crate) fn numbered(tasks: &[TaskId]) -> String {
    match tasks {
        [task] => format!("task {}", task.0),
        tasks => format!("tasks {}", listed(tasks)),
    }
}

/// Makes the tasks of a merged group available again that were not done. The others stay together.
pub(super) fn reopen_undone(transaction: &Transaction<'_>, id: AssignmentId) -> Result<()> {
    let undone = members(transaction, id)?.into_iter();
    let undone = undone.filter(|member| member.result == Some(TaskResult::NotDone));
    let undone: Vec<_> = undone.map(|member| member.task).collect();
    let reason = format!("Not done with the rest of its group: {}", listed(&undone));
    open_again(transaction, id, &undone, &reason, Graph::leave_group, &[])
}

/// `edits` are made for the user after the tasks are open.
fn open_again(
    transaction: &Transaction<'_>,
    assignment: AssignmentId,
    tasks: &[TaskId],
    reason: &str,
    ungroup: fn(&mut Graph, TaskId),
    edits: &[Edit],
) -> Result<()> {
    if tasks.is_empty() {
        return Ok(());
    }
    let project = project_of(transaction, assignment)?;
    let (base, mut graph) = newest(transaction, project)?;
    let before = graph.clone();
    for id in tasks {
        ungroup(&mut graph, *id);
        if let Some(task) = graph.tasks.iter_mut().find(|task| task.id == *id) {
            task.remove_specification();
        }
    }
    if !edits.is_empty() {
        graph = apply(transaction, project, &graph, edits, Author::User)?;
    }
    if graph == before {
        return Ok(());
    }
    let change = Change {
        project,
        base,
        edits,
        reason,
        author: Author::User,
        run: None,
        causes: &[],
    };
    add_revision(transaction, &change, &graph)?;
    Ok(())
}

/// The tasks of a group, or nothing if the assignment has a single one.
fn members(transaction: &Transaction<'_>, id: AssignmentId) -> Result<Vec<Member>> {
    let sql = "SELECT members FROM assignments WHERE id = ?1";
    let members: String = transaction.query_row(sql, [id.0], |row| row.get(0))?;
    from_json(&members)
}

/// Keeps what a worker reported about each task of a group. Returns the summary, which begins with
/// these results, so that everybody who reads it sees them.
pub(super) fn set_results(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    results: &[Member],
    summary: &str,
) -> Result<String> {
    let mut members = members(transaction, id)?;
    if members.is_empty() {
        return Ok(summary.into());
    }
    let mut lines = Vec::new();
    for member in &mut members {
        if let Some(reported) = results.iter().find(|result| result.task == member.task) {
            *member = reported.clone();
        }
        let sql = "SELECT title FROM tasks WHERE id = ?1";
        let title: String = transaction.query_row(sql, [member.task.0], |row| row.get(0))?;
        let result = member.result.map(|result| result.to_string());
        let mut line = format!(
            "- #{} {title}: {}",
            member.task.0,
            result.unwrap_or_default()
        );
        // It has to stay one item of the list.
        let reason: Vec<_> = member.reason.split_whitespace().collect();
        if !reason.is_empty() {
            line += &format!(". {}", reason.join(" "));
        }
        lines.push(line);
    }
    let sql = "UPDATE assignments SET members = ?2 WHERE id = ?1";
    transaction.execute(sql, params![id.0, to_json(&members)])?;
    Ok(format!("{}\n\n{summary}", lines.join("\n")))
}

/// Gives a task to a new assignment, together with the others of its group.
fn assign(
    transaction: &Transaction<'_>,
    project: ProjectId,
    graph: &Graph,
    task: TaskId,
    approaches: ApproachSetting,
) -> Result<AssignmentId> {
    let group = graph.group_of(task);
    let all: Vec<_> = graph.together(task).iter().map(|task| task.id).collect();
    let together = graph.together(task).into_iter();
    let members = together.filter(|_| group.is_some()).map(|task| Member {
        task: task.id,
        result: None,
        reason: String::new(),
    });
    let members: Vec<_> = members.collect();
    transaction.execute(
        "INSERT INTO assignments (project_id, for_task, prompt, members, group_text, approach_first,
             created_at)
         VALUES (?1, ?2, '', ?3, ?4, ?5, ?6)",
        params![
            project.0,
            group.is_none().then_some(task.0),
            to_json(&members),
            group.map_or("", |group| &group.text),
            graph.needs_approach(&all, approaches),
            now()
        ],
    )?;
    let id = transaction.last_insert_rowid();
    let others = members.iter().map(|member| member.task);
    for task in others.chain(group.is_none().then_some(task)) {
        let sql = "UPDATE tasks SET assignment_id = ?2 WHERE id = ?1";
        transaction.execute(sql, [task.0, id])?;
    }
    Ok(AssignmentId(id))
}

pub(super) fn newest(db: &Connection, project: ProjectId) -> Result<(i64, Graph)> {
    let sql = "SELECT number, graph FROM revisions WHERE project_id = ?1
               ORDER BY number DESC LIMIT 1";
    let row = db.query_row(sql, [project.0], |row| {
        Ok((row.get(0)?, row.get::<_, String>(1)?))
    });
    match row.optional()? {
        Some((number, graph)) => Ok((number, from_json(&graph)?)),
        None => Ok((0, Graph::default())),
    }
}

fn progress(db: &Connection, project: ProjectId) -> Result<HashMap<TaskId, Progress>> {
    let states = work_states(db, project)?.into_iter();
    Ok(states
        .map(|(task, work)| (task, Progress::of(Some(work.state))))
        .collect())
}

fn work_states(db: &Connection, project: ProjectId) -> Result<WorkStates> {
    let sql = format!(
        "SELECT t.id, a.state, a.paused_by IS NOT NULL FROM tasks t JOIN assignments a ON a.id = t.assignment_id
         WHERE t.project_id = ?1 AND NOT {OPEN_AGAIN}"
    );
    let mut query = db.prepare(&sql)?;
    let rows = query.query_map([project.0], |row| {
        let state: String = row.get(1)?;
        let state = AssignmentState::parse(&state).expect("the schema only allows known states");
        let is_paused = row.get(2)?;
        Ok((TaskId(row.get(0)?), WorkState { state, is_paused }))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn apply(
    transaction: &Transaction<'_>,
    project: ProjectId,
    graph: &Graph,
    edits: &[Edit],
    author: Author,
) -> Result<Graph> {
    let progress = progress(transaction, project)?;
    let progress = |id| progress.get(&id).copied().unwrap_or(Progress::Open);
    let mut numbers = Rows {
        transaction,
        project,
        error: None,
    };
    let result = graph.apply(edits, author, &progress, &mut numbers);
    match numbers.error {
        Some(error) => Err(error.into()),
        None => result.map_err(Error),
    }
}

/// New tasks and milestones get their number from the database, so that it is never used twice.
struct Rows<'a> {
    transaction: &'a Transaction<'a>,
    project: ProjectId,
    error: Option<rusqlite::Error>,
}

impl Rows<'_> {
    fn insert(&mut self, sql: &str) -> i64 {
        if let Err(error) = self.transaction.execute(sql, [self.project.0, now()]) {
            self.error = Some(error);
        }
        self.transaction.last_insert_rowid()
    }
}

impl Numbers for Rows<'_> {
    fn task(&mut self) -> TaskId {
        // The title follows in `add_revision`.
        let sql = "INSERT INTO tasks (project_id, title, description, created_at)
                   VALUES (?1, '-', '', ?2)";
        TaskId(self.insert(sql))
    }

    fn milestone(&mut self) -> MilestoneId {
        let sql = "INSERT INTO milestones (project_id, created_at) VALUES (?1, ?2)";
        MilestoneId(self.insert(sql))
    }

    fn image(&mut self, id: ImageId) -> Option<Image> {
        let found = images::find(self.transaction, self.project, id);
        found.unwrap_or_else(|error| {
            self.error = Some(error);
            None
        })
    }
}

pub(super) fn add_revision(
    transaction: &Transaction<'_>,
    change: &Change<'_>,
    graph: &Graph,
) -> Result<i64> {
    // The planner may have been asked for a specification before the task was put on hold, and
    // then has to be asked again.
    let (_, before) = newest(transaction, change.project)?;
    let was_on_hold = |id| before.task(id).is_some_and(|task| task.on_hold.is_some());
    let released = |task: &&Task| task.on_hold.is_none() && was_on_hold(task.id);
    for task in graph.tasks.iter().filter(released) {
        let sql = "UPDATE tasks SET specification_requested = 0 WHERE id = ?1";
        transaction.execute(sql, [task.id.0])?;
    }
    let number = change.base + 1;
    transaction.execute(
        "INSERT INTO revisions (project_id, number, author, run_id, reason, edits, graph, created_at,
             causes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            change.project.0,
            number,
            change.author.as_str(),
            change.run.map(|run| run.0),
            change.reason,
            to_json(change.edits),
            to_json(graph),
            now(),
            causes_json(change.causes)
        ],
    )?;
    let mut update = transaction.prepare(
        "UPDATE tasks SET title = ?2, description = ?3,
             changed_at = CASE WHEN description = ?3 THEN changed_at ELSE ?4 END
         WHERE id = ?1",
    )?;
    for task in &graph.tasks {
        // The specification is what a worker gets. It includes the description.
        let text = task.specification.as_ref().unwrap_or(&task.description);
        update.execute(params![task.id.0, task.title, text, now()])?;
    }
    Ok(number)
}

pub(super) fn name(graph: &Graph, id: TaskId) -> String {
    let title = graph.task(id).map_or("", |task| &task.title);
    format!("task {} ({title})", id.0)
}

/// What moves with a task: all of its group.
fn name_moved(graph: &Graph, id: TaskId) -> String {
    match graph.group_of(id) {
        Some(group) => format!("tasks {}", listed(&group.tasks)),
        None => name(graph, id),
    }
}

pub(super) fn author(row: &Row<'_>) -> Result<Author> {
    known_author(&row.get::<_, String>("author")?)
}

/// The causes of a revision or a proposal. Those from before have none.
pub(super) fn causes(row: &Row<'_>) -> Result<Vec<Cause>> {
    read_causes(row.get("causes")?)
}

fn read_causes(text: Option<String>) -> Result<Vec<Cause>> {
    text.map_or_else(|| Ok(Vec::new()), |text| from_json(&text))
}

fn causes_json(causes: &[Cause]) -> Option<String> {
    (!causes.is_empty()).then(|| to_json(causes))
}

fn known_author(name: &str) -> Result<Author> {
    Author::parse(name).ok_or_else(|| Error(format!("unknown author {name}")))
}

pub(super) fn decided() -> Error {
    Error("this proposal was already decided".into())
}

fn to_json(value: &(impl serde::Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("a graph is valid JSON")
}

pub(super) fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T> {
    serde_json::from_str(text)
        .map_err(|error| Error(format!("the stored plan is damaged: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::assignment::Outcome;
    use choreographer_core::protocol::{Speaker, WorkerCall};
    use choreographer_core::scheduler;
    use choreographer_core::usage::RunKind;
    use std::path::Path;

    struct Plan {
        _temp: tempfile::TempDir,
        store: Store,
        project: ProjectId,
    }

    impl Plan {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(&temp.path().join("test.db")).unwrap();
            let project = store.project_at(Path::new("/project")).unwrap().id;
            Self {
                _temp: temp,
                store,
                project,
            }
        }

        fn change(&mut self, author: Author, base: i64, edits: &[Edit]) -> Result<Decision> {
            let project = self.project;
            let reason = "because";
            self.store.change(&Change {
                project,
                base,
                edits,
                reason,
                author,
                run: None,
                causes: &[],
            })
        }

        fn titles(&self) -> Vec<String> {
            let (_, graph) = self.store.graph(self.project).unwrap();
            graph.tasks.into_iter().map(|task| task.title).collect()
        }
    }

    fn add(title: &str) -> Edit {
        Edit::AddTask {
            key: title.into(),
            milestone: None,
            title: title.into(),
            description: "What".into(),
            depends_on: Vec::new(),
        }
    }

    fn specify(task: i64) -> Edit {
        Edit::SetSpecification {
            task: Reference::Id(task),
            specification: "How".into(),
            paths: vec!["src".into()],
            agent_review: false,
            model: None,
            approach_first: None,
        }
    }

    #[test]
    fn a_plan_by_an_agent_waits_for_the_user() {
        let mut plan = Plan::new();
        let decision = plan
            .change(Author::Planner, 0, &[add("a"), add("b")])
            .unwrap();
        let Decision::NeedsApproval(id) = decision else {
            panic!("{decision:?}");
        };
        assert!(plan.titles().is_empty());
        let proposals = plan.store.proposals(plan.project).unwrap();
        assert_eq!(proposals[0].result.as_ref().unwrap().tasks.len(), 2);

        plan.store.accept(id, 0, DecidedBy::User).unwrap();
        assert_eq!(plan.titles(), ["a", "b"]);
        assert!(plan.store.accept(id, 1, DecidedBy::User).is_err());
        assert!(plan.store.proposals(plan.project).unwrap().is_empty());
        // The author stays known, although the user accepted it.
        assert_eq!(
            plan.store.revisions(plan.project).unwrap()[0].author,
            Author::Planner
        );
    }

    #[test]
    fn a_specification_is_applied_at_once() {
        let mut plan = Plan::new();
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        let decision = plan.change(Author::Planner, 1, &[specify(1)]).unwrap();
        assert_eq!(decision, Decision::Applied(2));
    }

    #[test]
    fn changes_to_an_old_revision_are_refused() {
        let mut plan = Plan::new();
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        let refused = plan.change(Author::User, 0, &[add("b")]).unwrap_err();
        assert!(refused.0.contains("read_history with since: 0"));
        let decision = plan.change(Author::Mcp, 1, &[add("c")]).unwrap();
        let Decision::NeedsApproval(id) = decision else {
            panic!("{decision:?}");
        };
        plan.change(Author::User, 1, &[add("d")]).unwrap();
        assert!(
            plan.store.accept(id, 1, DecidedBy::User).is_err(),
            "the user saw another graph"
        );
        plan.store.accept(id, 2, DecidedBy::User).unwrap();
        assert_eq!(plan.titles(), ["a", "d", "c"]);
    }

    #[test]
    fn a_proposal_that_does_not_fit_any_more_says_why() {
        let mut plan = Plan::new();
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        let remove = Edit::RemoveTask {
            task: Reference::Id(1),
        };
        plan.change(Author::Planner, 1, std::slice::from_ref(&remove))
            .unwrap();
        plan.change(Author::User, 1, &[remove]).unwrap();
        let proposals = plan.store.proposals(plan.project).unwrap();
        assert_eq!(
            proposals[0].result,
            Err("edit 1: there is no task 1".into())
        );
        plan.store
            .reject(proposals[0].id, "outdated", DecidedBy::User)
            .unwrap();
        assert!(plan.store.proposals(plan.project).unwrap().is_empty());
    }

    #[test]
    fn numbers_are_never_reused_and_old_revisions_stay() {
        let mut plan = Plan::new();
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        let remove = Edit::RemoveTask {
            task: Reference::Id(1),
        };
        plan.change(Author::User, 1, &[remove, add("b")]).unwrap();
        let (_, graph) = plan.store.graph(plan.project).unwrap();
        assert_eq!(graph.tasks[0].id, TaskId(2));
        let first = plan.store.graph_at(plan.project, 1).unwrap();
        assert_eq!(first.tasks[0].title, "a");
        assert!(plan.store.graph_at(plan.project, 3).is_err());
    }

    #[test]
    fn cancelled_work_can_be_planned_again_but_does_not_restart() {
        let mut plan = Plan::new();
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        plan.change(Author::Planner, 1, &[specify(1)]).unwrap();
        let id = plan
            .store
            .assign(plan.project, TaskId(1), Default::default(), None)
            .unwrap();
        assert_eq!(plan.store.assignment(id).unwrap().description, "How");
        assert!(plan.change(Author::Planner, 2, &[specify(1)]).is_err());

        plan.store.cancel(id).unwrap();
        let (revision, graph) = plan.store.graph(plan.project).unwrap();
        assert_eq!(graph.tasks[0].specification, None);
        assert!(graph.tasks[0].paths.is_empty());
        plan.change(Author::Planner, revision, &[specify(1)])
            .unwrap();
    }

    #[test]
    fn a_move_by_the_user_becomes_a_revision_that_survives_reopening() {
        let mut plan = Plan::new();
        let project = plan.project;
        plan.change(Author::User, 0, &[add("a"), add("b"), add("c")])
            .unwrap();
        let mut moved = |task, before: Option<i64>| {
            let store = &mut plan.store;
            store.move_task(project, TaskId(task), before.map(TaskId))
        };
        let up = moved(3, Some(1)).unwrap();
        assert_eq!(up.as_deref(), Some("moved task 3 (c) before task 1 (a)"));
        // It is already there.
        assert_eq!(moved(3, Some(1)).unwrap(), None);
        assert_eq!(moved(2, None).unwrap(), None);
        let down = moved(1, None).unwrap();
        assert_eq!(down.as_deref(), Some("moved task 1 (a) to the end"));
        let error = moved(1, Some(1)).unwrap_err();
        assert_eq!(error.0, "task 1 cannot be placed before itself");
        assert!(moved(1, Some(9)).is_err());

        plan.store = Store::open(&plan._temp.path().join("test.db")).unwrap();
        assert_eq!(plan.titles(), ["c", "b", "a"]);
        let revisions = plan.store.revisions(project).unwrap();
        let moves: Vec<_> = revisions[1..]
            .iter()
            .map(|revision| (revision.number, revision.author, &*revision.reason))
            .collect();
        let expected = [
            (2, Author::User, "Moved task 3 (c) before task 1 (a)"),
            (3, Author::User, "Moved task 1 (a) to the end"),
        ];
        assert_eq!(moves, expected);
    }

    #[test]
    fn a_move_is_unread_until_a_later_turn_completed() {
        let mut plan = Plan::new();
        let project = plan.project;
        plan.store.say(project, Speaker::User, "Hello").unwrap();
        plan.change(Author::User, 0, &[add("a"), add("b")]).unwrap();
        // The times of a move and a turn are compared, so they must differ.
        let pause = || std::thread::sleep(std::time::Duration::from_millis(5));
        let turn = |store: &mut Store, end: RunEnd| {
            pause();
            let run = store.start_planner_run(project, &[]).unwrap();
            pause();
            // This happens while the planner is busy.
            let (_, graph) = store.graph(project).unwrap();
            let last = graph.tasks[1].id;
            let first = graph.tasks[0].id;
            store.move_task(project, last, Some(first)).unwrap();
            store
                .end_planner_run(run, project, &end, None, None)
                .unwrap();
        };
        assert!(plan.store.unread_choices(project).unwrap().is_empty());
        plan.store.move_task(project, TaskId(1), None).unwrap();
        let moves = plan.store.unread_choices(project).unwrap();
        assert_eq!(moves, ["Moved task 1 (a) to the end"]);
        turn(&mut plan.store, RunEnd::Interrupted);
        assert_eq!(plan.store.unread_choices(project).unwrap().len(), 2);
        turn(&mut plan.store, RunEnd::Incomplete);
        let moves = plan.store.unread_choices(project).unwrap();
        assert_eq!(moves, ["Moved task 2 (b) before task 1 (a)"]);
        // The planner does not hear about it in a run for the handover.
        pause();
        let run = plan.store.start_handover(project).unwrap();
        assert!(plan.store.is_handover(run).unwrap());
        let (end, text) = (RunEnd::Incomplete, Some("Notes"));
        let ended = plan.store.end_handover(run, project, &end, text, None);
        ended.unwrap();
        assert_eq!(plan.store.unread_choices(project).unwrap(), moves);
    }

    #[test]
    fn the_user_puts_tasks_on_hold_and_releases_them() {
        let mut plan = Plan::new();
        let project = plan.project;
        plan.change(Author::User, 0, &[add("a"), add("b")]).unwrap();
        plan.change(Author::Planner, 1, &[specify(1)]).unwrap();
        let old = plan.store.graph(project).unwrap().1;
        let store = &mut plan.store;
        let held = store.hold_task(project, TaskId(1), " later ").unwrap();
        assert_eq!(held.as_deref(), Some("put task 1 (a) on hold: later"));
        // Nothing changes.
        let task = TaskId(1);
        assert_eq!(store.hold_task(project, task, "later").unwrap(), None);
        assert_eq!(store.release_task(project, TaskId(2)).unwrap(), None);
        let held = store.hold_task(project, TaskId(2), "").unwrap();
        assert_eq!(held.as_deref(), Some("put task 2 (b) on hold"));

        plan.store = Store::open(&plan._temp.path().join("test.db")).unwrap();
        let store = &mut plan.store;
        let graph = store.graph(project).unwrap().1;
        assert_eq!(graph.tasks[0].on_hold.as_deref(), Some("later"));
        for task in [1, 2] {
            store.release_task(project, TaskId(task)).unwrap();
        }
        assert_eq!(store.graph(project).unwrap().1, old);
        let expected = [
            "Put task 1 (a) on hold: later",
            "Put task 2 (b) on hold",
            "Released task 1 (a)",
            "Released task 2 (b)",
        ];
        let revisions = store.revisions(project).unwrap();
        let revisions = revisions[2..].iter();
        assert!(revisions.clone().all(|r| r.author == Author::User));
        let reasons: Vec<_> = revisions.map(|r| (r.number, &*r.reason)).collect();
        assert!(reasons.iter().copied().eq((3..).zip(expected)));
        assert_eq!(store.unread_choices(project).unwrap(), expected);

        store
            .assign(project, TaskId(1), Default::default(), None)
            .unwrap();
        let error = store.hold_task(project, TaskId(1), "").unwrap_err();
        assert!(error.0.starts_with("task 1 was already given"), "{error}");
    }

    #[test]
    fn a_released_task_can_be_specified_again() {
        let mut plan = Plan::new();
        let project = plan.project;
        plan.change(Author::User, 0, &[add("a"), add("b")]).unwrap();
        let both = [TaskId(1), TaskId(2)];
        plan.store.start_planner_run(project, &both).unwrap();
        plan.store.hold_task(project, TaskId(1), "").unwrap();
        let requested =
            |plan: &Plan| both.map(|id| plan.store.specification_requested(id).unwrap());
        assert_eq!(requested(&plan), [true, true]);
        let task = Reference::Id(1);
        let release = [Edit::ReleaseTask { task }];
        plan.change(Author::Planner, 2, &release).unwrap();
        assert_eq!(requested(&plan), [false, true]);
    }

    #[test]
    fn an_old_plan_without_holds_can_still_be_used() {
        let mut plan = Plan::new();
        let project = plan.project;
        plan.change(Author::User, 0, &[add("a")]).unwrap();
        let graph = r#"{"milestones":[],"tasks":[{"id":1,"milestone":null,"title":"a",
            "description":"","specification":null,"depends_on":[]}]}"#;
        plan.store
            .db
            .execute("UPDATE revisions SET graph = ?1", [graph])
            .unwrap();
        assert_eq!(plan.store.revisions(project).unwrap().len(), 1);
        assert_eq!(plan.store.graph(project).unwrap().1.tasks[0].on_hold, None);
        plan.store.hold_task(project, TaskId(1), "later").unwrap();
        let graph = plan.store.graph(project).unwrap().1;
        assert_eq!(graph.tasks[0].on_hold.as_deref(), Some("later"));
    }

    #[test]
    fn a_task_by_hand_is_part_of_the_graph() {
        let mut plan = Plan::new();
        plan.store
            .add_task(plan.project, "By hand", "Details", Default::default())
            .unwrap();
        assert_eq!(plan.titles(), ["By hand"]);
        let progress = plan.store.progress(plan.project).unwrap();
        assert_eq!(progress[&TaskId(1)], Progress::Assigned);
    }

    fn group(tasks: &[i64]) -> Edit {
        Edit::GroupTasks {
            tasks: tasks.iter().copied().map(Reference::Id).collect(),
            text: "About all".into(),
        }
    }

    impl Plan {
        /// Tasks 1 to 3 are a group, and 4 needs 3. The work on the group has begun.
        fn with_group() -> (Self, AssignmentId) {
            let mut plan = Self::new();
            let mut last = add("d");
            if let Edit::AddTask { depends_on, .. } = &mut last {
                depends_on.push(Reference::Key("c".into()));
            }
            let edits = [add("a"), add("b"), add("c"), last, group(&[1, 2, 3])];
            plan.change(Author::User, 0, &edits).unwrap();
            let specify = [specify(1), specify(2), specify(3), specify(4)];
            plan.change(Author::Planner, 1, &specify).unwrap();
            let id = plan
                .store
                .assign(plan.project, TaskId(2), Default::default(), None)
                .unwrap();
            (plan, id)
        }

        fn graph(&self) -> Graph {
            self.store.graph(self.project).unwrap().1
        }

        fn progress_of(&self, tasks: &[i64]) -> Vec<Progress> {
            let progress = self.store.progress(self.project).unwrap();
            let of = |id: &i64| progress.get(&TaskId(*id)).copied();
            tasks
                .iter()
                .map(|id| of(id).unwrap_or(Progress::Open))
                .collect()
        }

        /// The tasks that have a specification.
        fn specified(&self) -> Vec<i64> {
            let graph = self.graph();
            let tasks = graph
                .tasks
                .iter()
                .filter(|task| task.specification.is_some());
            tasks.map(|task| task.id.0).collect()
        }
    }

    #[test]
    fn a_run_for_a_group_belongs_to_all_its_tasks_also_after_a_cancellation() {
        let (mut plan, id) = Plan::with_group();
        let run = plan.store.start_run(id, RunKind::Work).unwrap();
        let end = RunEnd::Interrupted;
        plan.store.end_run(run, &end, None, None).unwrap();
        plan.store.cancel(id).unwrap();
        plan.change(Author::Planner, 3, &[specify(1)]).unwrap();
        let again = plan
            .store
            .assign(plan.project, TaskId(1), Default::default(), None)
            .unwrap();
        plan.store.start_run(again, RunKind::Work).unwrap();
        let runs = plan.store.token_runs(plan.project).unwrap();
        let tasks: Vec<_> = runs.into_iter().map(|run| run.tasks).collect();
        assert_eq!(
            tasks,
            [vec![TaskId(1), TaskId(2), TaskId(3)], vec![TaskId(1)]]
        );
    }

    #[test]
    fn what_was_not_done_with_its_group_opens_again() {
        let (mut plan, id) = Plan::with_group();
        let work = plan.store.assignment(id).unwrap();
        assert_eq!(work.shown.title, "a, and 2 more");
        assert!(
            work.description
                .starts_with("About all\n\n# Task 1: a\n\nHow\n\n# Task 2: b")
        );
        assert_eq!(
            plan.progress_of(&[1, 2, 3, 4]),
            [
                Progress::Assigned,
                Progress::Assigned,
                Progress::Assigned,
                Progress::Open
            ]
        );

        let result = |task, result, reason: &str| Member {
            task: TaskId(task),
            result: Some(result),
            reason: reason.into(),
        };
        let report = WorkerCall::SubmitWork {
            outcome: Outcome::Research,
            summary: "Report".into(),
            commit_text: None,
            decision: None,
            tasks: vec![
                result(3, TaskResult::NotDone, "No\naccess"),
                result(1, TaskResult::Done, ""),
                result(2, TaskResult::NotNecessary, ""),
            ],
        };
        let run = plan.store.start_run(id, RunKind::Work).unwrap();
        plan.store.set_run_session(run, Some("s")).unwrap();
        let end = RunEnd::Submitted;
        plan.store
            .end_run(run, &end, Some(&report), Some(1.0))
            .unwrap();

        let work = plan.store.assignment(id).unwrap().shown;
        let summary = "- #1 a: done\n- #2 b: not necessary\n- #3 c: not done. No access\n\nReport";
        assert_eq!(work.summary.as_deref(), Some(summary));
        assert_eq!(
            plan.progress_of(&[1, 2, 3, 4]),
            [
                Progress::Satisfied,
                Progress::Satisfied,
                Progress::Open,
                Progress::Open
            ]
        );
        assert_eq!(plan.specified(), [1, 2, 4]);
        let graph = plan.graph();
        assert_eq!(graph.groups[0].tasks, [TaskId(1), TaskId(2)].into());
        let states = plan.store.work_states(plan.project).unwrap();
        assert!(
            scheduler::startable(&graph, &states).is_empty(),
            "4 waits for 3"
        );
        // The group has cost this once, and is found once.
        let usage = plan.store.project_usage(plan.project).unwrap();
        assert_eq!(usage.total.to_string(), "$1.00");
        assert_eq!(plan.store.assignments(plan.project).unwrap().len(), 1);
        let found = plan.store.search(plan.project, "necessary").unwrap();
        assert_eq!(found.len(), 1);

        // The next attempt is work of its own, and the group keeps what it did.
        let next = plan
            .store
            .assign(plan.project, TaskId(3), Default::default(), None)
            .unwrap();
        assert!(plan.store.assignment(next).unwrap().shown.group.is_empty());
        assert_eq!(plan.store.assignment(id).unwrap().shown, work);
        assert_eq!(
            plan.store.search(plan.project, "necessary").unwrap().len(),
            1
        );
    }

    #[test]
    fn a_cancelled_group_is_dissolved_and_nothing_starts_again() {
        let (mut plan, id) = Plan::with_group();
        plan.store.cancel(id).unwrap();
        assert_eq!(plan.progress_of(&[1, 2, 3]), [Progress::Open; 3]);
        assert_eq!(plan.specified(), [4]);
        assert!(plan.graph().groups.is_empty());
        let revisions = plan.store.revisions(plan.project).unwrap();
        let reason = &revisions.last().unwrap().reason;
        assert_eq!(reason, "Work on tasks 1, 2 and 3 was cancelled");
    }

    fn set_state(plan: &Plan, id: AssignmentId, state: &str) {
        let sql = "UPDATE assignments SET state = ?2 WHERE id = ?1";
        plan.store.db.execute(sql, params![id.0, state]).unwrap();
    }

    #[test]
    fn a_rejected_group_is_on_hold_in_one_step() {
        let (mut plan, id) = Plan::with_group();
        set_state(&plan, id, "in_review");
        let before = plan.store.revisions(plan.project).unwrap().len();
        plan.store.reject_work(id, "too complicated").unwrap();
        let state = plan.store.assignment(id).unwrap().shown.state;
        assert_eq!(state, AssignmentState::Cancelled);
        assert_eq!(plan.progress_of(&[1, 2, 3]), [Progress::Open; 3]);
        assert_eq!(plan.specified(), [4]);
        let graph = plan.graph();
        assert!(graph.groups.is_empty());
        let holds: Vec<_> = graph.tasks.iter().map(|t| t.on_hold.as_deref()).collect();
        let held = Some("too complicated");
        assert_eq!(holds, [held, held, held, None]);

        let revisions = plan.store.revisions(plan.project).unwrap();
        assert_eq!(revisions.len(), before + 1);
        let last = revisions.last().unwrap();
        let reason = "Rejected the work on tasks 1, 2 and 3: too complicated";
        assert_eq!((last.author, &*last.reason), (Author::User, reason));
        assert_eq!(last.edits.len(), 3);
    }

    #[test]
    fn only_work_that_waits_for_the_user_can_be_rejected() {
        let (mut plan, id) = Plan::with_group();
        let graph = plan.graph();
        for state in ["running", "approved", "done", "cancelled"] {
            set_state(&plan, id, state);
            let error = plan.store.reject_work(id, "").unwrap_err();
            assert!(error.0.contains("waits for your review"), "{error}");
            let now = plan.store.assignment(id).unwrap().shown.state;
            assert_eq!(now.as_str(), state);
            assert_eq!(plan.graph(), graph);
        }
    }

    #[test]
    fn rejecting_work_without_a_task_leaves_the_plan_as_it_is() {
        let (mut plan, _) = Plan::with_group();
        let before = plan.store.revisions(plan.project).unwrap().len();
        let id = plan.store.sync(plan.project, "main", "c1").unwrap();
        set_state(&plan, id, "in_review");
        plan.store.reject_work(id, "not now").unwrap();
        let state = plan.store.assignment(id).unwrap().shown.state;
        assert_eq!(state, AssignmentState::Cancelled);
        let revisions = plan.store.revisions(plan.project).unwrap();
        assert_eq!(revisions.len(), before);
    }
}
