//! Running Claude Code. See `docs/decisions/0001-controlling-claude.md`.

use crate::config::Claude;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const ROLE: &str = "You are a worker in Choreographer, which runs several coding agents in \
parallel. You work alone in your own git worktree, and nobody reads your messages while you work.

- Do only the task you were given. Mention other problems you notice in your summary.
- Do not commit, push or switch branches. Choreographer commits your changes.
- When the work is complete, call submit_work and end your turn.
- If you cannot continue without a decision, or if an action that you need is denied, call \
ask_question and end your turn. The answer arrives as the next message.
- Every turn must end with one of these two calls.";

/// The MCP server name, which is part of the tool names that Claude sees.
pub const SERVER: &str = "choreographer";

pub struct Launch<'a> {
    pub session: &'a str,
    /// Continue the session instead of creating it.
    pub resume: bool,
    pub directory: &'a Path,
    pub mcp_config: &'a Path,
    pub cost_usd: Option<f64>,
}

/// Something that an agent did, in a form that does not depend on the agent.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    Message(String),
    ToolUse(String),
    /// The turn ended.
    Finished {
        error: Option<String>,
        cost_usd: Option<f64>,
        /// Actions that were not allowed.
        denied: Vec<String>,
    },
}

/// Prepares a turn. The prompt goes to standard input.
pub fn command(claude: &Claude, launch: &Launch<'_>) -> Command {
    let mut command = Command::new(&claude.program);
    command
        .args(["-p", "--verbose", "--output-format", "stream-json"])
        .args(["--permission-mode", "auto", "--permission-prompts", "none"])
        .args(["--append-system-prompt", ROLE])
        .args(["--strict-mcp-config", "--mcp-config"])
        .arg(launch.mcp_config)
        .arg("--allowedTools")
        .arg(format!(
            "mcp__{SERVER}__submit_work,mcp__{SERVER}__ask_question"
        ))
        .arg(if launch.resume {
            "--resume"
        } else {
            "--session-id"
        })
        .arg(launch.session)
        .current_dir(launch.directory);
    if let Some(model) = &claude.model {
        command.args(["--model", model]);
    }
    if let Some(cost) = launch.cost_usd {
        command.args(["--max-budget-usd", &cost.to_string()]);
    }
    // The daemon may have been started from a Claude session.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLAUDE") {
            command.env_remove(name);
        }
    }
    command
}

/// Reads one line of output. Lines that do not matter to us give no events.
pub fn parse(line: &str) -> Vec<AgentEvent> {
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    match event["type"].as_str() {
        Some("assistant") => {
            let blocks = event["message"]["content"].as_array();
            blocks.into_iter().flatten().filter_map(block).collect()
        }
        Some("result") => vec![finished(&event)],
        _ => Vec::new(),
    }
}

fn block(block: &Value) -> Option<AgentEvent> {
    match block["type"].as_str()? {
        "text" => Some(AgentEvent::Message(
            block["text"].as_str()?.trim().to_owned(),
        )),
        "tool_use" => Some(AgentEvent::ToolUse(describe(
            block["name"].as_str()?,
            &block["input"],
        ))),
        _ => None,
    }
}

fn finished(event: &Value) -> AgentEvent {
    let failed = event["is_error"] == true || event["subtype"] != "success";
    let error = failed.then(|| {
        let errors = event["errors"].as_array().into_iter().flatten();
        let errors: Vec<_> = errors.filter_map(Value::as_str).collect();
        let text = event["result"].as_str().map(str::to_owned);
        let text = text.filter(|text| !text.is_empty());
        text.or_else(|| (!errors.is_empty()).then(|| errors.join("\n")))
            .unwrap_or_else(|| event["subtype"].as_str().unwrap_or("unknown error").into())
    });
    let denials = event["permission_denials"].as_array();
    AgentEvent::Finished {
        error,
        cost_usd: event["total_cost_usd"].as_f64(),
        denied: denials
            .into_iter()
            .flatten()
            .filter_map(|d| Some(describe(d["tool_name"].as_str()?, &d["tool_input"])))
            .collect(),
    }
}

/// A tool call in one line: the name and the input that says the most.
fn describe(name: &str, input: &Value) -> String {
    let name = name.rsplit("__").next().unwrap_or(name);
    let telling = [
        "command",
        "file_path",
        "pattern",
        "url",
        "query",
        "question",
        "summary",
    ];
    let detail = telling.iter().find_map(|key| input[key].as_str());
    match detail.and_then(|detail| detail.lines().next()) {
        Some(detail) => format!("{name}: {detail}"),
        None => name.to_owned(),
    }
}

impl AgentEvent {
    /// The line that users see while they follow a worker.
    pub fn line(&self) -> String {
        match self {
            AgentEvent::Message(text) => text.clone(),
            AgentEvent::ToolUse(text) => format!("> {text}"),
            AgentEvent::Finished {
                error: Some(error), ..
            } => format!("Turn failed: {error}"),
            AgentEvent::Finished { denied, .. } if !denied.is_empty() => {
                format!("Turn ended. Not allowed: {}", denied.join(", "))
            }
            AgentEvent::Finished { .. } => "Turn ended".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shortened from the output of Claude Code 2.1.358.
    #[test]
    fn reads_messages_and_tool_calls() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"text","text":"Writing."},
            {"type":"tool_use","name":"Write","input":{"file_path":"/w/a.txt","content":"hi"}},
            {"type":"tool_use","name":"mcp__choreographer__submit_work","input":{"outcome":"changed","summary":"Done\nmore"}}]}}"#
            .replace('\n', "");
        let lines: Vec<_> = parse(&line.replace("Donemore", "Done\\nmore"))
            .iter()
            .map(AgentEvent::line)
            .collect();
        assert_eq!(
            lines,
            ["Writing.", "> Write: /w/a.txt", "> submit_work: Done"]
        );
    }

    #[test]
    fn reads_results_with_denials_and_errors() {
        let line = r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.5,"permission_denials":[{"tool_name":"Bash","tool_input":{"command":"git push"}}]}"#;
        let denied = vec!["Bash: git push".to_owned()];
        let (error, cost_usd) = (None, Some(0.5));
        assert_eq!(
            parse(line),
            [AgentEvent::Finished {
                error,
                cost_usd,
                denied
            }]
        );

        let line = r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true}"#;
        assert_eq!(parse(line)[0].line(), "Turn failed: error_max_budget_usd");
    }

    #[test]
    fn ignores_everything_else() {
        for line in ["", "not json", r#"{"type":"system","subtype":"init"}"#] {
            assert_eq!(parse(line), []);
        }
    }
}
