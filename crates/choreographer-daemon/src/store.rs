//! The SQLite database. Only the daemon opens it.

mod all_asked;
mod approach;
mod approval;
mod architect;
mod asking;
mod cause;
mod conflicts;
mod drafts;
mod finding;
mod fit;
mod handed_over;
mod happened;
mod history;
mod idea;
mod images;
mod limits;
mod pause;
mod permissions;
mod plan;
mod planned;
mod planner;
mod progress;
mod question;
mod reason;
mod recommended;
mod reviewed;
mod search;
pub(crate) mod seen;
mod settled;
mod steer;
#[cfg(test)]
mod times;
mod usage;

pub use all_asked::{About, Asked, AskedFilter};
pub use approval::Approval;
pub use architect::{Advice, Waiting};
pub use asking::list as list_questions;
pub use drafts::DraftRevision;
pub use finding::Finding;
pub use fit::{Compared, may_go_back};
pub use handed_over::{DecidedBy, HandOver, Handed};
pub use happened::{DraftChange, EventFilter, Happened};
pub use history::Wanted;
pub(crate) use plan::numbered;
pub use plan::{Change, Decision};
pub use planned::Planned;
pub use planner::{PlannerEnd, StoredPlanner};
pub use settled::By;

use self::settled::{Settling, Source};
use crate::conflicts::Resolver;
use crate::process::Process;
use crate::{Error, Result};
use choreographer_core::assignment::{
    Assignment, AssignmentId, AssignmentState, CONTINUE, Check, Fit, Found, Outcome, Past,
    Respondent, RunEnd, after_comparison, after_merge, after_review, after_run,
    changes as changes_prompt, group_title,
};
use choreographer_core::graph::TaskId;
use choreographer_core::idea::IdeaId;
use choreographer_core::progress::{Note, WorkProgress};
use choreographer_core::project::{Intent, ProjectId};
use choreographer_core::protocol::{ChatMessage, LogEntry, Verdict, WorkerCall};
use choreographer_core::question::{self as asked, Answer, QuestionId};
use choreographer_core::settled::SettledBy;
use choreographer_core::usage::{RunKind, RunUsage, Usage};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar};
use std::time::{SystemTime, UNIX_EPOCH};

/// Each entry upgrades the schema by one version. Never change an entry that was released.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE projects (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        intent TEXT NOT NULL DEFAULT 'run' CHECK (intent IN ('run', 'pause', 'stop')),
        trusted_commands TEXT NOT NULL DEFAULT '[]',
        created_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        at INTEGER NOT NULL,
        message TEXT NOT NULL
    ) STRICT;
    CREATE INDEX events_by_project ON events (project_id, id);
