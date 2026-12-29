//! Running Codex. See `docs/decisions/0002-controlling-codex.md`.

use super::{AgentEvent, Launch, Role, describe};
use crate::config::Codex;
use crate::{Error, Result};
use choreographer_client::{RUN_VARIABLE, TOKEN_VARIABLE, start};
use serde_json::Value;
use std::process::Command;
use toml::{Table, Value as Setting};

/// Our MCP server. Codex merges servers with the same name, so this is not the name that the user
/// gives to the server for connected agents.
const SERVER: &str = "choreographer_run";

pub const LOST_SESSION: &str = "no rollout found";

/// What Codex shows instead of the output of a command that its sandbox blocked.
const BLOCKED: &str = "Command denied by sandbox";

/// Plugins and apps can bring MCP servers, which cannot be switched off one by one.
const WITHOUT: [&str; 4] = ["--disable", "plugins", "--disable", "apps"];

pub fn command(codex: &Codex, launch: &Launch<'_>) -> Result<Command> {
    let others = configured_servers(codex, launch)?;
    let mut command = Command::new(&codex.program);
    command.arg("exec");
    if launch.resume {
        command.arg("resume");
    }
    command.arg("--json").args(WITHOUT);
    if launch.role != Role::Worker {
        // The user's rules can allow commands to run outside the sandbox.
        command.arg("--ignore-rules");
    }
    if let Some(model) = &codex.model {
        command.args(["--model", model]);
    }
    // A resumed session does not keep these.
    for (name, value) in settings(launch, others) {
        command.arg("-c").arg(format!("{name}={value}"));
    }
    if let Some(session) = launch.session.filter(|_| launch.resume) {
        command.arg(session);
    }
    command.arg("-").env(TOKEN_VARIABLE, launch.token);
    Ok(command)
}

fn settings(launch: &Launch<'_>, others: Vec<String>) -> [(&'static str, Setting); 6] {
    let sandbox = match launch.role {
        Role::Worker => "workspace-write",
        Role::Planner | Role::Reviewer | Role::Comparer => "read-only",
    };
    let mut servers = Table::new();
    for name in others {
        servers.insert(name, table([("enabled", false.into())]));
    }
    servers.insert(SERVER.into(), our_server(launch));
    let mut variables = Table::new();
    for (name, value) in launch.variables {
        variables.insert((*name).into(), (*value).into());
    }
    // Only our server needs it.
    variables.insert(TOKEN_VARIABLE.into(), "".into());
    [
        ("sandbox_mode", sandbox.into()),
        // Nobody can answer, so a blocked action fails and the agent goes on.
        ("approval_policy", "never".into()),
        ("developer_instructions", launch.role.instructions().into()),
        ("mcp_servers", servers.into()),
        ("shell_environment_policy.set", variables.into()),
        // A filter of the user would also remove the variables above.
        (
            "shell_environment_policy.include_only",
            Setting::Array(Vec::new()),
        ),
    ]
}

/// Codex starts MCP servers outside its sandbox and passes on only the variables named here.
fn our_server(launch: &Launch<'_>) -> Setting {
    let env = launch.home.into_iter();
    let env = env.map(|(name, home)| (name, home.to_string_lossy().into_owned().into()));
    let tools = launch.role.tools().iter().copied().map(Setting::from);
    table([
        ("command", launch.server.to_string_lossy().as_ref().into()),
        ("args", vec!["mcp", launch.role.as_str()].into()),
        ("env", table(env)),
        ("env_vars", vec![TOKEN_VARIABLE, RUN_VARIABLE].into()),
        ("enabled_tools", Setting::Array(tools.collect())),
        ("default_tools_approval_mode", "approve".into()),
        // Otherwise a turn can begin without our tools when the server starts slowly.
        ("required", true.into()),
    ])
}

fn table<'a>(entries: impl IntoIterator<Item = (&'a str, Setting)>) -> Setting {
    let entries = entries.into_iter();
    Setting::Table(entries.map(|(name, value)| (name.into(), value)).collect())
}

