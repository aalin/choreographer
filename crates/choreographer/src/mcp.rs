//! The MCP server through which agents report to the daemon.

use choreographer_client::{Client, Paths, TOKEN_VARIABLE};
use choreographer_core::protocol::{AgentCall, Command, Reply};
use clap::ValueEnum;
use serde_json::{Value, json};
use std::error::Error;
use std::io::{BufRead, Write, stdin, stdout};

/// Decides which tools the agent sees. The daemon checks every call again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Role {
    Worker,
    Planner,
}

/// Answers requests until the agent closes the connection.
pub fn serve(paths: &Paths, role: Role) -> Result<(), Box<dyn Error>> {
    let token = std::env::var(TOKEN_VARIABLE)
        .map_err(|_| "this command is started by the agents that Choreographer runs")?;
    for line in stdin().lock().lines() {
        let answer = match serde_json::from_str::<Value>(&line?) {
            Ok(request) => answer(&request, role, |call| send(paths, &token, call)),
            Err(error) => Some(failure(&Value::Null, -32700, &error.to_string())),
        };
        if let Some(answer) = answer {
            let mut stdout = stdout().lock();
            writeln!(stdout, "{answer}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn send(paths: &Paths, token: &str, call: AgentCall) -> Result<String, String> {
    let mut client = Client::connect(paths).map_err(|error| error.to_string())?;
    let token = token.to_owned();
    match client.request(Command::Agent { token, call }) {
        Ok(Reply::Error { message }) => Err(message),
        Ok(Reply::Text { text }) => Ok(text),
        Ok(_) => Ok("Received. End your turn now.".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// Notifications have no ID and get no answer.
fn answer(
    request: &Value,
    role: Role,
    send: impl Fn(AgentCall) -> Result<String, String>,
) -> Option<Value> {
    let id = request.get("id")?;
    let params = &request["params"];
    let result = match request["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "choreographer", "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(role) }),
        "tools/call" => {
            let result = read_call(params, role).and_then(send);
            let failed = result.is_err();
            let text = result.unwrap_or_else(|error| error);
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        method => return Some(failure(id, -32601, &format!("unknown method {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn read_call(params: &Value, role: Role) -> Result<AgentCall, String> {
    let mut call = params["arguments"].clone();
    if !call.is_object() {
        return Err("the arguments must be an object".into());
    }
    call["tool"] = params["name"].clone();
    let call = match role {
        Role::Worker => serde_json::from_value(call).map(AgentCall::Worker),
        Role::Planner => serde_json::from_value(call).map(AgentCall::Plan),
    };
    call.map_err(|error| error.to_string())
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools(role: Role) -> Value {
    match role {
        Role::Worker => worker_tools(),
        Role::Planner => planning_tools(),
    }
}

fn planning_tools() -> Value {
    let reference = json!({
        "type": ["integer", "string"],
        "description": "The number of something that exists, or the key of something that this change adds."
    });
    let references = json!({ "type": "array", "items": reference });
    let text = json!({ "type": "string" });
    let edit = |name: &str, about: &str, properties: Value, required: &[&str]| {
        let mut properties = properties;
        properties["edit"] = json!({ "const": name });
        let required: Vec<_> = ["edit"].iter().chain(required).collect();
        json!({
            "type": "object",
            "description": about,
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    };
    let edits = json!([
        edit(
            "add_milestone",
            "Needs approval.",
            json!({ "key": text, "title": text, "goal": text }),
            &["key", "title"]
        ),
        edit(
            "update_milestone",
            "Needs approval.",
            json!({ "milestone": reference, "title": text, "goal": text }),
            &["milestone"]
        ),
        edit(
            "remove_milestone",
            "Needs approval. The milestone must have no tasks.",
            json!({ "milestone": reference }),
            &["milestone"]
        ),
        edit(
            "add_task",
            "Needs approval.",
            json!({ "key": text, "milestone": reference, "title": text, "description": text, "depends_on": references }),
            &["key", "title", "description"]
        ),
        edit(
            "update_task",
            "Needs approval. A new title or description removes the specification.",
            json!({ "task": reference, "title": text, "description": text, "milestone": reference }),
            &["task"]
        ),
        edit(
            "remove_task",
            "Needs approval.",
            json!({ "task": reference }),
            &["task"]
        ),
        edit(
            "set_dependencies",
            "Replaces all dependencies of a task.",
            json!({ "task": reference, "depends_on": references }),
            &["task", "depends_on"]
        ),
        edit(
            "set_specification",
            "What the worker is told. This lets the task start.",
            json!({ "task": reference, "specification": text }),
            &["task", "specification"]
        ),
        edit(
            "split_task",
            "Replaces a task by at least two parts that together have the same scope.",
            json!({
                "task": reference,
                "into": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "key": text,
                            "title": text,
                            "description": text,
                            "depends_on": {
                                "type": "array",
                                "items": text,
                                "description": "The keys of other parts that have to be done first."
                            }
                        },
                        "required": ["key", "title", "description"],
                        "additionalProperties": false
                    }
                }
            }),
            &["task", "into"]
        ),
    ]);
    json!([
        {
            "name": "read_plan",
            "description": "Read the graph: milestones, tasks, dependencies, progress, and proposals that wait for the user.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "revision": { "type": "integer", "description": "An earlier revision to read instead of the newest." }
                }
            }
        },
        {
            "name": "read_task",
            "description": "Read one task with its description, its specification and the state of its work.",
            "inputSchema": {
                "type": "object",
                "properties": { "task": { "type": "integer" } },
                "required": ["task"]
            }
        },
        {
            "name": "read_history",
            "description": "Read all changes to the graph, with their authors and reasons.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "change_plan",
            "description": "Change the graph. All edits are applied together or not at all. If one of them needs approval, the whole change waits for the user, so keep edits that need none in a separate call.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "revision": { "type": "integer", "description": "The revision that you read." },
                    "reason": { "type": "string", "description": "Why, in one sentence for the user." },
                    "edits": { "type": "array", "items": { "oneOf": edits } }
                },
                "required": ["revision", "reason", "edits"]
            }
        }
    ])
}

fn worker_tools() -> Value {
    json!([
        {
            "name": "submit_work",
            "description": "Report that the task is complete. End your turn after this call.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "outcome": {
                        "type": "string",
                        "enum": ["changed", "no_change", "research"],
                        "description": "changed: you edited files. no_change: the work was already done. research: the summary is the result."
                    },
                    "summary": {
                        "type": "string",
                        "description": "What you did, how you checked it, and anything the next person needs to know. For research, the full report."
                    }
                },
                "required": ["outcome", "summary"]
            }
        },
        {
            "name": "ask_question",
            "description": "Ask for a decision or for permission that you cannot continue without. End your turn after this call. The answer arrives as the next message.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "question": {
                        "type": "string",
                        "description": "The question, with everything needed to answer it."
                    },
                    "options": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Possible answers, with the one you recommend first."
                    }
                },
                "required": ["question"]
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::assignment::Outcome;
    use choreographer_core::protocol::{PlanCall, WorkerCall};
    use std::cell::RefCell;

    fn call(role: Role, name: &str, arguments: Value) -> (Value, Option<AgentCall>) {
        let received = RefCell::new(None);
        let params = json!({ "name": name, "arguments": arguments });
        let request = json!({ "id": 1, "method": "tools/call", "params": params });
        let answer = answer(&request, role, |call| {
            received.replace(Some(call));
            Ok("fine".into())
        });
        (answer.unwrap()["result"].clone(), received.into_inner())
    }

    #[test]
    fn calls_reach_the_daemon() {
        let arguments = json!({"outcome": "changed", "summary": "Done"});
        let (result, call) = call(Role::Worker, "submit_work", arguments);
        assert_eq!(result["isError"], false);
        let (outcome, summary) = (Outcome::Changed, "Done".into());
        let expected = WorkerCall::SubmitWork { outcome, summary };
        assert_eq!(call, Some(AgentCall::Worker(expected)));
    }

    #[test]
    fn mistakes_are_explained_to_the_agent() {
        let outcome = json!({"outcome": "perfect", "summary": "Done"});
        let edits =
            json!({"revision": 1, "reason": "x", "edits": [{"edit": "add_task", "name": "x"}]});
        for (role, name, arguments) in [
            (Role::Worker, "submit_work", outcome),
            (Role::Worker, "submit_work", json!(null)),
            (Role::Worker, "change_plan", json!({})),
            (Role::Planner, "submit_work", json!({})),
            (Role::Planner, "change_plan", edits),
        ] {
            let (result, call) = call(role, name, arguments);
            assert_eq!((result["isError"].clone(), call), (json!(true), None));
        }
    }

    /// The schema is written by hand, so check it against what the daemon understands.
    #[test]
    fn every_edit_in_the_schema_is_understood() {
        let tools = planning_tools();
        let schema = &tools[3]["inputSchema"]["properties"]["edits"]["items"]["oneOf"];
        let example = |name: &str| match name {
            "edit" => unreachable!(),
            "depends_on" => json!([1, "key"]),
            "into" => json!([{"key": "a", "title": "A", "description": "", "depends_on": ["b"]}]),
            "task" | "milestone" => json!(1),
            _ => json!("text"),
        };
        for edit in schema.as_array().unwrap() {
            let mut value = json!({});
            for (name, property) in edit["properties"].as_object().unwrap() {
                value[name] = match property.get("const") {
                    Some(name) => name.clone(),
                    None => example(name),
                };
            }
            let arguments = json!({"revision": 1, "reason": "x", "edits": [value]});
            let (result, call) = call(Role::Planner, "change_plan", arguments);
            assert_eq!(result["isError"], false, "{result}");
            assert!(matches!(
                call,
                Some(AgentCall::Plan(PlanCall::ChangePlan { .. }))
            ));
        }
    }

    #[test]
    fn notifications_get_no_answer() {
        let request = json!({ "method": "notifications/initialized" });
        assert_eq!(answer(&request, Role::Worker, |_| Ok(String::new())), None);
    }
}