",
    "
    CREATE TABLE assignments (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        state TEXT NOT NULL DEFAULT 'queued'
            CHECK (state IN ('queued', 'running', 'needs_input', 'reviewing', 'in_review',
                'approved', 'done', 'failed', 'cancelled')),
        -- What the agent is told when its next run starts.
        prompt TEXT NOT NULL,
        -- The agent's own session, once it exists.
        session TEXT,
        -- The commit that the work branch started from, once it exists.
        base TEXT,
        -- The commit of the main branch that the work brings into the integration branch.
        merges TEXT,
        -- The finished work, as it was checked and is reviewed.
        work_commit TEXT,
        checks TEXT NOT NULL DEFAULT '[]',
        -- The work has to be applied again on top of the integration branch.
        outdated INTEGER NOT NULL DEFAULT 0,
        -- Why finished work came back to the user.
        problem TEXT,
        reminded INTEGER NOT NULL DEFAULT 0,
        crashes INTEGER NOT NULL DEFAULT 0,
        outcome TEXT CHECK (outcome IN ('changed', 'no_change', 'research')),
        -- The agent's summary, or the reason for a failure.
        summary TEXT,
        created_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE tasks (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        assignment_id INTEGER REFERENCES assignments (id),
        title TEXT NOT NULL CHECK (title <> ''),
        description TEXT NOT NULL,
        specification_requested INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE runs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        assignment_id INTEGER REFERENCES assignments (id),
        -- Set instead when the run is a turn of the planner.
        planner_of INTEGER REFERENCES projects (id),
        pid INTEGER,
        -- Tells the process apart from a later one with the same ID.
        pid_started TEXT,
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        ending TEXT,
        cost_usd REAL,
        CHECK ((assignment_id IS NULL) <> (planner_of IS NULL))
    ) STRICT;
    CREATE UNIQUE INDEX one_run_per_assignment ON runs (assignment_id) WHERE ended_at IS NULL;

    CREATE TABLE reviews (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        assignment_id INTEGER NOT NULL REFERENCES assignments (id),
        work_commit TEXT NOT NULL,
        reviewer TEXT NOT NULL CHECK (reviewer IN ('user', 'agent')),
        approved INTEGER NOT NULL,
        comment TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE questions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        assignment_id INTEGER NOT NULL REFERENCES assignments (id),
        question TEXT NOT NULL,
        options TEXT NOT NULL,
        answer TEXT,
        asked_at INTEGER NOT NULL
    ) STRICT;
    CREATE UNIQUE INDEX one_open_question ON questions (assignment_id) WHERE answer IS NULL;
",
    "
    CREATE TABLE milestones (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        created_at INTEGER NOT NULL
    ) STRICT;

    -- Holds the graph itself. `tasks` and `milestones` only provide permanent numbers, and
    -- `tasks` repeats the newest text for workers.
    CREATE TABLE revisions (
        project_id INTEGER NOT NULL REFERENCES projects (id),
        number INTEGER NOT NULL,
        author TEXT NOT NULL CHECK (author IN ('user', 'planner', 'mcp')),
        run_id INTEGER REFERENCES runs (id),
        reason TEXT NOT NULL,
        edits TEXT NOT NULL,
        graph TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, number)
    ) STRICT;

    CREATE TABLE proposals (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'accepted', 'rejected')),
        author TEXT NOT NULL CHECK (author IN ('user', 'planner', 'mcp')),
        run_id INTEGER REFERENCES runs (id),
        reason TEXT NOT NULL,
        edits TEXT NOT NULL,
        -- The user's comment on a rejection.
        comment TEXT,
        -- The revision that it became.
        revision INTEGER,
        created_at INTEGER NOT NULL
    ) STRICT;

    -- Exists once the user has talked to the planner.
    CREATE TABLE planners (
        project_id INTEGER PRIMARY KEY REFERENCES projects (id),
        session TEXT,
        crashes INTEGER NOT NULL DEFAULT 0,
        stuck INTEGER NOT NULL DEFAULT 0
    ) STRICT;

    CREATE TABLE messages (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        speaker TEXT NOT NULL CHECK (speaker IN ('user', 'planner', 'event', 'mcp')),
        text TEXT NOT NULL,
        -- Whether a completed turn of the planner has included it.
        delivered INTEGER NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX messages_by_project ON messages (project_id, id);
",
    "
    ALTER TABLE questions ADD COLUMN waits_for TEXT NOT NULL DEFAULT 'user'
        CHECK (waits_for IN ('planner', 'user'));
    -- What the planner would answer, if it passed the question on.
    ALTER TABLE questions ADD COLUMN recommendation TEXT;
    -- The message that brought the question to the planner.
    ALTER TABLE questions ADD COLUMN message_id INTEGER REFERENCES messages (id);
",
    "
    -- Empty for a turn of the planner.
    ALTER TABLE runs ADD COLUMN kind TEXT CHECK (kind IN ('work', 'review', 'merge'));
    -- The session of the agent. Empty if no agent started. `cost_usd` is what the agent
    -- reported, which includes all earlier runs of the same session.
    ALTER TABLE runs ADD COLUMN session TEXT;

    -- Find out what earlier runs were. If a run was cut off, the run before it tells what had
    -- to follow. In doubt it was work.
    UPDATE runs SET kind = CASE
        WHEN ending = 'Merged' OR ending LIKE 'Outdated%' THEN 'merge'
        WHEN ending = 'Accepted' OR ending LIKE 'ChangesRequested%' THEN 'review'
        ELSE 'work' END
    WHERE assignment_id IS NOT NULL;
    UPDATE runs SET kind = coalesce((
        SELECT CASE
            WHEN before.ending = 'Accepted' THEN 'merge'
            WHEN before.ending = 'ForReview { by_agent: true }' THEN 'review' END
        FROM runs before
        WHERE before.assignment_id = runs.assignment_id AND before.id < runs.id
            AND before.ending NOT IN ('Crashed', 'Interrupted')
        ORDER BY before.id DESC LIMIT 1), kind)
    WHERE kind = 'work' AND (ended_at IS NULL OR ending IN ('Crashed', 'Interrupted', 'Cancelled')
        OR ending LIKE 'Failed%');
    UPDATE runs SET session = CASE
        WHEN planner_of IS NOT NULL THEN coalesce(
            (SELECT session FROM planners WHERE project_id = planner_of), 'planner ' || planner_of)
        WHEN kind = 'work' THEN coalesce(
            (SELECT session FROM assignments WHERE id = assignment_id),
            'assignment ' || assignment_id)
        WHEN kind = 'review' THEN 'review ' || id END;
",
    "
    -- The program that the session belongs to. No other one can continue it.
    ALTER TABLE assignments ADD COLUMN session_provider TEXT NOT NULL DEFAULT 'claude';
    ALTER TABLE planners ADD COLUMN session_provider TEXT NOT NULL DEFAULT 'claude';
",
    "
    -- The newest report about the limits of the user's subscription, as JSON.
    CREATE TABLE limits (
        provider TEXT PRIMARY KEY,
        report TEXT NOT NULL
    ) STRICT;
",
    "
    -- The last model that the agent reported. Empty if it reported none.
    ALTER TABLE runs ADD COLUMN model TEXT;
",
    "
    -- The steps of the task as its worker listed them last, and how many are finished.
    ALTER TABLE assignments ADD COLUMN steps TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE assignments ADD COLUMN steps_done INTEGER NOT NULL DEFAULT 0;
    -- What the worker wrote about its progress.
    CREATE TABLE notes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        assignment_id INTEGER NOT NULL REFERENCES assignments (id),
        text TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX notes_by_assignment ON notes (assignment_id, id);
",
    "
    -- What is known about the finished work together with the integration branch, as JSON.
    -- Empty if nothing was merged since. If the work goes back to its worker because it does not
    -- fit, this says why.
    ALTER TABLE assignments ADD COLUMN compared TEXT;
    -- How often it did not fit since the user's last decision about it.
    ALTER TABLE assignments ADD COLUMN misfits INTEGER NOT NULL DEFAULT 0;

    -- Allow another kind of run, which checks finished work again.
    ALTER TABLE runs ADD COLUMN new_kind TEXT
        CHECK (new_kind IN ('work', 'review', 'check', 'merge'));
    UPDATE runs SET new_kind = kind;
    ALTER TABLE runs DROP COLUMN kind;
    ALTER TABLE runs RENAME COLUMN new_kind TO kind;
",
    "
    -- What the user approved, as JSON, while that work is adapted because it did not fit the
    -- merged work. Empty for work that the user has to review in any case.
    ALTER TABLE assignments ADD COLUMN approval TEXT;
",
    "
    -- What the worker asked, with everything about the options, as JSON. Empty for questions from
    -- before there was more than a text and titles, which are in the other columns.
    ALTER TABLE questions ADD COLUMN parts TEXT;
    -- The options that the recommendation of the planner names, as JSON.
    ALTER TABLE questions ADD COLUMN recommended TEXT NOT NULL DEFAULT '[]';
",
    "
    -- What the planner asks the user with this message, as JSON. The question is open until
    -- another message closes it: an answer, or that it was dismissed or withdrawn.
    ALTER TABLE messages ADD COLUMN asks TEXT;
    ALTER TABLE messages ADD COLUMN closes INTEGER REFERENCES messages (id);
    CREATE UNIQUE INDEX one_end_per_question ON messages (closes) WHERE closes IS NOT NULL;
",
    "
    -- The planner was interrupted while it wrote this message.
    ALTER TABLE messages ADD COLUMN unfinished INTEGER NOT NULL DEFAULT 0;
",
    include_str!("store/search.sql"),
    "
    -- The newest message that a turn of the planner has started with, also if the turn failed and
    -- the next one gets the message again.
    ALTER TABLE planners ADD COLUMN read INTEGER;
    UPDATE planners SET read = (SELECT max(id) FROM messages
        WHERE project_id = planners.project_id AND speaker <> 'planner' AND delivered = 1);
",
    "
    -- What the user attached. The numbers of removed images are not used again, because the
    -- history of the plan still names them.
    CREATE TABLE images (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects (id),
        name TEXT NOT NULL,
        file TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        UNIQUE (project_id, name, file)
    ) STRICT;
    ALTER TABLE messages ADD COLUMN images TEXT NOT NULL DEFAULT '[]';
",
    "
    -- How many tokens the planner's session had after its last completed turn, if it is known.
    ALTER TABLE planners ADD COLUMN context INTEGER;
    -- What the planner wrote for the sessions after the one that it handed over.
    ALTER TABLE planners ADD COLUMN handover TEXT;
    -- The planner only wrote its handover in this run.
    ALTER TABLE runs ADD COLUMN is_handover INTEGER NOT NULL DEFAULT 0;
",
    include_str!("store/groups.sql"),
    "
    -- The tokens that the agent of a run reported, for each model. `store/usage.rs` finds out
    -- which of them belong to the run alone.
    CREATE TABLE tokens (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        -- session: the last sum over the session so far. before: the steps of this run up to that
        -- report. after: the steps that no report includes, because the run was cut off.
        part TEXT NOT NULL CHECK (part IN ('session', 'before', 'after')),
        -- Empty if the agent did not name it.
        model TEXT NOT NULL,
        input INTEGER NOT NULL,
        cache_write INTEGER NOT NULL,
        cache_read INTEGER NOT NULL,
        output INTEGER NOT NULL,
        PRIMARY KEY (run_id, part, model)
    ) STRICT, WITHOUT ROWID;
    -- The largest size of the main agent's context, if it is known.
    ALTER TABLE runs ADD COLUMN largest_context INTEGER;
    -- Whether the output of the run was searched for its tokens.
    ALTER TABLE runs ADD COLUMN has_counted INTEGER NOT NULL DEFAULT 0;

    -- `tasks` only knows the newest work on a task, but its tokens include those of all attempts.
    -- Empty for commits of the main branch, and for a group, whose tasks are in `members`.
    ALTER TABLE assignments ADD COLUMN for_task INTEGER REFERENCES tasks (id);
    UPDATE assignments SET for_task = (SELECT id FROM tasks WHERE assignment_id = assignments.id)
    WHERE merges IS NULL AND members = '[]';
",
    "
    -- How often the main agent called the model, if it is known.
    ALTER TABLE runs ADD COLUMN steps INTEGER;
    -- Whether the output of the run was searched for them. Then it was for its tokens, too.
    ALTER TABLE runs ADD COLUMN has_steps INTEGER NOT NULL DEFAULT 0;
",
    "
    -- The user has answered the hint that there are no instructions for agents.
    ALTER TABLE projects ADD COLUMN has_ended_hint INTEGER NOT NULL DEFAULT 0;
",
    include_str!("store/approaches.sql"),
    "
    -- The provider, model and effort that the agent of a run was started with, as JSON. Only for
    -- workers, and empty for runs from before this was recorded.
    ALTER TABLE runs ADD COLUMN settings TEXT;
    CREATE INDEX runs_by_session ON runs (session);
    -- The finished work whose session this work took over.
    ALTER TABLE assignments ADD COLUMN learned_from INTEGER REFERENCES assignments (id);
    -- That session has perhaps not received the new task yet.
    ALTER TABLE assignments ADD COLUMN is_new_to_session INTEGER NOT NULL DEFAULT 0;
    -- The commit that the worker last started from. `base` moves on when finished work is combined
    -- with other work, which the worker does not see.
    ALTER TABLE assignments ADD COLUMN read_base TEXT;
",
    "
    -- Who paused the work, until it is resumed. It is no state, because work that waits for an
    -- answer can be paused, too.
    ALTER TABLE assignments ADD COLUMN paused_by TEXT CHECK (paused_by IN ('user', 'planner'));
    ALTER TABLE assignments ADD COLUMN pause_reason TEXT;
",
    include_str!("store/ideas.sql"),
    "
    -- Like the columns of `planners`: the session of the agent, and how it does.
    ALTER TABLE ideas ADD COLUMN session TEXT;
    ALTER TABLE ideas ADD COLUMN session_provider TEXT NOT NULL DEFAULT 'claude';
    ALTER TABLE ideas ADD COLUMN context INTEGER;
    ALTER TABLE ideas ADD COLUMN crashes INTEGER NOT NULL DEFAULT 0;
    -- Why the agent failed. It then waits for a message of the user.
    ALTER TABLE ideas ADD COLUMN problem TEXT;
    -- The idea that a run belongs to. `planner_of` then has its project, but it is no run of the
    -- planner.
    ALTER TABLE runs ADD COLUMN idea_id INTEGER REFERENCES ideas (id);
    CREATE UNIQUE INDEX one_run_per_idea ON runs (idea_id)
        WHERE ended_at IS NULL AND idea_id IS NOT NULL;
",
    include_str!("store/steer.sql"),
    include_str!("store/seen.sql"),
    "
    -- Until when nothing starts with a provider, because a usage limit is reached, as JSON.
    CREATE TABLE limit_waits (
        provider TEXT PRIMARY KEY,
        waits TEXT NOT NULL
    ) STRICT;
",
    include_str!("store/settled.sql"),
    include_str!("store/permissions.sql"),
    "
    -- The agent from `[roles.conflicts]` whose session the work has, as JSON. Empty if it is that of
    -- the agent of the task.
    ALTER TABLE assignments ADD COLUMN resolver TEXT;
",
    include_str!("store/happened.sql"),
    "
    -- Why the next run of the worker starts, and why a run started. Empty if it is not known, because
    -- the work or the run is from before this was recorded, and for runs that are no work.
    ALTER TABLE assignments ADD COLUMN reason TEXT DEFAULT 'first';
    UPDATE assignments SET reason = NULL WHERE id IN (SELECT assignment_id FROM runs);
    ALTER TABLE runs ADD COLUMN reason TEXT;
",
    include_str!("store/steer_agents.sql"),
    include_str!("store/drafts.sql"),
    include_str!("store/recommended.sql"),
    include_str!("store/idea_feedback.sql"),
    include_str!("store/reviewed.sql"),
    include_str!("store/findings.sql"),
    "
    -- What should be done because of the research, as its worker sees it. It belongs to the summary.
    ALTER TABLE assignments ADD COLUMN decision TEXT;
",
    "
    -- The findings and decisions behind a change, as JSON with their texts. Empty if there are none.
    ALTER TABLE revisions ADD COLUMN causes TEXT;
    ALTER TABLE proposals ADD COLUMN causes TEXT;
",
    include_str!("store/suggestions.sql"),
    include_str!("store/architect.sql"),
    include_str!("store/to_architect.sql"),
    include_str!("store/times.sql"),
    include_str!("store/handed_over.sql"),
    include_str!("store/handed_over_questions.sql"),
];

