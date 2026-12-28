//! The MCP server through which agents report to the daemon.

use choreographer_client::{Client, Paths, TOKEN_VARIABLE};
use choreographer_core::protocol::{Command, Reply, WorkerCall};
use serde_json::{Value, json};
use std::error::Error;
use std::io::{BufRead, Write, stdin, stdout};

/// Answers requests until the agent closes the connection.
pub fn serve(paths: &Paths) -> Result<(), Box<dyn Error>> {
    let token = std::env::var(TOKEN_VARIABLE)
        .map_err(|_| "this command is started by the agents that Choreographer runs")?;
    for line in stdin().lock().lines() {
        let answer = match serde_json::from_str::<Value>(&line?) {
            Ok(request) => answer(&request, |call| report(paths, &token, call)),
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

fn report(paths: &Paths, token: &str, call: WorkerCall) -> Result<(), String> {
    let mut client = Client::connect(paths).map_err(|error| error.to_string())?;
    let token = token.to_owned();
    match client.request(Command::Worker { token, call }) {
        Ok(Reply::Error { message }) => Err(message),
        Ok(_) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// Notifications have no ID and get no answer.
fn answer(request: &Value, report: impl Fn(WorkerCall) -> Result<(), String>) -> Option<Value> {
    let id = request.get("id")?;
    let params = &request["params"];
    let result = match request["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "choreographer", "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let result = read_call(params).and_then(report);
            let (text, failed) = match result {
                Ok(()) => ("Received. End your turn now.".to_owned(), false),
                Err(error) => (error, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        method => return Some(failure(id, -32601, &format!("unknown method {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn read_call(params: &Value) -> Result<WorkerCall, String> {
    let mut call = params["arguments"].clone();
    if !call.is_object() {
        return Err("the arguments must be an object".into());
    }
    call["tool"] = params["name"].clone();
    serde_json::from_value(call).map_err(|error| error.to_string())
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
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
    use std::cell::RefCell;

    fn call(name: &str, arguments: Value) -> (Value, Option<WorkerCall>) {
        let received = RefCell::new(None);
        let params = json!({ "name": name, "arguments": arguments });
        let request = json!({ "id": 1, "method": "tools/call", "params": params });
        let answer = answer(&request, |call| {
            received.replace(Some(call));
            Ok(())
        });
        (answer.unwrap()["result"].clone(), received.into_inner())
    }

    #[test]
    fn calls_reach_the_daemon() {
        let (result, call) = call(
            "submit_work",
            json!({"outcome": "changed", "summary": "Done"}),
        );
        assert_eq!(result["isError"], false);
        let (outcome, summary) = (Outcome::Changed, "Done".into());
        assert_eq!(call, Some(WorkerCall::SubmitWork { outcome, summary }));
    }

    #[test]
    fn mistakes_are_explained_to_the_agent() {
        for (name, arguments) in [
            (
                "submit_work",
                json!({"outcome": "perfect", "summary": "Done"}),
            ),
            ("submit_work", json!(null)),
            ("other", json!({})),
        ] {
            let (result, call) = call(name, arguments);
            assert_eq!((result["isError"].clone(), call), (json!(true), None));
        }
    }

    #[test]
    fn notifications_get_no_answer() {
        let request = json!({ "method": "notifications/initialized" });
        assert_eq!(answer(&request, |_| Ok(())), None);
    }
}