/// The MCP servers from the settings of the user and the project. They have to be switched off:
/// they run outside the sandbox, and `choreographer mcp` could not see that it is inside a run.
fn configured_servers(codex: &Codex, launch: &Launch<'_>) -> Result<Vec<String>> {
    let failed =
        |reason: String| Error(format!("could not list the MCP servers of Codex: {reason}"));
    let mut list = Command::new(&codex.program);
    list.args(["mcp", "list", "--json"])
        .args(WITHOUT)
        .current_dir(launch.directory);
    let output = start::output(&mut list)
        .map_err(|error| failed(format!("could not start `{}`: {error}", codex.program)))?;
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        return Err(failed(errors.trim().into()));
    }
    let list: Value =
        serde_json::from_slice(&output.stdout).map_err(|error| failed(error.to_string()))?;
    let servers = list.as_array();
    let servers = servers.ok_or_else(|| failed("the answer is not a list".into()))?;
    let names = servers.iter().map(|server| server["name"].as_str());
    let names: Option<Vec<_>> = names.map(|name| name.map(str::to_owned)).collect();
    names.ok_or_else(|| failed("a server has no name".into()))
}

/// Reads one event of the output, and collects blocked actions until the turn ends.
pub fn event(event: &Value, denied: &mut Vec<String>) -> Option<AgentEvent> {
    let item = &event["item"];
    match event["type"].as_str()? {
        "thread.started" => Some(AgentEvent::Session(event["thread_id"].as_str()?.into())),
        "item.started" => tool(item).map(AgentEvent::ToolUse),
        "item.completed" => match item["type"].as_str()? {
            "agent_message" => {
                let text = item["text"].as_str()?.trim();
                Some(AgentEvent::Message(text.to_owned()))
            }
            // The query is not known before.
            "web_search" => Some(AgentEvent::ToolUse(describe("Search", item))),
            _ => {
                if item["aggregated_output"].as_str().map(str::trim) == Some(BLOCKED) {
                    // The whole script, because any line of it can be the reason.
                    let lines = script(item["command"].as_str()?).lines();
                    denied.push(format!("Shell: {}", lines.collect::<Vec<_>>().join("; ")));
                }
                None
            }
        },
        "turn.completed" => Some(finished(None, denied)),
        "turn.failed" => {
            let error = event["error"]["message"].as_str();
            Some(finished(
                Some(reason(error.unwrap_or("unknown error"))),
                denied,
            ))
        }
        // `error` events are about problems that Codex may still get over.
        _ => None,
    }
}

fn finished(error: Option<String>, denied: &mut Vec<String>) -> AgentEvent {
    AgentEvent::Finished {
        error,
        // Codex reports only tokens.
        cost_usd: None,
        denied: std::mem::take(denied),
    }
}

/// Errors from the API arrive as JSON inside the message.
fn reason(message: &str) -> String {
    let inner = serde_json::from_str::<Value>(message).ok();
    let inner = inner.and_then(|inner| Some(inner["error"]["message"].as_str()?.to_owned()));
    inner.unwrap_or_else(|| message.to_owned())
}

fn tool(item: &Value) -> Option<String> {
    match item["type"].as_str()? {
        "command_execution" => {
            let command = script(item["command"].as_str()?);
            let command = command.lines().next().unwrap_or_default();
            Some(format!("Shell: {command}"))
        }
        "mcp_tool_call" => Some(describe(item["tool"].as_str()?, &item["arguments"])),
        "file_change" => {
            let changes = item["changes"].as_array()?.iter();
            let paths: Vec<_> = changes.filter_map(|c| c["path"].as_str()).collect();
            Some(format!("Edit: {}", paths.join(", ")))
        }
        _ => None,
    }
}

