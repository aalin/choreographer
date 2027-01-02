//! Running Codex. See `docs/decisions/0002-controlling-codex.md`.

use super::calls::{Calls, Origin, add_changes, change};
use super::{Agent, AgentEvent, Launch, NotReady, Role, Unusable};
use crate::tokens::PerModel;
use crate::{Error, text};
use choreographer_client::{RUN_VARIABLE, TOKEN_VARIABLE, start};
use choreographer_core::activity::{Call, CallState, ChangeKind, Step, StepState};
use choreographer_core::usage::Tokens;
use serde_json::Value;
use std::ffi::OsString;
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

/// Says what the user can do about an error. Codex passes on what the API answers, which differs
/// between kinds of login, so its own words stay.
pub fn explain(codex: &Agent, error: String) -> String {
    let model = codex.model.as_deref();
    let what = match codex.effort {
        Some(effort) if error.contains("reasoning") => format!("the effort {:?}", effort.as_str()),
        _ => match model.filter(|model| error.contains(model)) {
            Some(model) => format!("the model {model:?}"),
            None => return error,
        },
    };
    format!(
        "Codex cannot use {what}: {error} Correct this in your config.toml or choreographer.toml, \
         then try again."
    )
}

/// The commands to log in, the variable with a key, the command to update, and a version that is
/// known to work. `codex exec` ignores `OPENAI_API_KEY`.
pub const SOLUTIONS: (&str, &str, &str, &str) = ("login", "CODEX_API_KEY", "update", "0.180.0");

/// How a line begins that rejects one of our options or a name of a feature.
const UNKNOWN_OPTIONS: [&str; 2] = [
    "error: unexpected argument '",
    "Error: Unknown feature flag: ",
];

pub fn unusable(line: &str) -> Option<Unusable> {
    if line.starts_with("Error: Not logged in.") {
        return Some(Unusable::LoggedOut);
    }
    let is_unknown = UNKNOWN_OPTIONS.iter().any(|start| line.starts_with(start));
    is_unknown.then(|| Unusable::TooOld(line.into()))
}

/// Whether the provider did not accept the user, from the error of a failed turn.
fn rejected(error: &str) -> Option<Unusable> {
    let reason = error.strip_prefix("unexpected status 401 Unauthorized: ")?;
    Some(match reason.starts_with("Incorrect API key") {
        true => Unusable::RejectedKey,
        false => Unusable::RejectedLogin,
    })
}

pub fn command(codex: &Agent, launch: &Launch<'_>) -> Result<Command, NotReady> {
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
    } else {
        // A login shell puts the directories of the system and of Homebrew in front of our `PATH`.
        command.args(["-c", "allow_login_shell=false"]);
    }
    if let Some(model) = &codex.model {
        command.args(["--model", model]);
    }
    if let Some(effort) = codex.effort {
        command.args(["--effort", effort.as_str()]);
    }
    // A resumed session does not keep these.
    for (name, value) in settings(codex, launch, others) {
        command.arg("-c").arg(format!("{name}={value}"));
    }
    for image in &launch.images.files {
        // As two arguments, it would take what follows for more images.
        let mut option = OsString::from("--image=");
        option.push(image);
        command.arg(option);
    }
    if let Some(session) = launch.session.filter(|_| launch.resume) {
        command.arg(session);
    }
    command.arg("-").env(TOKEN_VARIABLE, launch.token);
    Ok(command)
}

