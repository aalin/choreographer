//! Messages between clients and the daemon: one JSON object per line over a Unix socket.
//!
//! A connection starts with [`Hello`], answered by [`Welcome`]. Those two types must stay
//! readable by every version, because they are how a version mismatch is discovered. After
//! that the client sends [`Request`]s and the daemon sends [`ServerMessage`]s.

use crate::assignment::{Assignment, AssignmentId, Outcome};
use crate::project::{Project, ProjectId};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Increase this whenever a message changes in a way that older programs cannot read.
pub const PROTOCOL: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    pub protocol: u32,
    pub version: String,
    pub pid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Chosen by the client and repeated in the response.
    pub id: u64,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    /// Attach this connection to a project. The project counts it as a client until the
    /// connection closes, and it receives the project's events.
    Open {
        path: PathBuf,
    },
    /// List the known projects, or only the one at `path`.
    Status {
        path: Option<PathBuf>,
    },
    Pause {
        path: PathBuf,
    },
    Resume {
        path: PathBuf,
    },
    Stop {
        path: PathBuf,
    },
    /// Allow these commands from `choreographer.toml` to run. They must be the ones that the
    /// user saw, so this fails if the file has changed since then.
    Trust {
        path: PathBuf,
        commands: Vec<String>,
    },
    /// Use the data of a project that was moved from `from` to `to`.
    Move {
        from: PathBuf,
        to: PathBuf,
    },
    /// Give a worker a task that the user wrote.
    AddTask {
        path: PathBuf,
        title: String,
        description: String,
    },
    Answer {
        assignment: AssignmentId,
        answer: String,
    },
    Cancel {
        assignment: AssignmentId,
    },
    /// Continue an assignment that failed.
    Retry {
        assignment: AssignmentId,
    },
    /// Read what the worker did in its latest run.
    Activity {
        assignment: AssignmentId,
    },
    /// A call from an agent, through its MCP server.
    Worker {
        token: String,
        call: WorkerCall,
    },
    /// Stop all projects and exit.
    Shutdown,
}

/// What a worker reports. Each of these ends its turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum WorkerCall {
    SubmitWork {
        outcome: Outcome,
        summary: String,
    },
    AskQuestion {
        question: String,
        #[serde(default)]
        options: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Response { id: u64, result: Reply },
    Event(Event),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Done,
    Projects {
        projects: Vec<Project>,
    },
    Opened {
        project: Project,
        assignments: Vec<Assignment>,
        history: Vec<LogEntry>,
    },
    Activity {
        assignment: AssignmentId,
        lines: Vec<String>,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    ProjectChanged {
        project: Project,
    },
    Logged {
        entry: LogEntry,
    },
    AssignmentChanged {
        assignment: Assignment,
    },
    /// Something that a worker just did.
    Activity {
        assignment: AssignmentId,
        line: String,
    },
    /// The daemon ends because a user asked for it, so clients must not start it again.
    ShuttingDown,
}

/// A line in a project's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: i64,
    pub project: ProjectId,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn requests_are_flat_json_objects() {
        let request = Request {
            id: 7,
            command: Command::Pause { path: "/p".into() },
        };
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value, json!({"id": 7, "command": "pause", "path": "/p"}));
        assert_eq!(serde_json::from_value::<Request>(value).unwrap(), request);
    }

    #[test]
    fn server_messages_survive_a_round_trip() {
        let entry = LogEntry {
            id: 1,
            project: ProjectId(2),
            at: 3,
            message: "opened".into(),
        };
        for message in [
            ServerMessage::Response {
                id: 1,
                result: Reply::Done,
            },
            ServerMessage::Event(Event::Logged { entry }),
        ] {
            let line = serde_json::to_string(&message).unwrap();
            assert!(!line.contains('\n'));
            assert_eq!(
                serde_json::from_str::<ServerMessage>(&line).unwrap(),
                message
            );
        }
    }

    #[test]
    fn a_greeting_from_a_newer_version_is_still_readable() {
        let hello: Hello = serde_json::from_value(json!({"protocol": 9, "new": true})).unwrap();
        assert_eq!(hello.protocol, 9);
    }
}
