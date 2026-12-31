//! The tools with which a connected agent reads a project's work and files. They change nothing.

use serde_json::{Value, json};

const NAMES: [&str; 6] = [
    "read_changes",
    "read_checks",
    "read_decisions",
    "read_files",
    "read_overview",
    "read_questions",
];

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
        json!({
            "name": "read_questions",
            "description": "Read the questions of workers, of the planner and of ideas, and the approaches of workers, the newest first. Without a state, it returns only the open ones, which wait for a decision. Each has an identifier such as worker-12, planner-34, idea-7 or approach-5-2 (assignment and version), its full text and options, what the planner recommends, and who has it now. Settled ones have the answer, who gave it and why, as far as that is known. Questions with the same identifier are answered together.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "task": { "type": "integer", "description": "Only those of work on this task, also of earlier attempts. Questions of the planner and of ideas belong to no task." },
                    "origin": { "type": "string", "enum": ["worker", "planner", "idea", "approach"], "description": "Only those from there." },
                    "state": {
                        "type": "string",
                        "enum": ["open", "answered", "approved", "commented", "dismissed", "withdrawn", "closed", "all"],
                        "description": "Only those in this state. The default is open. approved and commented are for approaches, and commented means that another version was requested. dismissed: the user gave no answer. withdrawn: the planner took it back. closed: its work or idea ended before a decision."
                    },
                    "start": start
                }
            }
        }),
        json!({
            "name": "read_decisions",
            "description": "Read what connected agents have decided about questions and approaches in this project, the newest first, with agent, time, task, question, answer and reason. The name of the agent is what its program calls itself, and is not verified. Reading marks nothing as read: that stays with the user.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "before": { "type": "integer", "description": "Only older decisions than the one with this number, to go further back. The answer names it." },
                    "start": start
                }
            }
        }),
    ]
}
