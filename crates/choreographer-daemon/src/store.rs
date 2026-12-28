//! The SQLite database. Only the daemon opens it.

use crate::{Error, Result};
use choreographer_core::project::{Intent, ProjectId};
use choreographer_core::protocol::LogEntry;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::path::{Path, PathBuf};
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
            CHECK (state IN ('queued', 'running', 'needs_input', 'done', 'failed', 'cancelled')),
        -- What the agent is told when its next run starts.
        prompt TEXT NOT NULL,
        -- The agent's own session, once it exists.
        session TEXT,
        -- The commit that the work branch started from, once it exists.
        base TEXT,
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
        created_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE runs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        assignment_id INTEGER NOT NULL REFERENCES assignments (id),
        pid INTEGER,
        -- Tells the process apart from a later one with the same ID.
        pid_started TEXT,
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        ending TEXT,
        cost_usd REAL
    ) STRICT;
    CREATE UNIQUE INDEX one_run_per_assignment ON runs (assignment_id) WHERE ended_at IS NULL;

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
];

pub struct Store {
    db: Connection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProject {
    pub id: ProjectId,
    pub path: PathBuf,
    pub intent: Intent,
    /// The commands from `choreographer.toml` that the user has agreed to run.
    pub trusted_commands: Vec<String>,
}

impl Store {
    pub fn open(file: &Path) -> Result<Self> {
        let mut db = Connection::open(file)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db, MIGRATIONS)?;
        Ok(Self { db })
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

fn read_project(row: &Row<'_>) -> rusqlite::Result<StoredProject> {
    let intent: String = row.get("intent")?;
    let commands: String = row.get("trusted_commands")?;
    Ok(StoredProject {
        id: ProjectId(row.get("id")?),
        path: PathBuf::from(row.get::<_, String>("path")?),
        intent: Intent::parse(&intent).expect("the schema only allows known intents"),
        // Unreadable trust means no trust.
        trusted_commands: serde_json::from_str(&commands).unwrap_or_default(),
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
    fn a_database_from_a_newer_version_is_refused() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &["CREATE TABLE a (x)", "CREATE TABLE b (x)"]).unwrap();
        let error = migrate(&mut db, &["CREATE TABLE a (x)"]).unwrap_err();
        assert!(error.to_string().contains("newer version"));
    }
}
