//! Running Claude Code. See `docs/decisions/0001-controlling-claude.md`.

use super::{AgentEvent, Launch, Role, describe};
use crate::Result;
use crate::config::Claude;
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

/// The MCP server name, which is part of the tool names that Claude sees.
const SERVER: &str = "choreographer";

pub const LOST_SESSION: &str = "No conversation found";

pub fn command(claude: &Claude, launch: &Launch<'_>) -> Result<Command> {
    let mcp_config = launch.files.join("mcp.json");
    write_mcp_config(launch, &mcp_config)?;
    let tools = launch.role.tools().iter();
    let tools: Vec<_> = tools.map(|tool| format!("mcp__{SERVER}__{tool}")).collect();
    let mut command = Command::new(&claude.program);
    command
        .args(["-p", "--verbose", "--output-format", "stream-json"])
        .args(["--permission-mode", "auto", "--permission-prompts", "none"])
        .args(["--append-system-prompt", launch.role.instructions()])
        .args(["--strict-mcp-config", "--mcp-config"])
        .arg(mcp_config)
        .arg("--allowedTools")
        .arg(tools.join(","));
    if let Some(session) = launch.session {
        let option = if launch.resume {
            "--resume"
        } else {
            "--session-id"
        };
        command.args([option, session]);
    }
    if launch.role != Role::Worker {
        // It cannot change anything, not even with a command.
        command.args(["--tools", "Read,Grep,Glob"]);
    }
    if let Some(model) = &claude.model {
        command.args(["--model", model]);
    }
    if let Some(cost) = launch.cost_usd {
        command.args(["--max-budget-usd", &cost.to_string()]);
    }
    Ok(command)
}

/// Tells the agent how to reach us. The file holds the run's token, so it is private.
fn write_mcp_config(launch: &Launch<'_>, file: &Path) -> Result<()> {
    let mut env = json!({ choreographer_client::TOKEN_VARIABLE: launch.token });
    if let Some((name, home)) = launch.home {
        env[name] = json!(home);
    }
    let server = json!({
        "command": launch.server,
        "args": ["mcp", launch.role.as_str()],
        "env": env,
    });
    let config = json!({ "mcpServers": { SERVER: server } });
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(file)?;
    Ok(write!(file, "{config}")?)
}

/// Reads one event of the output.
pub fn events(event: &Value) -> Vec<AgentEvent> {
    match event["type"].as_str() {
        Some("assistant") => {
            let blocks = event["message"]["content"].as_array();
            blocks.into_iter().flatten().filter_map(block).collect()
        }
        Some("result") => vec![finished(event)],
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

#[cfg(test)]
mod tests {
    use super::super::tests::{arguments, launch, read, shown};
    use super::*;

    #[test]
    fn each_role_gets_its_tools_and_the_token_stays_in_a_private_file() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        for role in [Role::Worker, Role::Planner, Role::Reviewer] {
            let mut launch = launch(role, temp.path());
            launch.session = Some("s-1");
            let line = arguments(&command(&Claude::default(), &launch).unwrap());
            let after = |name| line.iter().skip_while(|a| *a != name).nth(1).cloned();
            assert_eq!(after("--session-id").as_deref(), Some("s-1"));
            assert_eq!(after("--resume"), None);
            assert_eq!(after("--tools").is_some(), role != Role::Worker);
            let tools = after("--allowedTools").unwrap();
            assert_eq!(tools.split(',').count(), role.tools().len());
            assert!(!line.join(" ").contains("secret-token"));

            let file = temp.path().join("mcp.json");
            let mode = file.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let config = std::fs::read_to_string(file).unwrap();
            assert!(config.contains("secret-token") && config.contains(role.as_str()));
        }
    }

    #[test]
    fn a_session_is_continued() {
        let temp = tempfile::tempdir().unwrap();
        let mut launch = launch(Role::Worker, temp.path());
        (launch.session, launch.resume) = (Some("s-1"), true);
        let line = arguments(&command(&Claude::default(), &launch).unwrap()).join(" ");
        assert!(line.contains("--resume s-1") && !line.contains("--session-id"));
    }

    // Shortened from the output of Claude Code 2.1.358.
    #[test]
    fn reads_messages_and_tool_calls() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"text","text":"Writing."},
            {"type":"tool_use","name":"Write","input":{"file_path":"/w/a.txt","content":"hi"}},
            {"type":"tool_use","name":"mcp__choreographer__submit_work","input":{"outcome":"changed","summary":"Done\nmore"}}]}}"#
            .replace('\n', "");
        let lines = shown(&line.replace("Donemore", "Done\\nmore"));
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
            read(line),
            [AgentEvent::Finished {
                error,
                cost_usd,
                denied
            }]
        );

        let line = r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true}"#;
        assert_eq!(shown(line), ["Turn failed: error_max_budget_usd"]);
    }
}
