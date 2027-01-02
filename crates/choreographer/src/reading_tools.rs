//! The tools with which a connected agent reads a project's work and files. They change nothing.

use choreographer_core::events::{EventKind, MAX_WAIT, WAIT as SECONDS};
use serde_json::{Value, json};

/// The tool whose answer takes a while.
pub const WAIT: &str = "wait_for_events";

const NAMES: [&str; 11] = [
    "compare_idea_revisions",
    "list_ideas",
    "read_changes",
    "read_checks",
    "read_decisions",
    "read_events",
    "read_files",
    "read_idea",
    "read_idea_history",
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
    let kinds = EventKind::ALL.map(EventKind::as_str);
    let kinds = |default: &str| {
        json!({
            "type": "array",
            "items": { "type": "string", "enum": kinds },
            "description": format!("Only these kinds. question and approach: it waits for a decision. passed_on: the planner left a worker's question to the user. settled: a question or an approach does not wait any more. finished: work is complete. merged, failed: what happened to work. draft: an idea has a new draft, or its draft was removed. {default}")
        })
    };
    let of_task = json!({
        "type": "integer",
        "description": "Only events of work on this task. Questions of the planner and of ideas belong to no task."
    });
    let of_idea = json!({
        "type": "integer",
        "description": "Only events of this idea: its drafts and its questions."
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
            "description": "Read the questions of workers, of the planner and of ideas, and the approaches of workers, the newest first. Without a state, it returns only the open ones, which wait for a decision. Each has an identifier such as worker-12, planner-34, idea-7 or approach-5-2 (assignment and version), its full text and options, what the planner and connected agents recommend, and who has it now. Settled ones have the answer, who gave it and why, as far as that is known. Questions with the same identifier are answered together.",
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
            "description": "Read what connected agents have decided about questions, approaches and finished work in this project, the newest first, with agent, time, reason and the task or idea. For a question, it has the question and the answer. For finished work, it has the commit, and whether it was approved or which changes were requested. The name of the agent is what its program calls itself, and is not verified. Reading marks nothing as read: that stays with the user.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "before": { "type": "integer", "description": "Only older decisions than the one with this number, to go further back. The answer names it." },
                    "start": start
                }
            }
        }),
        json!({
            "name": "list_ideas",
            "description": "List the ideas that the user discusses with an agent before they become tasks, the newest first: number, title, state, times, how many questions wait for the user, whether there is a draft, and whether one became tasks. read_idea has the rest.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "state": { "type": "string", "enum": ["open", "planned", "closed"], "description": "Only those in this state. planned: a draft became tasks, and the idea was not opened again. closed: the user ended it without tasks. All if left out." },
                    "start": start
                }
            }
        }),
        json!({
            "name": "read_idea",
            "description": "Read everything about one idea: what the user proposed, the whole draft with its revision and whether it still fits the plan, the decisions with who made them, all questions with their identifiers and answers, the tasks that came from it, and the images with their paths. Every change of a draft gives it a new revision number.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "idea": { "type": "integer", "description": "The number of the idea, from list_ideas. The number in an identifier such as idea-7 is that of a question." },
                    "conversation": { "type": "boolean", "description": "Also return all messages between the user and the agent of the idea. The default is false." },
                    "start": start
                },
                "required": ["idea"]
            }
        }),
        json!({
            "name": "read_idea_history",
            "description": "Read how the draft of an idea developed: all its revisions, the newest first, each with its number, its time, how many milestones and tasks it has, and whether it removed the draft or became tasks. With a revision, it returns that one in full. compare_idea_revisions shows what changed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "idea": { "type": "integer", "description": "The number of the idea, from list_ideas." },
                    "revision": { "type": "integer", "minimum": 1, "description": "Only this revision, in full." },
                    "start": start
                },
                "required": ["idea"]
            }
        }),
        json!({
            "name": "compare_idea_revisions",
            "description": "Read what changed from one revision of an idea's draft to another: milestones and tasks that were added, removed or changed, with old and new titles and texts, milestones and dependencies. What did not change is left out. Without numbers, it compares the newest revision with the one before it. Tasks belong together if they have the same key, or otherwise the same title. One that got both a new key and a new title is shown as removed and added.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "idea": { "type": "integer", "description": "The number of the idea, from list_ideas." },
                    "from": { "type": "integer", "minimum": 1, "description": "The older revision. The one before `to` if left out." },
                    "to": { "type": "integer", "minimum": 1, "description": "The newer revision. The newest if left out." },
                    "start": start
                },
                "required": ["idea"]
            }
        }),
        json!({
            "name": "read_events",
            "description": "Read what has happened since a cursor, the oldest first: questions and approaches that wait or are settled, work that is finished, merged or has failed, and new drafts of ideas. Each event names its question, approach, assignment or draft, and how that stands now. Every answer ends with the cursor to go on from. Without a cursor, it returns the newest events.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cursor": { "type": "string", "description": "From the last answer of read_events or wait_for_events for this project." },
                    "kinds": kinds("All if left out."),
                    "task": of_task,
                    "idea": of_idea
                }
            }
        }),
        json!({
            "name": WAIT,
            "description": "Wait until something happens that needs a look, or until the time is over. It returns at once if that has happened since the cursor. Every answer ends with a cursor: pass it to the next call, so that you miss nothing in between, also after the time was over. Without a cursor, only what happens after the call counts, so read_questions first shows what waits already. To wait for the next draft of an idea, name the kind draft and the idea. Waiting does not keep the project open, and the answer says if new work cannot start.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cursor": { "type": "string", "description": "From the last answer of wait_for_events or read_events for this project." },
                    "kinds": kinds("If left out, all but settled, merged and draft end the wait."),
                    "task": of_task,
                    "idea": of_idea,
                    "seconds": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": MAX_WAIT,
                        "description": format!("How long to wait at most. The default is {SECONDS}, because some programs break off a call after a minute.")
                    }
                }
            }
        }),
    ]
}