const ALREADY_ANSWERED: &str = "this question was already answered";
const ASKS_SOMETHING_ELSE: &str = "this question was already answered, and the worker asks \
    something else now. Nothing was sent. Read the new question first";

pub struct Store {
    db: Connection,
    /// Is notified after each event that connected agents can follow.
    arrived: Arc<Condvar>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProject {
    pub id: ProjectId,
    pub path: PathBuf,
    pub intent: Intent,
    /// The commands from `choreographer.toml` that the user has agreed to run.
    pub trusted_commands: Vec<String>,
    /// Never show again that there are no instructions for agents.
    pub has_ended_hint: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(pub i64);

/// Whose agent runs. Each has at most one run at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Assignment(AssignmentId),
    Planner(ProjectId),
    Idea(IdeaId),
    /// The architect, who answers in this conversation. The agent there can run at the same time.
    Architect(Talk),
}

/// A conversation of the user with an agent that plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Talk {
    Planner(ProjectId),
    Idea(IdeaId),
}

/// An answered question of a worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub question: String,
    pub answer: String,
    /// Nothing if that is not known.
    pub by: Option<SettledBy>,
}

/// A task as its worker gets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTask {
    pub id: TaskId,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAssignment {
    pub shown: Assignment,
    pub project: ProjectId,
    /// The specification, or those of all tasks of a group with their titles.
    pub description: String,
    /// What the agent is told when its session continues.
    pub prompt: String,
    pub session: Option<String>,
    pub base: Option<String>,
    /// In the order of the work. More than one only for a group.
    pub tasks: Vec<StoredTask>,
    /// The commit of the main branch that the work brings in.
    pub merges: Option<String>,
    /// The finished work.
    pub commit: Option<String>,
    pub checks: Vec<Check>,
    pub outdated: bool,
    /// What is known about the work together with the integration branch, if that has moved.
    pub compared: Option<Compared>,
    /// How often the work did not fit since the user's last decision about it. Those of connected
    /// agents do not start it again.
    pub misfits: u32,
    /// What the user approved, if the work had to be adapted since.
    pub approval: Option<Approval>,
    /// The commit that the worker read for the newest version of its approach.
    pub approach_base: Option<String>,
    /// The finished work whose session goes on with this one.
    pub learned_from: Option<AssignmentId>,
    /// That session may not know yet that it has a new task.
    pub is_new_to_session: bool,
    /// Whose session it is, if that is not the agent of the task.
    pub resolver: Option<Resolver>,
}

impl StoredAssignment {
    /// Replaces the one task that was read by all of the group, if it is one. `text` is what the
    /// planner wrote about them.
    fn set_group(&mut self, text: &str, tasks: Vec<StoredTask>) {
        if tasks.is_empty() {
            return;
        }
        let titles: Vec<_> = tasks.iter().map(|task| &*task.title).collect();
        self.shown.title = group_title(&titles);
        let parts = tasks.iter().map(|task| {
            let StoredTask {
                id,
                title,
                description,
            } = task;
            format!("# Task {}: {title}\n\n{description}", id.0)
        });
        let parts = std::iter::once(text.to_owned()).chain(parts);
        let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
        self.description = parts.join("\n\n");
        self.tasks = tasks;
    }