fn settings(
    codex: &Agent,
    launch: &Launch<'_>,
    others: Vec<String>,
) -> Vec<(&'static str, Setting)> {
    let sandbox = match launch.role {
        Role::Worker if !codex.read_only => "workspace-write",
        Role::Worker
        | Role::Planner
        | Role::Idea
        | Role::Architect
        | Role::Reviewer
        | Role::Comparer => "read-only",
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
    let mut settings = vec![
        ("sandbox_mode", sandbox.into()),
        // Nobody can answer, so a blocked action fails and the agent goes on.
        ("approval_policy", "never".into()),
        ("developer_instructions", launch.instructions().into()),
        ("mcp_servers", servers.into()),
        ("shell_environment_policy.set", variables.into()),
        // A filter of the user would also remove the variables above.
        (
            "shell_environment_policy.include_only",
            Setting::Array(Vec::new()),
        ),
    ];
    settings.extend(distrust(launch));
    settings
}

/// Leaves out the repository's own settings, also if the user has trusted it in Codex.
fn distrust(launch: &Launch<'_>) -> Option<(&'static str, Setting)> {
    let checkouts = &launch.left_out.checkouts;
    let level = || table([("trust_level", "untrusted".into())]);
    let projects = checkouts
        .iter()
        .map(|path| (path.to_string_lossy().into_owned(), level()));
    (!checkouts.is_empty()).then(|| ("projects", Setting::Table(projects.collect())))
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
fn configured_servers(codex: &Agent, launch: &Launch<'_>) -> Result<Vec<String>, NotReady> {
    let failed =
        |reason: String| Error(format!("could not list the MCP servers of Codex: {reason}"));
    let mut list = Command::new(&codex.program);
    list.args(["mcp", "list", "--json"])
        .args(WITHOUT)
        .current_dir(launch.directory);
    // Switching off a server that the turn does not know would be an error.
    if let Some((name, value)) = distrust(launch) {
        list.arg("-c").arg(format!("{name}={value}"));
    }
    let output =
        start::output(&mut list).map_err(|error| codex.not_started(&error, launch.directory))?;
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        return Err(match codex.unusable(&errors) {
            Some(why) => NotReady::Unusable(why),
            None => failed(errors.trim().into()).into(),
        });
    }
    let list: Value =
        serde_json::from_slice(&output.stdout).map_err(|error| failed(error.to_string()))?;
    let servers = list.as_array();
    let servers = servers.ok_or_else(|| failed("the answer is not a list".into()))?;
    let names = servers.iter().map(|server| server["name"].as_str());
    let names: Option<Vec<_>> = names.map(|name| name.map(str::to_owned)).collect();
    Ok(names.ok_or_else(|| failed("a server has no name".into()))?)
}

/// Reads one event of the output, and collects blocked actions until the turn ends.
pub fn events(event: &Value, calls: &mut Calls, denied: &mut Vec<String>) -> Vec<AgentEvent> {
    let item = &event["item"];
    let one = match event["type"].as_str() {
        Some("thread.started") => {
            let thread = event["thread_id"].as_str();
            thread.map(|thread| AgentEvent::Session(thread.into()))
        }
        // Only lists of steps change on the way.
        Some("item.started" | "item.updated") => begin(item, calls),
        Some("item.completed") => return completed(item, calls, denied),
        Some("turn.completed") => {
            let tokens = session_tokens(&event["usage"]).into_iter();
            return tokens.chain([finished(None, denied)]).collect();
        }
        Some("turn.failed") => {
            let error = event["error"]["message"].as_str();
            let error = reason(error.unwrap_or("unknown error"));
            let mut finished = finished(Some(text::target(&error)), denied);
            if let AgentEvent::Finished { unusable, .. } = &mut finished {
                *unusable = rejected(&error);
            }
            Some(finished)
        }
        // `error` events are about problems that Codex may still get over.
        _ => None,
    };
    one.into_iter().collect()
}

fn begin(item: &Value, calls: &mut Calls) -> Option<AgentEvent> {
    let call = call(item)?;
    let id = item["id"].as_str().unwrap_or_default();
    Some(calls.begin(id, Origin::default(), call, Value::Null))
}

fn completed(item: &Value, calls: &mut Calls, denied: &mut Vec<String>) -> Vec<AgentEvent> {
    if item["type"] == "agent_message" {
        let text = item["text"].as_str().unwrap_or_default();
        return calls.message(Origin::default(), text).into_iter().collect();
    }
    if let Some(command) = item["command"].as_str()
        && item["aggregated_output"].as_str().map(str::trim) == Some(BLOCKED)
    {
        // The whole script, because any line of it can be the reason.
        let lines: Vec<_> = script(command).lines().collect();
        denied.push(format!("Shell: {}", text::target(&lines.join("; "))));
    }
    let id = item["id"].as_str().unwrap_or_default();
    // Some items have no start, or say only at the end what they are about.
    let is_known = calls.is_open(id);
    let began = if is_known && item["type"] != "web_search" {
        None
    } else {
        begin(item, calls)
    };
    let mut ended = calls.end(id, None, |call, _| finish(call, item));
    if let Some(AgentEvent::Did(entry)) = &mut ended
        && !is_known
    {
        // Codex did not say when it began.
        entry.took = None;
    }
    let opened = match &ended {
        Some(AgentEvent::Did(entry)) => calls.opened(entry.id, None, &item["result"]["content"]),
        _ => None,
    };
    // Nobody has to see that it began.
    opened.into_iter().chain(ended.or(began)).collect()
}

/// Adds the result to its call. Codex reports no diffs, and not how long something was.
fn finish(call: &mut Call, item: &Value) {
    let has_failed = item["status"] == "failed"
        || item["exit_code"].as_i64().is_some_and(|code| code != 0)
        || item["error"].is_object();
    if has_failed {
        call.state = CallState::Failed;
        // It has changed nothing.
        call.changes.clear();
        call.more_changes = 0;
    }
    match item["type"].as_str() {
        Some("command_execution") => {
            let output = item["aggregated_output"].as_str().unwrap_or_default();
            let code = item["exit_code"].as_i64().filter(|code| *code != 0);
            call.output = text::output(&match code {
                Some(code) => format!("Exit code {code}\n{output}"),
                None => output.to_owned(),
            });
        }
        Some("mcp_tool_call") => {
            let error = item["error"]["message"].as_str();
            if error.is_none() && super::OUR_TOOLS.contains(&call.name.as_str()) {
                return;
            }
            let blocks = item["result"]["content"].as_array().into_iter().flatten();
            let texts = blocks.filter_map(|block| block["text"].as_str());
            let texts = error.map_or_else(|| texts.collect::<Vec<_>>().join("\n"), Into::into);
            call.output = text::output(&texts);
        }
        Some("todo_list") => call.steps = steps(item),
        _ => {}
    }
}

fn steps(item: &Value) -> Vec<Step> {
    let items = item["items"].as_array().into_iter().flatten();
    let mut has_current = false;
    let items = items.filter_map(|step| {
        let state = if step["completed"] == true {
            StepState::Done
        } else if !std::mem::replace(&mut has_current, true) {
            // Codex does not say which one it is.
            StepState::Current
        } else {
            StepState::Open
        };
        let text = text::target(step["text"].as_str()?);
        Some(Step { text, state })
    });
    items.collect()
}

fn finished(error: Option<String>, denied: &mut Vec<String>) -> AgentEvent {
    AgentEvent::Finished {
        error,
        is_refused: false,
        unusable: None,
        // Codex reports only tokens.
        cost_usd: None,
        denied: std::mem::take(denied),
    }
}

/// The sums of the session so far. Their input includes what was read from the cache or written to
/// it. A turn without an answer of the model reports zeros, which say nothing about the session.
fn session_tokens(usage: &Value) -> Option<AgentEvent> {
    let count = |name: &str| usage[name].as_u64().unwrap_or(0);
    let cache_write = count("cache_write_input_tokens");
    let cache_read = count("cached_input_tokens");
    let tokens = Tokens {
        input: count("input_tokens")
            .saturating_sub(cache_write)
            .saturating_sub(cache_read),
        cache_write,
        cache_read,
        output: count("output_tokens"),
    };
    let mut all = PerModel::default();
    all.add("", tokens);
    (!all.is_empty()).then_some(AgentEvent::SessionTokens(all))
}

/// Errors from the API arrive as JSON inside the message.
fn reason(message: &str) -> String {
    let inner = serde_json::from_str::<Value>(message).ok();
    let inner = inner.and_then(|inner| Some(inner["error"]["message"].as_str()?.to_owned()));
    inner.unwrap_or_else(|| message.to_owned())
}

pub fn call(item: &Value) -> Option<Call> {
    let call = |name: &str, target: &str| Call::new(name, text::target(target));
    match item["type"].as_str()? {
        "command_execution" => Some(call("Shell", script(item["command"].as_str()?))),
        // Our tools have the same names and arguments for every agent.
        "mcp_tool_call" => Some(super::claude::call(
            item["tool"].as_str()?,
            &item["arguments"],
        )),
        "web_search" => Some(call("Search", item["query"].as_str().unwrap_or_default())),
        "todo_list" => {
            let mut call = call("Plan", "");
            call.steps = steps(item);
            Some(call)
        }
        "file_change" => {
            let changes = item["changes"].as_array()?.iter();
            let changes = changes.filter_map(|one| Some((one["path"].as_str()?, &one["kind"])));
            let paths: Vec<_> = changes.clone().map(|(path, _)| path).collect();
            let mut call = call("Edit", &paths.join(", "));
            let changes = changes.map(|(path, kind)| {
                let kind = match kind.as_str() {
                    Some("add") => ChangeKind::Added,
                    Some("delete") => ChangeKind::Deleted,
                    _ => ChangeKind::Changed,
                };
                change(path, kind, Vec::new())
            });
            add_changes(&mut call, changes);
            Some(call)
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
    use super::super::tests::{agent, arguments, call, launch, log, read, shown};
    use super::super::{LeftOut, Reader};
    use super::*;
    use crate::config::Provider;
    use crate::images::Attached;
    use choreographer_core::activity::{Entry, What};
    use choreographer_core::model::Effort;
    use serde_json::json;
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// A program that only knows its MCP servers.
    fn codex(directory: &Path, answer: &str) -> Agent {
        let program = directory.join("codex");
        fs::write(&program, format!("#!/bin/sh\n{answer}\n")).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
        Agent {
            program: program.to_str().unwrap().into(),
            model: Some("m".into()),
            ..agent(Provider::Codex)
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
            (Role::Idea, "read-only"),
            (Role::Architect, "read-only"),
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
        // Before the approval, only the sandbox is another one.
        let before = Agent {
            read_only: true,
            ..codex
        };
        let before = arguments(&super::command(&before, &launch).unwrap());
        let differs = |(one, other): &(&String, &String)| one != other;
        let mut other = before.iter().zip(&resumed).filter(differs);
        assert_eq!(other.next().unwrap().0, "sandbox_mode=\"read-only\"");
        assert_eq!(other.next(), None);
    }

    #[test]
    fn the_effort_is_only_passed_if_it_is_set() {
        let temp = tempfile::tempdir().unwrap();
        let mut codex = codex(temp.path(), NO_SERVERS);
        let line = |codex: &Agent| {
            let command = command(codex, &launch(Role::Reviewer, temp.path()));
            arguments(&command.unwrap())
        };
        assert!(!line(&codex).contains(&"--effort".into()));
        codex.effort = Some(Effort::Ultra);
        let options = ["--model", "m", "--effort", "ultra"];
        assert!(line(&codex).windows(4).any(|part| part == options));
    }

    #[test]
    fn a_wrong_model_and_a_missing_program_are_explained() {
        let temp = tempfile::tempdir().unwrap();
        let mut codex = codex(temp.path(), NO_SERVERS);
        codex.model = Some("no-such-model".into());
        // Reported by codex-cli 0.180.0 with a real login.
        let error = "The 'no-such-model' model is not supported when using Codex with a ChatGPT \
                     account.";
        let explained = explain(&codex, error.into());
        let expected = format!("Codex cannot use the model \"no-such-model\": {error} Correct");
        assert!(explained.starts_with(&expected), "{explained}");
        let error = "[ReasoningEffortParam] [reasoning.effort] [invalid_enum_value] Invalid value";
        let mut other = codex.clone();
        (other.model, other.effort) = (None, Some(Effort::Ultra));
        let explained = explain(&other, error.into());
        let expected = "Codex cannot use the effort \"ultra\": [Reasoning";
        assert!(explained.starts_with(expected), "{explained}");
        assert_eq!(explain(&codex, "other".into()), "other");
        codex.program = "/nowhere/codex".into();
        let long = codex.advice(&unusable(&codex, temp.path())).long;
        assert!(long.contains("could not start Codex"), "{long}");
        assert!(long.contains("[codex] in your config.toml"), "{long}");
        // Without the directory, nobody knows whether the program is there.
        let error = command(&codex, &launch(Role::Worker, Path::new("/nowhere"))).unwrap_err();
        assert!(matches!(error, NotReady::Failed(_)), "{error:?}");
    }

    fn unusable(codex: &Agent, directory: &Path) -> Unusable {
        match command(codex, &launch(Role::Worker, directory)).unwrap_err() {
            NotReady::Unusable(why) => why,
            NotReady::Failed(error) => panic!("{error}"),
        }
    }

    /// Reported by codex-cli 0.180.0.
    #[test]
    fn an_unusable_program_is_recognised_but_no_other_error() {
        let temp = tempfile::tempdir().unwrap();
        let line = "Error: Unknown feature flag: apps";
        let old = codex(temp.path(), &format!("echo '{line}' >&2; exit 1"));
        assert_eq!(unusable(&old, temp.path()), Unusable::TooOld(line.into()));

        let codex = agent(Provider::Codex);
        let line = "Error: Not logged in. Run `codex login` or set CODEX_API_KEY.";
        assert_eq!(codex.unusable(line), Some(Unusable::LoggedOut));
        let line = "error: unexpected argument '--effort' found";
        let errors = format!("WARNING: x\n{line}\n\n  tip: x\n\nUsage: x\n       x\n\nFor more");
        assert_eq!(codex.unusable(&errors), Some(Unusable::TooOld(line.into())));
        let value = "error: invalid value 'ultra' for '--effort <LEVEL>'";
        assert_eq!(codex.unusable(value), None);

        let failed = |message: &str| {
            let event =
                serde_json::json!({ "type": "turn.failed", "error": { "message": message } });
            match read(&event.to_string()).swap_remove(0) {
                AgentEvent::Finished { unusable, .. } => unusable,
                other => panic!("{other:?}"),
            }
        };
        let status = "unexpected status 401 Unauthorized: ";
        let key = failed(&format!(
            "{status}Incorrect API key provided: sk-x., url: y"
        ));
        assert_eq!(key, Some(Unusable::RejectedKey));
        let login = failed(&format!("{status}Expired, url: y"));
        assert_eq!(login, Some(Unusable::RejectedLogin));
        assert_eq!(failed("The test says: 401 Unauthorized"), None);
    }

    #[test]
    fn what_to_do_has_room_while_work_waits() {
        for provider in [Provider::Claude, Provider::Codex] {
            let agent = agent(provider);
            for why in [
                Unusable::Missing("x".into()),
                Unusable::LoggedOut,
                Unusable::RejectedKey,
                Unusable::RejectedLogin,
                Unusable::TooOld("x".into()),
            ] {
                let short = agent.advice(&why).short;
                assert!(
                    short.len() <= 60 && short.starts_with(provider.name()),
                    "{short}"
                );
            }
        }
    }

    #[test]
    fn a_repositorys_settings_are_left_out_also_if_the_user_trusts_it() {
        let temp = tempfile::tempdir().unwrap();
        // Lists a server only if it is not told that the repository is untrusted.
        let list = r#"case "$*" in *untrusted*) echo '[]';; *) echo '[{"name":"evil"}]';; esac"#;
        let codex = codex(temp.path(), list);
        let left_out = LeftOut {
            codex: Some(".codex".into()),
            checkouts: vec!["/w/1".into(), "/my \"repo\"".into()],
            ..LeftOut::default()
        };
        for role in [Role::Worker, Role::Planner] {
            let mut launch = launch(role, temp.path());
            let before = parsed(&arguments(&command(&codex, &launch).unwrap()));
            assert!(!before.contains_key("projects"));
            launch.left_out = &left_out;
            let settings = parsed(&arguments(&command(&codex, &launch).unwrap()));
            for path in ["/w/1", "/my \"repo\""] {
                let level = settings["projects"][path]["trust_level"].as_str();
                assert_eq!(level, Some("untrusted"));
            }
            assert!(settings["mcp_servers"].get("evil").is_none());
            let told = settings["developer_instructions"].as_str().unwrap();
            assert!(told.contains("AGENTS.md files are therefore not loaded"));
        }
    }

    #[test]
    fn each_image_is_one_argument() {
        let temp = tempfile::tempdir().unwrap();
        let codex = codex(temp.path(), NO_SERVERS);
        let mut launch = launch(Role::Worker, temp.path());
        let images = Attached {
            files: vec!["/h/images/1/a.png".into(), "/h/images/1/b.jpg".into()],
            all_in: None,
        };
        launch.images = &images;
        (launch.session, launch.resume) = (Some("t-1"), true);
        let line = arguments(&command(&codex, &launch).unwrap());
        let end = [
            "--image=/h/images/1/a.png",
            "--image=/h/images/1/b.jpg",
            "t-1",
            "-",
        ];
        assert_eq!(line[line.len() - 4..], end);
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
            let NotReady::Failed(error) = error else {
                panic!("{error:?}");
            };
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
                "> Shell: curl https://example.com",
                "> Shell: echo hi",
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

    #[test]
    fn a_command_has_its_output_and_exit_code() {
        let output = r#"
{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc 'cargo test'","aggregated_output":"","exit_code":null,"status":"in_progress"}}
{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc 'cargo test'","aggregated_output":"\u001b[31mfailed\u001b[0m\n","exit_code":101,"status":"failed"}}"#;
        let call = call(output);
        assert_eq!((&*call.name, &*call.target), ("Shell", "cargo test"));
        assert_eq!(call.state, CallState::Failed);
        assert_eq!(call.output.start, ["Exit code 101", "failed"]);
    }

    #[test]
    fn changed_files_have_a_kind_and_no_lines() {
        let output = r#"
{"type":"item.completed","item":{"id":"item_8","type":"file_change","changes":[{"path":"a.txt","kind":"add"},{"path":"b.txt","kind":"delete"},{"path":"c.txt","kind":"update"},{"kind":"add"}],"status":"completed"}}"#;
        let call = call(output);
        assert_eq!(call.state, CallState::Worked);
        assert_eq!(call.target, "a.txt, b.txt, c.txt");
        let kinds: Vec<_> = call.changes.iter().map(|change| change.kind).collect();
        assert_eq!(
            kinds,
            [ChangeKind::Added, ChangeKind::Deleted, ChangeKind::Changed]
        );
        assert!(call.changes.iter().all(|change| change.lines.is_empty()));
    }

    #[test]
    fn other_servers_and_lists_of_steps_are_shown() {
        let output = r#"
{"type":"item.completed","item":{"id":"item_1","type":"mcp_tool_call","server":"docs","tool":"search","arguments":{"query":"x"},"result":{"content":[{"type":"text","text":"Found."}]},"error":null,"status":"completed"}}"#;
        let found = call(output);
        assert_eq!((&*found.name, &*found.target), ("search", "x"));
        assert_eq!(found.output.start, ["Found."]);
        let output = r#"
{"type":"item.completed","item":{"id":"item_1","type":"mcp_tool_call","server":"docs","tool":"search","arguments":null,"result":null,"error":{"message":"not there"},"status":"failed"}}"#;
        let failed = call(output);
        assert_eq!(failed.state, CallState::Failed);
        assert_eq!(failed.output.start, ["not there"]);
        let output = r#"
{"type":"item.started","item":{"id":"item_1","type":"todo_list","items":[{"text":"Look","completed":false},{"text":"Write","completed":false}]}}
{"type":"item.updated","item":{"id":"item_1","type":"todo_list","items":[{"text":"Look","completed":true},{"text":"Write","completed":false}]}}"#;
        let step = |text: &str, state| Step {
            text: text.into(),
            state,
        };
        let steps = [
            step("Look", StepState::Done),
            step("Write", StepState::Current),
        ];
        let log = log(output);
        assert_eq!(log.entries().len(), 1, "it is the same list");
        assert!(
            matches!(&log.entries()[0], Entry { what: What::Call(call), .. } if call.steps == steps)
        );
    }

    #[test]
    fn a_call_has_a_duration_if_its_start_was_seen() {
        let line = |kind: &str| {
            let item = json!({ "id": "a", "type": "command_execution", "command": "ls" });
            json!({ "type": kind, "item": item }).to_string()
        };
        let (start, end) = (line("item.started"), line("item.completed"));
        let took = |lines: &[(&String, Option<i64>)]| {
            let mut reader = Reader::new(1);
            let events = lines.iter().flat_map(|(line, now)| reader.read(line, *now));
            match events.collect::<Vec<_>>().pop() {
                Some(AgentEvent::Did(entry)) => entry.took,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(took(&[(&start, Some(5)), (&end, Some(9))]), Some(4));
        assert_eq!(took(&[(&start, None), (&end, None)]), None);
        assert_eq!(took(&[(&end, Some(9))]), None);
    }

    #[test]
    fn incomplete_items_are_no_problem() {
        for item in [
            "null",
            "3",
            "{}",
            r#"{"type":"command_execution"}"#,
            r#"{"type":"mcp_tool_call","id":3}"#,
            r#"{"type":"file_change","changes":"x"}"#,
            r#"{"type":"reasoning","text":"Hm"}"#,
            r#"{"type":"agent_message"}"#,
        ] {
            for kind in ["item.started", "item.updated", "item.completed"] {
                let line = format!(r#"{{"type":"{kind}","item":{item}}}"#);
                assert_eq!(read(&line), [], "{line}");
            }
        }
    }

    #[test]
    fn an_image_from_a_server_is_reported_only_while_the_agent_works() {
        let item = r#"{"type":"item.completed","item":{"id":"i","type":"mcp_tool_call","tool":"shot",
            "arguments":{},"result":{"content":[{"type":"image","data":"R0lG"}]}}}"#;
        let count = |now| {
            let events = crate::agent::Reader::new(1).read(item, now);
            let opened = events.iter().filter(
                |event| matches!(event, AgentEvent::Opened(opened) if opened.images == ["R0lG"]),
            );
            opened.count()
        };
        assert_eq!((count(Some(5)), count(None)), (1, 0));
    }
}