/// Codex wraps every command in a login shell, such as `/bin/zsh -lc 'git status'`.
fn script(command: &str) -> &str {
    let script = command
        .split_once(" -lc ")
        .map_or(command, |(_, script)| script);
    ['\'', '"']
        .into_iter()
        .find_map(|quote| script.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(script)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{arguments, launch, read, shown};
    use super::*;
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// A program that only knows its MCP servers.
    fn codex(directory: &Path, answer: &str) -> Codex {
        let program = directory.join("codex");
        fs::write(&program, format!("#!/bin/sh\n{answer}\n")).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
        Codex {
            program: program.to_str().unwrap().into(),
            model: Some("m".into()),
        }
    }

    /// The settings on the command line, as Codex reads them.
    fn parsed(line: &[String]) -> Table {
        let pairs = line.windows(2).filter(|pair| pair[0] == "-c");
        let text: Vec<_> = pairs.map(|pair| pair[1].as_str()).collect();
        text.join("\n").parse().unwrap()
    }

    const NO_SERVERS: &str = "echo '[]'";

    #[test]
    fn each_role_gets_its_sandbox_and_tools() {
        let temp = tempfile::tempdir().unwrap();
        let codex = codex(temp.path(), NO_SERVERS);
        for (role, sandbox) in [
            (Role::Worker, "workspace-write"),
            (Role::Planner, "read-only"),
            (Role::Reviewer, "read-only"),
            (Role::Comparer, "read-only"),
        ] {
            let line = arguments(&command(&codex, &launch(role, temp.path())).unwrap());
            assert_eq!(line[..2], ["exec", "--json"]);
            assert_eq!(line.last().unwrap(), "-");
            let ignored = line.contains(&"--ignore-rules".into());
            assert_eq!(ignored, role != Role::Worker);
            let settings = parsed(&line);
            assert_eq!(settings["sandbox_mode"].as_str(), Some(sandbox));
            assert_eq!(settings["approval_policy"].as_str(), Some("never"));
            let instructions = settings["developer_instructions"].as_str();
            assert_eq!(instructions, Some(role.instructions()));
            let server = &settings["mcp_servers"][SERVER];
            assert_eq!(server["args"][1].as_str(), Some(role.as_str()));
            assert_eq!(server["env"]["CHOREOGRAPHER_HOME"].as_str(), Some("/h"));
            let tools = server["enabled_tools"].as_array().unwrap();
            assert_eq!(tools.len(), role.tools().len());
            let mut tools = tools.iter();
            let reports = tools.any(|tool| tool.as_str() == Some("report_progress"));
            assert_eq!(reports, role == Role::Worker);
        }
    }

    #[test]
    fn the_token_is_only_in_the_environment_and_only_for_our_server() {
        let temp = tempfile::tempdir().unwrap();
        let codex = codex(temp.path(), NO_SERVERS);
        let command = command(&codex, &launch(Role::Worker, temp.path())).unwrap();
        let line = arguments(&command);
        assert!(!line.join(" ").contains("secret-token"));
        let mut env = command.get_envs();
        assert!(env.any(|(name, value)| name == TOKEN_VARIABLE
            && value.is_some_and(|value| value == "secret-token")));
        let policy = &parsed(&line)["shell_environment_policy"];
        assert_eq!(policy["set"][TOKEN_VARIABLE].as_str(), Some(""));
        assert_eq!(policy["set"]["MARK"].as_str(), Some("run 1"));
        assert_eq!(policy["include_only"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_resumed_session_gets_the_same_settings() {
        let temp = tempfile::tempdir().unwrap();
        let codex = codex(temp.path(), NO_SERVERS);
        let mut launch = launch(Role::Worker, temp.path());
        let new = arguments(&command(&codex, &launch).unwrap());
        (launch.session, launch.resume) = (Some("t-1"), true);
        let resumed = arguments(&command(&codex, &launch).unwrap());
        assert_eq!(resumed[..3], ["exec", "resume", "--json"]);
        assert_eq!(resumed[resumed.len() - 2..], ["t-1", "-"]);
        assert_eq!(resumed[2..resumed.len() - 2], new[1..new.len() - 1]);
    }

    #[test]
    fn other_servers_are_switched_off() {
        let temp = tempfile::tempdir().unwrap();
        let list = r#"echo '[{"name":"choreographer"},{"name":"odd.na\"me"}]'"#;
        let codex = codex(temp.path(), list);
        let line = command(&codex, &launch(Role::Worker, temp.path())).unwrap();
        let servers = &parsed(&arguments(&line))["mcp_servers"];
        for name in ["choreographer", "odd.na\"me"] {
            assert_eq!(servers[name]["enabled"].as_bool(), Some(false));
        }
        assert_eq!(servers.as_table().unwrap().len(), 3);
    }

    #[test]
    fn nothing_starts_if_the_other_servers_are_unknown() {
        let temp = tempfile::tempdir().unwrap();
        for (answer, reason) in [
            ("echo 'bad settings' >&2; exit 1", "bad settings"),
            ("echo '{}'", "not a list"),
            ("echo '[{}]'", "no name"),
        ] {
            let codex = codex(temp.path(), answer);
            let error = command(&codex, &launch(Role::Worker, temp.path())).unwrap_err();
            assert!(error.0.contains(reason), "{error}");
        }
    }

    // Shortened from the output of codex-cli 0.180.0.
    #[test]
    fn reads_a_turn() {
        let output = r#"
{"type":"thread.started","thread_id":"01a2bded-5d5c-79d1-b9de-11217c0aa65b"}
{"type":"turn.started"}
{"type":"item.started","item":{"id":"item_0","type":"tool_call","tool":"exec"}}
{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc 'git status --short'","aggregated_output":"","exit_code":null,"status":"in_progress"}}
{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc 'git status --short'","aggregated_output":"","exit_code":0,"status":"completed"}}
{"type":"item.started","item":{"id":"item_8","type":"file_change","changes":[{"path":"/w/a.txt","kind":"add"}],"status":"in_progress"}}
{"type":"item.completed","item":{"id":"item_8","type":"file_change","changes":[{"path":"/w/a.txt","kind":"add"}],"status":"completed"}}
{"type":"item.started","item":{"id":"item_7","type":"mcp_tool_call","server":"choreographer_run","tool":"ask_question","arguments":{"question":"Which?\nmore"},"result":null,"error":null,"status":"in_progress"}}
{"type":"item.completed","item":{"id":"item_7","type":"mcp_tool_call","server":"choreographer_run","tool":"ask_question","arguments":{"question":"Which?\nmore"},"result":{"content":[{"type":"text","text":"Sent."}],"structured_content":null},"error":null,"status":"completed"}}
{"type":"item.completed","item":{"id":"item_9","type":"agent_message","text":"Done."}}
{"type":"turn.completed","usage":{"input_tokens":3,"cached_input_tokens":0,"cache_write_input_tokens":0,"output_tokens":3,"reasoning_output_tokens":0}}"#;
        let session = "01a2bded-5d5c-79d1-b9de-11217c0aa65b".to_owned();
        let events = read(output);
        assert_eq!(events[0], AgentEvent::Session(session));
        let is_model = |event: &AgentEvent| matches!(event, AgentEvent::Model(_));
        assert!(!events.iter().any(is_model), "Codex does not report it");
        assert_eq!(
            shown(output),
            [
                "> Shell: git status --short",
                "> Edit: /w/a.txt",
                "> ask_question: Which?",
                "Done.",
                "Turn ended"
            ]
        );
    }

    #[test]
    fn reports_blocked_commands_at_the_end_of_the_turn() {
        let output = r#"
{"type":"item.completed","item":{"id":"item_3","type":"command_execution","command":"/bin/zsh -lc \"curl https://example.com\"","aggregated_output":"curl: (6) Could not resolve host: example.com\n","exit_code":6,"status":"failed"}}
{"type":"item.completed","item":{"id":"item_4","type":"command_execution","command":"/bin/zsh -lc 'echo hi\ntouch ~/probe'","aggregated_output":"Command denied by sandbox","exit_code":1,"status":"failed"}}
{"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":3}}
{"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":3}}"#;
        assert_eq!(
            shown(output),
            [
                "Turn ended. Not allowed: Shell: echo hi; touch ~/probe",
                "Turn ended"
            ]
        );
    }

    #[test]
    fn only_a_failed_turn_is_a_failure() {
        let output = r#"
{"type":"error","message":"Reconnecting... waiting for network (Connection failed: error sending request)"}
{"type":"turn.failed","error":{"message":"{\"error\":{\"message\":\"The model does not exist\",\"type\":\"invalid_request_error\"}}"}}"#;
        assert_eq!(shown(output), ["Turn failed: The model does not exist"]);
    }
}