    /// Adds what comes from other rows.
    fn complete(&mut self, runs: Vec<RunUsage>, notes: Vec<Note>) {
        let mut usage = Usage::default();
        runs.iter().for_each(|run| usage.add(run.cost));
        self.shown.usage = usage;
        self.shown.runs = runs;
        self.shown.progress.notes = notes;
    }
}

impl Store {
    pub fn open(file: &Path) -> Result<Self> {
        let mut db = Connection::open(file)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db, MIGRATIONS)?;
        Ok(Self::with(db))
    }

    /// `db` has the newest schema.
    fn with(db: Connection) -> Self {
        let arrived = happened::watch(&db);
        Self { db, arrived }
    }

    /// Finds the project at `path`, or adds it. `path` must be a resolved repository root.
    pub fn project_at(&mut self, path: &Path) -> Result<StoredProject> {
        if let Some(project) = self.find_project(path)? {
            return Ok(project);
        }
        self.db.execute(
            "INSERT INTO projects (path, created_at) VALUES (?1, ?2)",
            params![text(path)?, now()],
        )?;
        self.project(ProjectId(self.db.last_insert_rowid()))
    }

    pub fn find_project(&self, path: &Path) -> Result<Option<StoredProject>> {
        let sql = "SELECT * FROM projects WHERE path = ?1";
        Ok(self
            .db
            .query_row(sql, [text(path)?], read_project)
            .optional()?)
    }

    pub fn project(&self, id: ProjectId) -> Result<StoredProject> {
        let sql = "SELECT * FROM projects WHERE id = ?1";
        Ok(self.db.query_row(sql, [id.0], read_project)?)
    }

    pub fn projects(&self) -> Result<Vec<StoredProject>> {
        let mut query = self.db.prepare("SELECT * FROM projects ORDER BY path")?;
        let rows = query.query_map([], read_project)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_intent(&mut self, id: ProjectId, intent: Intent) -> Result<()> {
        let sql = "UPDATE projects SET intent = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id.0, intent.as_str()])?;
        Ok(())
    }

    pub fn trust(&mut self, id: ProjectId, commands: &[String]) -> Result<()> {
        let list = serde_json::to_string(commands).expect("a list of strings is valid JSON");
        let sql = "UPDATE projects SET trusted_commands = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id.0, list])?;
        Ok(())
    }

    /// The user does not want to see again that there are no instructions for agents.
    pub fn end_hint(&mut self, id: ProjectId) -> Result<()> {
        end_hint(&self.db, id)
    }

    /// Changes the path of a project whose directory was moved.
    pub fn move_project(&mut self, id: ProjectId, to: &Path) -> Result<()> {
        if self.find_project(to)?.is_some() {
            return Err(Error(format!("{} already has its own data", to.display())));
        }
        let sql = "UPDATE projects SET path = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id.0, text(to)?])?;
        Ok(())
    }

    pub fn log(&mut self, project: ProjectId, message: &str) -> Result<LogEntry> {
        let at = now();
        self.db.execute(
            "INSERT INTO events (project_id, at, message) VALUES (?1, ?2, ?3)",
            params![project.0, at, message],
        )?;
        Ok(LogEntry {
            id: self.db.last_insert_rowid(),
            project,
            at,
            message: message.to_owned(),
        })
    }

    /// The newest entries, oldest first.
    pub fn history(&self, project: ProjectId, limit: usize) -> Result<Vec<LogEntry>> {
        let mut query = self.db.prepare(
            "SELECT id, project_id, at, message FROM events
             WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = query.query_map(params![project.0, limit as i64], |row| {
            Ok(LogEntry {
                id: row.get(0)?,
                project: ProjectId(row.get(1)?),
                at: row.get(2)?,
                message: row.get(3)?,
            })
        })?;
        let mut entries: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        entries.reverse();
        Ok(entries)
    }

    // Assignments, their tasks, runs and the questions of workers.

    pub fn assignment(&self, id: AssignmentId) -> Result<StoredAssignment> {
        let sql = format!("{SELECT_ASSIGNMENT} WHERE a.id = ?1");
        let found = self
            .db
            .query_row(&sql, [id.0], read_assignment)
            .optional()?;
        let mut found = found.ok_or_else(|| Error(format!("there is no assignment {}", id.0)))?;
        found.complete(self.runs_of(id)?, self.notes_of(id)?);
        self.read_group(&mut found)?;
        self.read_approach(&mut found)?;
        self.read_messages(&mut found)?;
        self.read_answered(&mut found)?;
        self.read_recommended_for(&mut found)?;
        self.read_reviewed(&mut found)?;
        self.read_suggestions(&mut found)?;
        Ok(found)
    }

    pub fn assignments(&self, project: ProjectId) -> Result<Vec<StoredAssignment>> {
        let sql = format!("{SELECT_ASSIGNMENT} WHERE a.project_id = ?1 ORDER BY a.id");
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], read_assignment)?;
        let mut assignments: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
        let mut runs = self.runs_by_assignment(project)?;
        let mut notes = self.notes_by_assignment(project)?;
        for assignment in &mut assignments {
            let runs = runs.remove(&assignment.shown.id);
            let notes = notes.remove(&assignment.shown.id);
            assignment.complete(runs.unwrap_or_default(), notes.unwrap_or_default());
            self.read_group(assignment)?;
            self.read_approach(assignment)?;
            self.read_messages(assignment)?;
            self.read_answered(assignment)?;
            self.read_recommended_for(assignment)?;
            self.read_reviewed(assignment)?;
            self.read_suggestions(assignment)?;
        }
        Ok(assignments)
    }

    fn read_group(&self, assignment: &mut StoredAssignment) -> Result<()> {
        if assignment.shown.group.is_empty() {
            return Ok(());
        }
        let sql = "SELECT title, description FROM tasks WHERE id = ?1";
        let mut query = self.db.prepare_cached(sql)?;
        let mut tasks = Vec::new();
        for member in &assignment.shown.group {
            let task = query.query_row([member.task.0], |row| {
                Ok(StoredTask {
                    id: member.task,
                    title: row.get(0)?,
                    description: row.get(1)?,
                })
            })?;
            tasks.push(task);
        }
        let sql = "SELECT group_text FROM assignments WHERE id = ?1";
        let id = assignment.shown.id.0;
        let text: String = self.db.query_row(sql, [id], |row| row.get(0))?;
        assignment.set_group(&text, tasks);
        Ok(())
    }

    /// Records a run before its process exists, so that a crash cannot lose it. Finished work
    /// keeps its state, because the run only reviews, checks or merges it.
    pub fn start_run(&mut self, id: AssignmentId, kind: RunKind) -> Result<RunId> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE assignments SET state = 'running' WHERE id = ?1 
             AND state NOT IN ('reviewing', 'in_review', 'approved')",
            [id.0],
        )?;
        transaction.execute(
            "INSERT INTO runs (assignment_id, kind, started_at, reason) VALUES (?1, ?2, ?3,
                 CASE WHEN ?4 THEN (SELECT reason FROM assignments WHERE id = ?1) END)",
            params![id.0, kind.as_str(), now(), kind == RunKind::Work],
        )?;
        let run = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(RunId(run))
    }

    pub fn set_process(&mut self, run: RunId, process: &Process) -> Result<()> {
        let sql = "UPDATE runs SET pid = ?2, pid_started = ?3 WHERE id = ?1";
        self.db
            .execute(sql, params![run.0, process.pid, process.started])?;
        Ok(())
    }

    pub fn set_base(&mut self, id: AssignmentId, base: &str) -> Result<()> {
        let sql = "UPDATE assignments SET base = ?2, read_base = ?2, outdated = 0 WHERE id = ?1";
        self.db.execute(sql, params![id.0, base])?;
        Ok(())
    }

    /// Whether these commits of the main branch have to be brought in. Each is tried once, one
    /// after the other.
    pub fn needs_sync(&self, project: ProjectId, commit: &str) -> Result<bool> {
        let sql = "SELECT count(*) FROM assignments WHERE project_id = ?1 AND merges IS NOT NULL
                   AND (merges = ?2 OR state NOT IN ('done', 'cancelled'))";
        let known: i64 = self
            .db
            .query_row(sql, params![project.0, commit], |row| row.get(0))?;
        Ok(known == 0)
    }

    /// Adds work that brings new commits of the main branch in. The user made them, so they need
    /// no review unless a worker has to change something.
    pub fn sync(&mut self, project: ProjectId, main: &str, commit: &str) -> Result<AssignmentId> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "INSERT INTO assignments (project_id, state, prompt, merges, work_commit, created_at)
             VALUES (?1, 'approved', '', ?2, ?2, ?3)",
            params![project.0, commit, now()],
        )?;
        let id = transaction.last_insert_rowid();
        // It is not part of the graph, because it says nothing about the user's plan.
        transaction.execute(
            "INSERT INTO tasks (project_id, assignment_id, title, description, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                project.0,
                id,
                format!("Bring in new commits from {main}"),
                format!("The branch {main} has new commits. They have to become part of the integrated work of all workers."),
                now()
            ],
        )?;
        transaction.commit()?;
        Ok(AssignmentId(id))
    }

    /// Keeps finished work. Its base can have changed, because it was combined with work that was
    /// merged since. `compared` says why it does not fit, if it does not.
    pub fn set_work(
        &mut self,
        id: AssignmentId,
        base: &str,
        commit: &str,
        checks: &[Check],
        compared: Option<&Compared>,
    ) -> Result<()> {
        let checks = serde_json::to_string(checks).expect("checks are valid JSON");
        let compared = compared.map(Compared::to_json);
        let sql = "UPDATE assignments SET base = ?2, work_commit = ?3, checks = ?4, compared = ?5
                   WHERE id = ?1";
        let values = params![id.0, base, commit, checks, compared];
        self.db.execute(sql, values)?;
        Ok(())
    }

    /// Records a decision of the user or of a connected agent about finished work. It only counts
    /// for the commit that they saw. With `changes`, the work goes back to the worker.
    pub fn review(
        &mut self,
        id: AssignmentId,
        commit: &str,
        changes: Option<&str>,
        by: By<'_>,
    ) -> Result<()> {
        let settling = Settling::new(by, &[])?;
        let changes = changes.map(|changes| settling.clean(changes));
        let changes = changes.as_deref();
        let (reviewer, agent) = match &settling.by {
            SettledBy::Connected { .. } => ("connected", Some(&settling.by)),
            SettledBy::User | SettledBy::Planner | SettledBy::Architect { .. } => ("user", None),
        };
        let work = self.assignment(id)?;
        let (project, compared) = (work.project, work.compared);
        let misfit = compared.as_ref().and_then(Compared::misfit);
        let transaction = self.db.transaction()?;
        let (state, prompt) = match (changes, misfit) {
            (None, _) => ("approved", None),
            (Some(comment), None) => ("queued", Some(changes_prompt(comment, agent))),
            // The worker gets the work on top of what it does not fit.
            (Some(comment), Some(_)) => {
                let known = compared.as_ref();
                let misfit = known.and_then(|known| known.prompt(Found::BeforeApproval, true));
                let note = known.and_then(|known| known.note.clone());
                let parts = [Some(changes_prompt(comment, agent)), misfit, note];
                let parts: Vec<_> = parts.into_iter().flatten().collect();
                ("queued", Some(parts.join("\n\n")))
            }
        };
        let goes_back = changes.is_some();
        let is_outdated = goes_back && misfit.is_some();
        let reason = reason::of_changes(misfit);
        let left = compared.and_then(Compared::after_review);
        let changed = transaction.execute(
            "UPDATE assignments SET state = ?3, prompt = coalesce(?4, prompt), problem = NULL,
                 reminded = 0, crashes = 0, misfits = CASE WHEN ?7 THEN misfits ELSE 0 END,
                 outdated = outdated OR ?5,
                 compared = CASE WHEN ?6 THEN ?8 ELSE compared END, approval = NULL
             WHERE id = ?1 AND state = 'in_review' AND work_commit = ?2",
            params![
                id.0,
                commit,
                state,
                prompt,
                is_outdated,
                goes_back,
                agent.is_some(),
                left.as_ref().map(Compared::to_json)
            ],
        )?;
        if changed == 0 {
            let message = "this work has changed or was already decided. Look at it again.";
            return Err(Error(message.into()));
        }
        if goes_back {
            reason::set(&transaction, id, reason)?;
        }
        transaction.execute(
            "INSERT INTO reviews (assignment_id, work_commit, reviewer, approved, comment,
                 created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id.0,
                commit,
                reviewer,
                changes.is_none(),
                changes.unwrap_or(""),
                now()
            ],
        )?;
        let source = Source::Review(transaction.last_insert_rowid());
        settling.record(&transaction, project, source)?;
        transaction.commit()?;
        Ok(())
    }

    /// Ends a run and moves its assignment to the next state, in one step. If the worker asked
    /// something that the planner gets first, returns the message to the planner.
    pub fn end_run(
        &mut self,
        run: RunId,
        end: &RunEnd,
        report: Option<&WorkerCall>,
        cost_usd: Option<f64>,
    ) -> Result<Option<ChatMessage>> {
        let transaction = self.db.transaction()?;
        let sql = "SELECT assignment_id, kind FROM runs WHERE id = ?1 AND ended_at IS NULL";
        let (id, kind): (i64, Option<String>) =
            transaction.query_row(sql, [run.0], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let is_before_approval = approach::is_before_approval(&transaction, AssignmentId(id))?;
        let sql = "SELECT reminded, crashes, misfits, state, prompt FROM assignments WHERE id = ?1";
        let (past, state, prompt) = transaction.query_row(sql, [id], |row| {
            let past = Past {
                reminded: row.get(0)?,
                crashes: row.get(1)?,
                misfits: row.get(2)?,
                is_before_approval,
            };
            Ok((past, row.get::<_, String>(3)?, row.get::<_, String>(4)?))
        })?;
        let state = AssignmentState::parse(&state).expect("the schema only allows known states");
        let crashes = past.crashes;
        if kind.as_deref() == Some(RunKind::Check.as_str()) {
            transaction.execute(
                "UPDATE runs SET ended_at = ?2, ending = ?3 WHERE id = ?1",
                params![run.0, now(), format!("{end:?}")],
            )?;
            fit::end_check(&transaction, AssignmentId(id), end, state, past)?;
            transaction.commit()?;
            return Ok(None);
        }
        // Otherwise the run was about finished work, whose summary has to stay.
        let by_worker = state == AssignmentState::Running;
        let sql = "SELECT approval IS NOT NULL FROM assignments WHERE id = ?1";
        let is_comparison = transaction.query_row(sql, [id], |row| row.get(0))?;
        let mut next = match state {
            AssignmentState::Approved => after_merge(end.clone(), past),
            AssignmentState::Reviewing if is_comparison => after_comparison(end.clone(), past),
            AssignmentState::Reviewing => after_review(end.clone(), past),
            _ => after_run(end.clone(), past),
        };
        let is_outdated = matches!(end, RunEnd::Outdated(_, misfit) if !misfit.is_alone());
        let has_problem = matches!(end, RunEnd::Adapted(..) | RunEnd::StillFails { .. });
        if next.prompt.as_deref() == Some(CONTINUE) {
            next.prompt = Some(continued(&prompt));
        }
        if let RunEnd::Outdated(found, _) = end {
            fit::explain(&transaction, AssignmentId(id), *found, &mut next)?;
        }

        transaction.execute(
            "UPDATE runs SET ended_at = ?2, ending = ?3, cost_usd = ?4 WHERE id = ?1",
            params![run.0, now(), format!("{end:?}"), cost_usd],
        )?;
        transaction.execute(
            "UPDATE assignments SET state = ?2, prompt = coalesce(?3, prompt), reminded = ?5,
                 crashes = ?6, outdated = outdated OR ?8, misfits = misfits + ?8,
                 summary = CASE WHEN ?7 THEN ?4 ELSE summary END,
                 decision = CASE WHEN ?7 THEN NULL ELSE decision END,
                 problem = CASE WHEN ?7 AND NOT ?9 THEN NULL ELSE ?4 END,
                 compared = CASE WHEN ?10 THEN NULL ELSE compared END,
                 is_new_to_session = is_new_to_session AND ?11
             WHERE id = ?1",
            params![
                id,
                next.state.as_str(),
                next.prompt,
                next.problem,
                *end == RunEnd::Incomplete,
                // An interruption says nothing about whether the worker is stable.
                match end {
                    RunEnd::Crashed => crashes + 1,
                    RunEnd::Interrupted | RunEnd::LimitReached => crashes,
                    _ => 0,
                },
                by_worker,
                is_outdated && next.state == AssignmentState::Queued,
                is_outdated || has_problem,
                next.state.is_finished(),
                // Only a turn that ended normally has certainly reached the session.
                matches!(
                    end,
                    RunEnd::Crashed
                        | RunEnd::Interrupted
                        | RunEnd::LimitReached
                        | RunEnd::Failed(_)
                ),
            ],
        )?;
        if next.state == AssignmentState::Queued {
            reason::after(&transaction, AssignmentId(id), end)?;
        }
        if let RunEnd::Outdated(_, misfit) = end {
            let is_approved = state == AssignmentState::Approved;
            approval::does_not_fit(&transaction, AssignmentId(id), misfit, is_approved)?;
        }
        if next.state == AssignmentState::InReview {
            approval::waits(&transaction, AssignmentId(id))?;
        }
        pause::end(&transaction, AssignmentId(id))?;
        let mut message = None;
        match (end, report) {
            (
                RunEnd::Submitted
                | RunEnd::ForReview { .. }
                | RunEnd::StillFails { .. }
                | RunEnd::Adapted(_)
                | RunEnd::Outdated(..),
                Some(WorkerCall::SubmitWork {
                    outcome,
                    summary,
                    decision,
                    tasks,
                    ..
                }),
            ) => {
                let summary = plan::set_results(&transaction, AssignmentId(id), tasks, summary)?;
                // Handing in the work finishes the last step, so the worker need not report it.
                transaction.execute(
                    "UPDATE assignments SET outcome = ?2, summary = ?3, decision = ?4,
                         steps_done = steps_done + (json_array_length(steps) = steps_done + 1)
                     WHERE id = ?1",
                    params![id, outcome.as_str(), summary, decision],
                )?;
            }
            (RunEnd::Asked, Some(WorkerCall::AskQuestion { parts })) => {
                message = planner::send_question(&transaction, AssignmentId(id), parts)?;
                let waits_for = match message {
                    Some(_) => Respondent::Planner,
                    None => Respondent::User,
                };
                let json = serde_json::to_string(parts).expect("questions are valid JSON");
                transaction.execute(
                    "INSERT INTO questions (assignment_id, question, options, parts, waits_for,
                         message_id, asked_at) VALUES (?1, ?2, '[]', ?3, ?4, ?5, ?6)",
                    params![
                        id,
                        asked::short(parts),
                        json,
                        waits_for.as_str(),
                        message.as_ref().map(|message| message.id),
                        now()
                    ],
                )?;
            }
            (RunEnd::ApproachSubmitted, Some(WorkerCall::SubmitApproach { text, parts })) => {
                approach::add(&transaction, AssignmentId(id), text, parts)?;
            }
            (RunEnd::Cancelled, _) => plan::reopen(&transaction, AssignmentId(id))?,
            _ => {}
        }
        if next.state == AssignmentState::Done {
            plan::reopen_undone(&transaction, AssignmentId(id))?;
        }
        transaction.commit()?;
        Ok(message)
    }

    /// Records what a reviewing agent decided.
    pub fn agent_review(
        &mut self,
        id: AssignmentId,
        commit: &str,
        verdict: &Verdict,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO reviews (assignment_id, work_commit, reviewer, approved, comment,
                 created_at) VALUES (?1, ?2, 'agent', ?3, ?4, ?5)",
            params![id.0, commit, verdict.approved, verdict.comment, now()],
        )?;
        Ok(())
    }

    /// The commit that the user saw when they last decided about this work.
    pub fn last_reviewed(&self, id: AssignmentId) -> Result<Option<String>> {
        let sql = "SELECT work_commit FROM reviews WHERE assignment_id = ?1 AND reviewer = 'user'
                   ORDER BY id DESC LIMIT 1";
        let commit = self.db.query_row(sql, [id.0], |row| row.get(0));
        Ok(commit.optional()?)
    }

    /// The changes that agents have requested since the user last decided about this work.
    pub fn agent_requests(&self, id: AssignmentId) -> Result<Vec<String>> {
        let sql = "SELECT comment FROM reviews WHERE assignment_id = ?1 AND reviewer = 'agent'
                   AND NOT approved AND id > coalesce((SELECT max(id) FROM reviews
                       WHERE assignment_id = ?1 AND reviewer = 'user'), 0) ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// All changes that reviews have requested from the worker, oldest first. An agent's no does not
    /// count if the user decided about the same version afterwards.
    pub fn requested_changes(&self, id: AssignmentId) -> Result<Vec<String>> {
        let sql = "SELECT comment FROM reviews r WHERE assignment_id = ?1 AND NOT approved
                   AND (reviewer = 'user' OR NOT EXISTS (SELECT 1 FROM reviews later
                       WHERE later.assignment_id = ?1 AND later.reviewer = 'user'
                           AND later.work_commit = r.work_commit AND later.id > r.id))
                   ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// When the last run of a session ended, in milliseconds since the Unix epoch.
    pub fn session_ended_at(&self, session: &str) -> Result<Option<i64>> {
        let sql = "SELECT max(ended_at) FROM runs WHERE session = ?1";
        Ok(self.db.query_row(sql, [session], |row| row.get(0))?)
    }

    /// Replaces what the worker is told next.
    pub fn set_message(&mut self, id: AssignmentId, prompt: &str) -> Result<()> {
        let sql = "UPDATE assignments SET prompt = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id.0, prompt])?;
        Ok(())
    }

    /// Runs that were active when the daemon ended without cleaning up.
    pub fn unfinished_runs(&self) -> Result<Vec<(RunId, Owner, Option<Process>)>> {
        let sql = "SELECT id, pid, pid_started, assignment_id, planner_of, idea_id, is_architect
                   FROM runs
                   WHERE ended_at IS NULL";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([], |row| {
            let pid: Option<i32> = row.get(1)?;
            let started: Option<String> = row.get(2)?;
            let process = pid
                .zip(started)
                .map(|(pid, started)| Process { pid, started });
            let assignment: Option<i64> = row.get(3)?;
            let idea: Option<i64> = row.get(5)?;
            let owner = match (assignment, idea, row.get(6)?) {
                (Some(id), ..) => Owner::Assignment(AssignmentId(id)),
                (None, Some(id), true) => Owner::Architect(Talk::Idea(IdeaId(id))),
                (None, Some(id), false) => Owner::Idea(IdeaId(id)),
                (None, None, true) => Owner::Architect(Talk::Planner(ProjectId(row.get(4)?))),
                (None, None, false) => Owner::Planner(ProjectId(row.get(4)?)),
            };
            Ok((RunId(row.get(0)?), owner, process))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// All runs of an assignment, newest first.
    pub fn runs(&self, id: AssignmentId) -> Result<Vec<RunId>> {
        let sql = "SELECT id FROM runs WHERE assignment_id = ?1 ORDER BY id DESC";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| Ok(RunId(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The answered questions of an assignment, oldest first.
    pub fn answers(&self, id: AssignmentId) -> Result<Vec<Answered>> {
        let sql = "SELECT q.question, q.answer, s.decided_by, s.agent, s.reason FROM questions q
                   LEFT JOIN settled s ON s.worker_question = q.id
                   WHERE q.assignment_id = ?1 AND q.answer IS NOT NULL ORDER BY q.id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| {
            Ok(Answered {
                question: row.get(0)?,
                answer: row.get(1)?,
                by: settled::read_by(row)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Answers the open question of an assignment if it is still this one. Returns the answer as
    /// the worker reads it.
    pub fn answer(
        &mut self,
        id: AssignmentId,
        question: QuestionId,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<String> {
        let work = self.assignment(id)?;
        let open = work
            .shown
            .question
            .ok_or_else(|| Error(ALREADY_ANSWERED.into()))?;
        if open.id != question {
            return Err(Error(ASKS_SOMETHING_ELSE.into()));
        }
        let settling = Settling::new(by, answers)?;
        let answer = asked::write(&open.parts, &settling.answers).map_err(Error)?;
        let transaction = self.db.transaction()?;
        let answered = transaction.execute(
            "UPDATE questions SET answer = ?2 WHERE id = ?1 AND answer IS NULL",
            params![question.0, answer],
        )?;
        if answered == 0 {
            return Err(Error(ALREADY_ANSWERED.into()));
        }
        settling.record(&transaction, work.project, Source::Worker(question.0))?;
        transaction.execute(
            "UPDATE assignments SET state = 'queued', prompt = ?2 WHERE id = ?1",
            params![id.0, asked::reply(&open.parts, &answer, Some(&settling.by))],
        )?;
        let reason = "its worker got an answer to a question meanwhile";
        approval::needs_user(&transaction, id, reason)?;
        transaction.commit()?;
        Ok(answer)
    }

    /// Queues a failed assignment again.
    pub fn retry(&mut self, id: AssignmentId) -> Result<()> {
        let prompt = continued(&self.assignment(id)?.prompt);
        let transaction = self.db.transaction()?;
        let changed = transaction.execute(
            "UPDATE assignments SET state = 'queued', prompt = ?2, reminded = 0, crashes = 0,
                 misfits = 0
             WHERE id = ?1 AND state = 'failed'",
            params![id.0, prompt],
        )?;
        if changed == 0 {
            return Err(Error("only failed work can be retried".into()));
        }
        approval::needs_user(&transaction, id, "the work failed meanwhile")?;
        transaction.commit()?;
        Ok(())
    }

    /// Cancels an assignment that is not running.
    pub fn cancel(&mut self, id: AssignmentId) -> Result<()> {
        let transaction = self.db.transaction()?;
        let states = "'queued', 'needs_input', 'reviewing', 'in_review', 'approved', 'failed'";
        if !end_cancelled(&transaction, id, states)? {
            return Err(Error("this work has already ended".into()));
        }
        plan::reopen(&transaction, id)?;
        transaction.commit()?;
        Ok(())
    }

    /// Cancels work that waits for the user's review, and puts its tasks on hold with the reason.
    /// Both happen at once, because the tasks could otherwise start again in between.
    pub fn reject_work(&mut self, id: AssignmentId, reason: &str) -> Result<()> {
        let transaction = self.db.transaction()?;
        if !end_cancelled(&transaction, id, "'in_review'")? {
            let message = "only finished work that waits for your review can be rejected";
            return Err(Error(message.into()));
        }
        plan::reject(&transaction, id, reason)?;
        transaction.commit()?;
        Ok(())
    }
}

/// Makes an assignment cancelled if it is in one of these states, and closes what it waited for.
/// Returns whether it was. Its tasks still have to be opened again.
fn end_cancelled(transaction: &Transaction<'_>, id: AssignmentId, states: &str) -> Result<bool> {
    let sql = format!(
        "UPDATE assignments SET state = 'cancelled', compared = NULL
         WHERE id = ?1 AND state IN ({states})"
    );
    if transaction.execute(&sql, [id.0])? == 0 {
        return Ok(false);
    }
    let sql = "UPDATE questions SET answer = '' WHERE assignment_id = ?1 AND answer IS NULL";
    transaction.execute(sql, [id.0])?;
    pause::end(transaction, id)?;
    Ok(true)
}

/// Asks an agent to go on. It may not have seen its last instruction.
fn continued(prompt: &str) -> String {
    if prompt.is_empty() {
        return CONTINUE.into();
    }
    // It was interrupted before, and may not have read the message yet.
    if prompt.starts_with(CONTINUE) {
        return prompt.into();
    }
    format!("{CONTINUE}\n\nThe last message to you was:\n\n{prompt}")
}

const SELECT_ASSIGNMENT: &str = "
    SELECT a.*, t.id AS task_id, t.title, t.description, q.id AS question_id, q.question, q.options,
        q.parts, q.waits_for, q.recommendation, q.recommended,
        q.waits_since FROM assignments a
    JOIN tasks t ON t.id = (SELECT min(id) FROM tasks WHERE assignment_id = a.id)
    LEFT JOIN questions q ON q.assignment_id = a.id AND q.answer IS NULL";

fn read_assignment(row: &Row<'_>) -> rusqlite::Result<StoredAssignment> {
    let state: String = row.get("state")?;
    let outcome: Option<String> = row.get("outcome")?;
    let checks: String = row.get("checks")?;
    let steps: String = row.get("steps")?;
    let members: String = row.get("members")?;
    let compared = Compared::parse(row.get("compared")?);
    let approval = Approval::parse(row.get("approval")?);
    let resolver: Option<String> = row.get("resolver")?;
    let mut problem: Option<String> = row.get("problem")?;
    if let Some(approval) = &approval
        && state == AssignmentState::InReview.as_str()
    {
        let introduction = approval.introduction();
        problem = Some(match problem {
            Some(problem) => format!("{introduction} {problem}"),
            None => introduction,
        });
    }
    let task = StoredTask {
        id: TaskId(row.get("task_id")?),
        title: row.get("title")?,
        description: row.get("description")?,
    };
    Ok(StoredAssignment {
        project: ProjectId(row.get("project_id")?),
        description: task.description.clone(),
        prompt: row.get("prompt")?,
        session: row.get("session")?,
        base: row.get("base")?,
        merges: row.get("merges")?,
        commit: row.get("work_commit")?,
        checks: serde_json::from_str(&checks).unwrap_or_default(),
        outdated: row.get("outdated")?,
        misfits: row.get("misfits")?,
        shown: Assignment {
            fit: Box::new(compared.as_ref().map_or(Fit::Fits, |c| c.fit.clone())),
            id: AssignmentId(row.get("id")?),
            title: task.title.clone(),
            state: AssignmentState::parse(&state).expect("the schema only allows known states"),
            state_since: row.get("state_since")?,
            outcome: outcome.as_deref().and_then(Outcome::parse),
            summary: row.get("summary")?,
            decision: row.get("decision")?,
            problem,
            question: question::read(row)?,
            // These come from other rows.
            usage: Usage::default(),
            runs: Vec::new(),
            progress: Box::new(WorkProgress {
                steps: serde_json::from_str(&steps).unwrap_or_default(),
                done: row.get::<_, u32>("steps_done")? as usize,
                notes: Vec::new(),
            }),
            group: serde_json::from_str(&members).unwrap_or_default(),
            approach_first: row.get("approach_first")?,
            // It comes from another table.
            approach: None,
            pause: pause::read(row)?.map(Box::new),
            // They come from other tables.
            suggestions: Vec::new(),
            messages: Vec::new(),
            answered: Vec::new(),
            work_advice: Vec::new(),
            work_decisions: Vec::new(),
        },
        tasks: vec![task],
        compared,
        approval,
        approach_base: None,
        learned_from: row.get::<_, Option<i64>>("learned_from")?.map(AssignmentId),
        is_new_to_session: row.get("is_new_to_session")?,
        resolver: resolver.and_then(|text| serde_json::from_str(&text).ok()),
    })
}

fn migrate(db: &mut Connection, migrations: &[&str]) -> Result<()> {
    let version: usize = db.query_row("PRAGMA user_version", [], |row| {
        row.get::<_, u32>(0).map(|version| version as usize)
    })?;
    if version > migrations.len() {
        return Err(Error(
            "the database was written by a newer version of Choreographer".into(),
        ));
    }
    for (index, sql) in migrations.iter().enumerate().skip(version) {
        let transaction = db.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", index as u32 + 1)?;
        transaction.commit()?;
    }
    Ok(())
}

fn end_hint(db: &Connection, id: ProjectId) -> Result<()> {
    let sql = "UPDATE projects SET has_ended_hint = 1 WHERE id = ?1";
    db.execute(sql, [id.0])?;
    Ok(())
}

fn read_project(row: &Row<'_>) -> rusqlite::Result<StoredProject> {
    let intent: String = row.get("intent")?;
    let commands: String = row.get("trusted_commands")?;
    Ok(StoredProject {
        id: ProjectId(row.get("id")?),
        path: PathBuf::from(row.get::<_, String>("path")?),
        intent: Intent::parse(&intent).expect("the schema only allows known intents"),
        // Unreadable trust means no trust.
        trusted_commands: serde_json::from_str(&commands).unwrap_or_default(),
        has_ended_hint: row.get("has_ended_hint")?,
    })
}

fn text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error(format!("{} is not valid UTF-8", path.display())))
}

fn now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |elapsed| elapsed.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Provider;

    fn temporary() -> (tempfile::TempDir, Store) {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::open(&temp.path().join("test.db")).unwrap();
        (temp, store)
    }

    #[test]
    fn projects_keep_their_data_after_reopening() {
        let (temp, mut store) = temporary();
        let id = store.project_at(Path::new("/a")).unwrap().id;
        store.set_intent(id, Intent::Pause).unwrap();
        store.trust(id, &["check: true".into()]).unwrap();
        store.log(id, "first").unwrap();
        drop(store);

        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/a")).unwrap();
        assert_eq!((project.id, project.intent), (id, Intent::Pause));
        assert_eq!(project.trusted_commands, ["check: true"]);
        assert_eq!(store.history(id, 10).unwrap()[0].message, "first");
    }

    #[test]
    fn a_moved_project_keeps_its_id_and_cannot_replace_another() {
        let (_temp, mut store) = temporary();
        let id = store.project_at(Path::new("/old")).unwrap().id;
        store.project_at(Path::new("/other")).unwrap();

        assert!(store.move_project(id, Path::new("/other")).is_err());
        store.move_project(id, Path::new("/new")).unwrap();
        assert_eq!(store.project_at(Path::new("/new")).unwrap().id, id);
        assert_eq!(store.find_project(Path::new("/old")).unwrap(), None);
    }

    #[test]
    fn history_returns_the_newest_entries_in_order() {
        let (_temp, mut store) = temporary();
        let id = store.project_at(Path::new("/a")).unwrap().id;
        let other = store.project_at(Path::new("/b")).unwrap().id;
        for message in ["one", "two", "three"] {
            store.log(id, message).unwrap();
        }
        store.log(other, "elsewhere").unwrap();
        let history = store.history(id, 2).unwrap();
        let messages: Vec<_> = history.iter().map(|entry| entry.message.as_str()).collect();
        assert_eq!(messages, ["two", "three"]);
    }

    #[test]
    fn a_failed_migration_changes_nothing() {
        let mut db = Connection::open_in_memory().unwrap();
        let broken = ["CREATE TABLE a (x)", "CREATE TABLE b (x); nonsense"];
        assert!(migrate(&mut db, &broken).is_err());
        migrate(&mut db, &["CREATE TABLE a (x)", "CREATE TABLE b (x)"]).unwrap();
    }

    #[test]
    fn questions_from_before_the_planner_got_them_belong_to_the_user() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..3]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, created_at)
                 VALUES (1, 1, 'needs_input', '', 0);
             INSERT INTO questions (assignment_id, question, options, asked_at)
                 VALUES (1, 'Which one?', '[]', 0);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let sql = "SELECT waits_for FROM questions";
        let waits_for: String = db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(waits_for, "user");
    }

    #[test]
    fn only_sessions_of_the_same_provider_are_kept() {
        let (_temp, mut store) = temporary();
        let project = store.project_at(Path::new("/a")).unwrap().id;
        let id = store.sync(project, "main", "c").unwrap();
        let owner = Owner::Assignment(id);
        let session = |store: &Store| store.assignment(id).unwrap().session;

        store
            .set_session(owner, Provider::Codex, Some("t"))
            .unwrap();
        let mut forget = |provider| store.forget_other_session(owner, provider).unwrap();
        assert!(!forget(Provider::Codex));
        assert_eq!(session(&store).as_deref(), Some("t"));
        assert!(store.forget_other_session(owner, Provider::Claude).unwrap());
        assert_eq!(session(&store), None);
    }

    #[test]
    fn sessions_from_before_there_was_a_choice_belong_to_claude() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..5]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, session, created_at)
                 VALUES (1, 1, 'needs_input', '', 's', 0);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        let owner = Owner::Assignment(AssignmentId(1));
        assert!(!store.forget_other_session(owner, Provider::Claude).unwrap());
        let sql = "SELECT session FROM assignments";
        let session: Option<String> = store.db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(session.as_deref(), Some("s"));
    }

    #[test]
    fn a_database_from_a_newer_version_is_refused() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &["CREATE TABLE a (x)", "CREATE TABLE b (x)"]).unwrap();
        let error = migrate(&mut db, &["CREATE TABLE a (x)"]).unwrap_err();
        assert!(error.to_string().contains("newer version"));
    }
}
