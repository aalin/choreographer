//! The tools with which a connected agent reads a project's work and files. They change nothing.

use serde_json::{Value, json};

const NAMES: [&str; 4] = ["read_changes", "read_checks", "read_files", "read_overview"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

pub fn tools() -> Vec<Value> {
    let assignment = json!({
        "type": "integer",
        "description": "The number of the assignment, not of the task. read_overview and read_task show it."
    });
    let start = json!({
        "type": "integer",
        "minimum": 0,
        "description": "Only to read on after a long answer was cut: the number that it named, with the same other parameters."
    });
    vec![
        json!({
            "name": "read_overview",
            "description": "Read in one short answer where the project stands: whether work can start, milestones, what is worked on, what waits for whom, what is blocked or has failed, and what happened last. Begin with this.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "read_changes",
            "description": "Read what a worker's assignment has changed, also while the work is unfinished. Without files, it lists the changed files. With files, it returns their diffs. It says which version this is, and whether the project's checks passed for it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "assignment": assignment,
                    "files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Changed files or directories, from the root of the project."
                    },
                    "start": start
                },
                "required": ["assignment"]
            }
        }),
        json!({
            "name": "read_checks",
            "description": "Read the latest results of the project's own checks for a worker's assignment, with the output of those that failed. It says for which version they ran, and whether the work has changed since.",
            "inputSchema": {
                "type": "object",
                "properties": { "assignment": assignment, "start": start },
                "required": ["assignment"]
            }
        }),
        json!({
            "name": "read_files",
            "description": "Read files, or list what is in directories. Without an assignment, it reads the newest commit of the integration branch, which has all merged work. With one, it reads the files of that work as they are now, also while it is unfinished. Files that git ignores are never read, and links are not followed. Tabs are shown as four spaces.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "assignment": assignment,
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "maxItems": 20,
                        "description": "Files or directories, from the root of the project. The root if left out."
                    },
                    "from_line": { "type": "integer", "minimum": 1, "description": "The first line to read of each file." },
                    "to_line": { "type": "integer", "minimum": 1, "description": "The last line to read of each file." },
                    "start": start
                }
            }
        }),
    ]
}
