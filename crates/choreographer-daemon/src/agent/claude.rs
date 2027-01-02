//! Running Claude Code. See `docs/decisions/0001-controlling-claude.md`.

mod results;

pub use results::call;

use super::calls::{Calls, Origin};
use super::{Agent, AgentEvent, Launch, Reached, Role, Unusable, describe};
use crate::tokens::PerModel;
use crate::writing::Step;
use crate::{Result, text};
use choreographer_core::limits::{Limits, Window};
use choreographer_core::usage::Tokens;
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

/// The MCP server name, which is part of the tool names that Claude sees.
const SERVER: &str = "choreographer";

/// The type of events with a part of a message.
pub const PIECE: &str = "stream_event";

/// The limits that count for one model only. Others with an unknown name stop everything.
const MODEL_LIMITS: [&str; 2] = ["seven_day_opus", "seven_day_sonnet"];

/// Makes Claude load `CLAUDE.md` and the rules from the directories of `--add-dir`.
const INSTRUCTIONS_OF_ADDED: &str = "CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD";

pub const LOST_SESSION: &str = "No conversation found";

/// Part of the error if the model does not exist, or not for this user.
const UNKNOWN_MODEL: &str = "issue with the selected model";

/// Says what the user can do about an error. Claude's own advice is for its command line.
pub fn explain(claude: &Agent, error: String) -> String {
    match &claude.model {
        Some(model) if error.contains(UNKNOWN_MODEL) => format!(
            "Claude cannot use the model {model:?}. It may not exist, or you may not have access \
             to it. Correct its name in your config.toml or choreographer.toml, then try again."
        ),
        _ => error,
    }
}

/// The commands to log in, the variable with a key, the command to update, and a version that is
/// known to work.
pub const SOLUTIONS: (&str, &str, &str, &str) =
    ("auth login", "ANTHROPIC_API_KEY", "update", "2.1.358");

/// How a line begins that rejects one of our options, or the value of one. Values of the user are
/// not among them.
const UNKNOWN_OPTIONS: [&str; 3] = [
    "error: unknown option '",
    "error: option '--permission-mode ",
    "error: option '--permission-prompts ",
];

pub fn unusable(line: &str) -> Option<Unusable> {
    let is_unknown = UNKNOWN_OPTIONS.iter().any(|start| line.starts_with(start));
    is_unknown.then(|| Unusable::TooOld(line.trim_end_matches('.').into()))
}

/// Whether the provider did not accept the user, from the `result` event of a failed turn.
fn rejected(event: &Value) -> Option<Unusable> {
    if event["api_error"] == "no_credential" {
        return Some(Unusable::LoggedOut);
    }
    if event["api_error_status"] != 401 || event["api_error_type"] != "authentication_error" {
        return None;
    }
    // Only the text says which one it was.
    let text = event["result"].as_str().unwrap_or_default();
    Some(match text.starts_with("Invalid API key") {
        true => Unusable::RejectedKey,
        false => Unusable::RejectedLogin,
    })
}

pub fn command(claude: &Agent, launch: &Launch<'_>) -> Result<Command> {
    let mcp_config = launch.files.join("mcp.json");
    write_mcp_config(launch, &mcp_config)?;
    let tools = launch.role.tools().iter();
    let mut tools: Vec<_> = tools.map(|tool| format!("mcp__{SERVER}__{tool}")).collect();
    // `--add-dir` would also let a worker write there. The second slash means an absolute path.
    let images = launch.images.files.iter();
    tools.extend(match &launch.images.all_in {
        Some(directory) => vec![format!("Read(/{}/**)", directory.display())],
        None => images
            .map(|image| format!("Read(/{})", image.display()))
            .collect(),
    });
    let mut command = Command::new(&claude.program);
    command
        .args(["-p", "--verbose", "--output-format", "stream-json"])
        .args(["--permission-mode", "auto", "--permission-prompts", "none"])
        .args(["--append-system-prompt", &launch.instructions()])
        .args(["--strict-mcp-config", "--mcp-config"])
        .arg(mcp_config)
        .arg("--allowedTools")
        .arg(tools.join(","));
    let left_out = launch.left_out;
    if left_out.project.is_some() || left_out.local.is_some() {
        let own = [("project", &left_out.project), ("local", &left_out.local)];
        let kept = own.iter().filter(|(_, reason)| reason.is_none());
        let sources: Vec<_> = ["user"]
            .into_iter()
            .chain(kept.map(|(name, _)| *name))
            .collect();
        command.args(["--setting-sources", &sources.join(",")]);
    }
    if left_out.project.is_some() {
        // Without this source, Claude would also not load `CLAUDE.md` and the rules. The agent
        // works in this directory anyway, so it may not do more.
        command.arg("--add-dir").arg(launch.directory);
        command.env(INSTRUCTIONS_OF_ADDED, "1");
    }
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
    if launch.role.converses() {
        // The user reads its messages while it writes them.
        command.arg("--include-partial-messages");
    }
    if let Some(model) = &claude.model {
        command.args(["--model", model]);
    }
    if let Some(effort) = claude.effort {
        command.args(["--effort", effort.as_str()]);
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
pub fn events(event: &Value, calls: &mut Calls) -> Vec<AgentEvent> {
    let origin = Origin {
        parent: event["parent_tool_use_id"].as_str(),
        at: event["timestamp"].as_str().and_then(milliseconds),
    };
    let message = &event["message"];
    let blocks = message["content"].as_array().into_iter().flatten();
    match event["type"].as_str() {
        Some("assistant") => {
            // A subagent can use another model than the agent that started it.
            let model = model_event(&message["model"]).filter(|_| origin.parent.is_none());
            let blocks = blocks.filter_map(|one| block(one, origin, calls));
            let size = context_size(&message["usage"]).filter(|_| origin.parent.is_none());
            let size = size.map(AgentEvent::ContextSize);
            let tokens = step_tokens(message);
            let step = step_id(message).filter(|_| origin.parent.is_none());
            let known = model.into_iter().chain(size).chain(step).chain(tokens);
            known.chain(blocks).collect()
        }
        // The results of tools. What else is in it was not written by the user.
        Some("user") => {
            let results = blocks.filter(|block| block["type"] == "tool_result");
            let mut events = Vec::new();
            for block in results {
                let id = block["tool_use_id"].as_str().unwrap_or_default();
                let extra = &event["tool_use_result"];
                let mut goes_on = extra["backgroundTaskId"].is_string();
                let mut path = None;
                let ended = calls.end(id, origin.at, |call, input| {
                    path = input["file_path"].as_str().map(str::to_owned);
                    goes_on |= input["run_in_background"] == true;
                    results::finish(call, input, block, extra);
                });
                let Some(AgentEvent::Did(entry)) = ended else {
                    continue;
                };
                let id = entry.id;
                events.extend(calls.opened(id, path, &block["content"]));
                events.push(AgentEvent::Did(entry));
                events.extend(goes_on.then_some(AgentEvent::Background(id)));
            }
            events
        }
        // Comes first in every turn, before the model answers.
        Some("system") if event["subtype"] == "init" => {
            let started = [AgentEvent::Started].into_iter();
            started.chain(model_event(&event["model"])).collect()
        }
        Some(PIECE) if origin.parent.is_none() => step(&event["event"])
            .map(AgentEvent::Writes)
            .into_iter()
            .collect(),
        Some("result") => {
            let tokens = session_tokens(&event["modelUsage"]);
            tokens.into_iter().chain([finished(event)]).collect()
        }
        Some("rate_limit_event") => {
            let info = &event["rate_limit_info"];
            limits(info).into_iter().chain(reached(info)).collect()
        }
        _ => Vec::new(),
    }
}

/// Reads an event of the API. Thoughts and the input of tools come in pieces, too, but only text is
/// of interest.
fn step(event: &Value) -> Option<Step> {
    match event["type"].as_str()? {
        // An answer begins again if the connection was lost.
        "message_start" | "content_block_start" => Some(Step::New),
        "content_block_delta" if event["delta"]["type"] == "text_delta" => {
            Some(Step::Piece(event["delta"]["text"].as_str()?.to_owned()))
        }
        // After an interruption, Claude Code reports the text so far like a whole message. Only
        // this says that it is not.
        "message_delta" if event["delta"].get("stop_reason") == Some(&Value::Null) => {
            Some(Step::Cut)
        }
        _ => None,
    }
}

fn milliseconds(time: &str) -> Option<i64> {
    let time: jiff::Timestamp = time.parse().ok()?;
    Some(time.as_millisecond())
}

/// The name of a model. Messages that Claude Code wrote itself have a placeholder instead, such as
/// `<synthetic>`.
fn model(name: &str) -> Option<&str> {
    let name = name.trim();
    // `[1m]` at the end chooses the size of the context, and is not part of the name.
    let name = match name.split_once('[') {
        Some((name, option)) if option.ends_with(']') => name,
        _ => name,
    };
    let is_model = !name.is_empty() && !name.starts_with('<');
    is_model.then_some(name)
}

fn model_event(name: &Value) -> Option<AgentEvent> {
    Some(AgentEvent::Model(model(name.as_str()?)?.to_owned()))
}

/// A message that a model wrote, and not Claude Code itself.
fn step_id(message: &Value) -> Option<AgentEvent> {
    model(message["model"].as_str()?)?;
    Some(AgentEvent::Step(message["id"].as_str()?.to_owned()))
}

/// The tokens of one step. The output is not final, and usually too low.
fn step_tokens(message: &Value) -> Option<AgentEvent> {
    let usage = &message["usage"];
    let count = |name: &str| usage[name].as_u64().unwrap_or(0);
    let tokens = Tokens {
        input: count("input_tokens"),
        cache_write: count("cache_creation_input_tokens"),
        cache_read: count("cache_read_input_tokens"),
        output: count("output_tokens"),
    };
    // Without an ID, a repeated step would count twice.
    let (id, model) = (message["id"].as_str()?, model(message["model"].as_str()?)?);
    (!tokens.is_empty()).then(|| AgentEvent::StepTokens {
        message: id.to_owned(),
        model: model.to_owned(),
        tokens,
    })
}

/// The sums of the session so far, with all subagents.
fn session_tokens(models: &Value) -> Option<AgentEvent> {
    let mut all = PerModel::default();
    for (name, usage) in models.as_object()? {
        let count = |name: &str| usage[name].as_u64().unwrap_or(0);
        let tokens = Tokens {
            input: count("inputTokens"),
            cache_write: count("cacheCreationInputTokens"),
            cache_read: count("cacheReadInputTokens"),
            output: count("outputTokens"),
        };
        all.add(model(name).unwrap_or(name), tokens);
    }
    (!all.is_empty()).then_some(AgentEvent::SessionTokens(all))
}

/// The size of the context in one step. The `result` at the end has sums over all steps instead.
pub fn context_size(usage: &Value) -> Option<u64> {
    let parts = [
        "input_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ];
    let size = parts.iter().filter_map(|part| usage[part].as_u64()).sum();
    // Messages that Claude Code wrote itself have zeros.
    (size > 0).then_some(size)
}

fn block(block: &Value, origin: Origin<'_>, calls: &mut Calls) -> Option<AgentEvent> {
    match block["type"].as_str()? {
        "text" => calls.message(origin, block["text"].as_str()?),
        "tool_use" => {
            let (name, input) = (block["name"].as_str()?, &block["input"]);
            let call = call(name, input);
            // Without an ID, its result cannot be found.
            let id = block["id"].as_str().unwrap_or_default();
            Some(calls.begin(id, origin, call, input.clone()))
        }
        _ => None,
    }
}

/// How much of the subscription is used. Anything can be missing, and there can be windows that we
/// do not know, which are kept under their names.
fn limits(info: &Value) -> Option<AgentEvent> {
    let windows = info["unifiedWindows"].as_object();
    let windows = windows.into_iter().flatten();
    let mut limits: Limits = Limits(windows.map(|(n, w)| (n.clone(), window(w))).collect());
    // The event is about this window, which is not always among the others.
    let name = info["rateLimitType"].as_str().unwrap_or("other");
    let named = window(info);
    let known = limits.0.entry(name.to_owned()).or_default();
    known.used_percent = known.used_percent.or(named.used_percent);
    known.resets_at = known.resets_at.or(named.resets_at);
    known.status = known.status.take().or(named.status);
    limits.0.retain(|_, window| *window != Window::default());
    (!limits.0.is_empty()).then_some(AgentEvent::Limits(limits))
}

/// Whether nothing more can be used. The windows that the event also names do not matter: it is
/// about the one that decides.
fn reached(info: &Value) -> Option<AgentEvent> {
    if info["status"] != "rejected" || info["isUsingOverage"] == true {
        return None;
    }
    let name = info["rateLimitType"].as_str();
    Some(AgentEvent::LimitReached(Reached {
        resets_at: info["resetsAt"].as_i64(),
        is_for_model: name.is_some_and(|name| MODEL_LIMITS.contains(&name)),
    }))
}

fn window(window: &Value) -> Window {
    let used = window["utilization"].as_f64();
    Window {
        used_percent: used.map(|used| (used * 100.0).round().clamp(0.0, 100.0) as u8),
        resets_at: window["resetsAt"].as_i64(),
        status: window["status"].as_str().map(str::to_owned),
        reported_at: 0,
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
    let error = error.map(|error: String| text::target(&error));
    let denials = event["permission_denials"].as_array();
    // Without a type, there is at least the status of the answer.
    let is_refused = match event["api_error_type"].as_str() {
        Some(kind) => kind == "rate_limit_error",
        None => event["api_error_status"] == 429,
    };
    AgentEvent::Finished {
        is_refused: failed && is_refused,
        unusable: rejected(event).filter(|_| failed),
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
    use super::super::LeftOut;
    use super::super::tests::{agent, arguments, launch, log, read, shown};
    use super::*;
    use crate::config::{GlobalConfig, Provider, Roles};
    use crate::images::Attached;

    #[test]
    fn each_role_gets_its_tools_and_the_token_stays_in_a_private_file() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        for role in [
            Role::Worker,
            Role::Planner,
            Role::Idea,
            Role::Architect,
            Role::Reviewer,
            Role::Comparer,
        ] {
            let mut launch = launch(role, temp.path());
            launch.session = Some("s-1");
            let line = arguments(&command(&agent(Provider::Claude), &launch).unwrap());
            let after = |name| line.iter().skip_while(|a| *a != name).nth(1).cloned();
            assert_eq!(after("--session-id").as_deref(), Some("s-1"));
            assert_eq!(after("--resume"), None);
            assert_eq!(after("--tools").is_some(), role != Role::Worker);
            let has_pieces = line.iter().any(|a| a == "--include-partial-messages");
            assert_eq!(has_pieces, matches!(role, Role::Planner | Role::Idea));
            let tools = after("--allowedTools").unwrap();
            assert_eq!(tools.split(',').count(), role.tools().len());
            let reports = tools.contains("mcp__choreographer__report_progress");
            assert_eq!(reports, role == Role::Worker);
            assert!(!line.join(" ").contains("secret-token"));

            let file = temp.path().join("mcp.json");
            let mode = file.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let config = std::fs::read_to_string(file).unwrap();
            assert!(config.contains("secret-token") && config.contains(role.as_str()));
        }
    }

    #[test]
    fn each_role_gets_its_model_and_effort() {
        const ROLES: [Role; 4] = [Role::Planner, Role::Worker, Role::Reviewer, Role::Comparer];
        let temp = tempfile::tempdir().unwrap();
        let own = "claude.model = 'opus'
            [roles]
            planner = { effort = 'max' }
            worker = { model = 'sonnet', effort = 'high' }
            reviewer = { provider = 'claude', model = 'haiku' }";
        for (settings, expected) in [
            ("", [""; 4]),
            ("claude.model = 'opus'", ["--model opus"; 4]),
            ("roles.worker.effort = 'low'", ["", "--effort low", "", ""]),
            (
                own,
                [
                    "--model opus --effort max",
                    "--model sonnet --effort high",
                    "--model haiku",
                    "--model haiku",
                ],
            ),
        ] {
            let config: GlobalConfig = toml::from_str(settings).unwrap();
            let found = ROLES.map(|role| {
                let claude = config.agent(&Roles::default(), role, None);
                let line = arguments(&command(&claude, &launch(role, temp.path())).unwrap());
                let start = line.iter().position(|a| a == "--model" || a == "--effort");
                line[start.unwrap_or(line.len())..].join(" ")
            });
            assert_eq!(found, expected, "{settings}");
        }
    }

    #[test]
    fn a_model_that_does_not_exist_is_explained() {
        let mut claude = agent(Provider::Claude);
        claude.model = Some("opsu".into());
        let error = "There's an issue with the selected model (opsu). It may not exist or you \
                     may not have access to it. Run --model to pick a different model.";
        let explained = explain(&claude, error.into());
        assert!(
            explained.contains("cannot use the model \"opsu\""),
            "{explained}"
        );
        assert_eq!(explain(&claude, "other".into()), "other");
    }

    /// Reported by Claude Code 2.1.358.
    #[test]
    fn an_unusable_program_is_recognised_but_no_other_error() {
        let unusable = |result: Value| {
            let mut event = json!({ "type": "result", "subtype": "success", "is_error": true });
            let fields = result.as_object().unwrap().clone();
            event.as_object_mut().unwrap().extend(fields);
            match read(&event.to_string()).swap_remove(0) {
                AgentEvent::Finished { unusable, .. } => unusable,
                other => panic!("{other:?}"),
            }
        };
        let rejected = |result: &str| {
            unusable(json!({
                "api_error_status": 401, "api_error_type": "authentication_error",
                "result": result,
            }))
        };
        let text = "Not logged in · Please run /login";
        let logged_out = json!({ "api_error": "no_credential", "result": text });
        assert_eq!(unusable(logged_out), Some(Unusable::LoggedOut));
        let key = rejected("Invalid API key · Fix external API key");
        assert_eq!(key, Some(Unusable::RejectedKey));
        let login = "Failed to authenticate. API Error: 401 OAuth access token is invalid.";
        assert_eq!(rejected(login), Some(Unusable::RejectedLogin));
        // The same words from the agent.
        assert_eq!(unusable(json!({ "result": text })), None);
        assert_eq!(unusable(json!({ "is_error": false, "result": text })), None);

        let claude = agent(Provider::Claude);
        let line = "error: unknown option '--permission-prompts'";
        let too_old = claude.unusable(&format!("Warning: x\n{line}\n")).unwrap();
        assert_eq!(too_old, Unusable::TooOld(line.into()));
        let long = claude.advice(&too_old).long;
        assert!(
            long.contains(line) && long.contains("`claude update`"),
            "{long}"
        );
        let value = "error: option '--permission-mode <mode>' argument 'auto' is invalid.";
        assert!(claude.unusable(value).is_some());
        for other in [
            "error: option '--max-budget-usd <n>' argument '-1' is invalid.",
            "Not logged in",
        ] {
            assert_eq!(claude.unusable(other), None);
        }
    }

    #[test]
    fn a_repositorys_settings_are_left_out_but_not_its_instructions() {
        let temp = tempfile::tempdir().unwrap();
        let reason = || Some(".claude/x".to_owned());
        for (project, local, sources) in [
            (None, None, None),
            (reason(), None, Some("user,local")),
            (None, reason(), Some("user,project")),
            (reason(), reason(), Some("user")),
        ] {
            let is_left_out = project.is_some();
            let left_out = LeftOut {
                project,
                local,
                ..LeftOut::default()
            };
            let mut launch = launch(Role::Reviewer, temp.path());
            launch.left_out = &left_out;
            let command = agent(Provider::Claude).command(&launch).unwrap();
            let line = arguments(&command);
            let after = |name| line.iter().skip_while(|a| *a != name).nth(1);
            assert_eq!(after("--setting-sources").map(String::as_str), sources);
            let added = after("--add-dir").map(Path::new);
            assert_eq!(added, is_left_out.then_some(temp.path()));
            let mut env = command.get_envs();
            assert_eq!(
                env.any(|(name, value)| name == INSTRUCTIONS_OF_ADDED && value.is_some()),
                is_left_out
            );
            let told = after("--append-system-prompt").unwrap();
            assert_eq!(told.contains("AGENTS.md of the repository"), is_left_out);
        }
    }

    #[test]
    fn a_session_is_continued() {
        let temp = tempfile::tempdir().unwrap();
        let mut launch = launch(Role::Worker, temp.path());
        (launch.session, launch.resume) = (Some("s-1"), true);
        let line = arguments(&command(&agent(Provider::Claude), &launch).unwrap()).join(" ");
        assert!(line.contains("--resume s-1") && !line.contains("--session-id"));
    }

    #[test]
    fn a_worker_can_open_only_its_images_and_the_planner_those_of_the_project() {
        let temp = tempfile::tempdir().unwrap();
        let mut images = Attached {
            files: vec!["/h/images/1/a.png".into(), "/h/images/1/b.jpg".into()],
            all_in: None,
        };
        let tools = |role, images: &Attached| {
            let mut launch = launch(role, temp.path());
            launch.images = images;
            let line = arguments(&command(&agent(Provider::Claude), &launch).unwrap());
            line.into_iter()
                .skip_while(|a| a != "--allowedTools")
                .nth(1)
        };
        for role in [Role::Worker, Role::Reviewer] {
            let tools = tools(role, &images).unwrap();
            let rules = ",Read(//h/images/1/a.png),Read(//h/images/1/b.jpg)";
            assert!(tools.ends_with(rules), "{tools}");
        }
        images.all_in = Some("/h/images/1".into());
        let tools = tools(Role::Planner, &images).unwrap();
        assert!(tools.ends_with(",Read(//h/images/1/**)"), "{tools}");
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

    /// The name, used part, reset and status of a window.
    type Reported = (String, Option<u8>, Option<i64>, Option<String>);

    /// The windows of an event.
    fn windows(info: &str) -> Vec<Reported> {
        let line = format!(r#"{{"type":"rate_limit_event","rate_limit_info":{info}}}"#);
        assert_eq!(shown(&line), Vec::<String>::new(), "it is no activity");
        let events = read(&line).into_iter();
        let limits = events.flat_map(|event| match event {
            AgentEvent::Limits(limits) => limits.0,
            AgentEvent::LimitReached(_) => Default::default(),
            other => panic!("{other:?}"),
        });
        limits
            .map(|(name, w)| (name, w.used_percent, w.resets_at, w.status))
            .collect()
    }

    #[test]
    fn reads_limits() {
        let info = r#"{"status":"allowed","resetsAt":1798492800,"rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.39,"resetsAt":1798492800,"status":"allowed"},"seven_day":{"utilization":0.37,"resetsAt":1798495200,"status":"allowed_warning"}}}"#;
        let status = |status: &str| Some(status.to_owned());
        assert_eq!(
            windows(info),
            [
                (
                    "five_hour".into(),
                    Some(39),
                    Some(1_798_492_800),
                    status("allowed")
                ),
                (
                    "seven_day".into(),
                    Some(37),
                    Some(1_798_495_200),
                    status("allowed_warning")
                ),
            ]
        );
    }

    #[test]
    fn incomplete_or_unknown_limits_are_no_problem() {
        for nothing in [
            "null",
            "{}",
            "3",
            r#"{"unifiedWindows":[1]}"#,
            r#"{"unifiedWindows":{"five_hour":{}}}"#,
            r#"{"unifiedWindows":{"five_hour":null},"resetsAt":"soon"}"#,
        ] {
            assert_eq!(windows(nothing), [], "{nothing}");
        }
        let line = r#"{"type":"rate_limit_event"}"#;
        assert_eq!(read(line), []);

        let old = r#"{"status":"rejected","resetsAt":5,"rateLimitType":"five_hour"}"#;
        let status = Some("rejected".to_owned());
        assert_eq!(windows(old), [("five_hour".into(), None, Some(5), status)]);
        let new = r#"{"unifiedWindows":{"monthly":{"utilization":1.7},"seven_day":{"utilization":"x","resetsAt":9}}}"#;
        assert_eq!(
            windows(new),
            [
                ("monthly".into(), Some(100), None, None),
                ("seven_day".into(), None, Some(9), None)
            ]
        );
    }

    #[test]
    fn reads_results_with_denials_and_errors() {
        let line = r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.5,"permission_denials":[{"tool_name":"Bash","tool_input":{"command":"git push"}}]}"#;
        let denied = vec!["Bash: git push".to_owned()];
        let (error, cost_usd) = (None, Some(0.5));
        let finished = AgentEvent::Finished {
            error,
            is_refused: false,
            unusable: None,
            cost_usd,
            denied,
        };
        assert_eq!(read(line)[0], finished);
        assert_eq!(shown(line), ["Turn ended. Not allowed: Bash: git push"]);

        let line = r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true}"#;
        assert_eq!(shown(line), ["Turn failed: error_max_budget_usd"]);
    }

    #[test]
    fn only_a_limit_that_stops_the_agent_is_reached() {
        let reached = |info: Value| {
            let line = json!({ "type": "rate_limit_event", "rate_limit_info": info });
            read(&line.to_string())
                .into_iter()
                .find_map(|event| match event {
                    AgentEvent::LimitReached(reached) => Some(reached),
                    _ => None,
                })
        };
        let mut info = json!({
            "status": "rejected", "resetsAt": 1_798_694_400, "rateLimitType": "five_hour",
            "overageStatus": "rejected", "isUsingOverage": false,
        });
        let limit = |resets_at, is_for_model| Reached {
            resets_at,
            is_for_model,
        };
        let reset = Some(1_798_694_400);
        assert_eq!(reached(info.clone()), Some(limit(reset, false)));
        info["rateLimitType"] = json!("seven_day_opus");
        assert_eq!(reached(info.clone()), Some(limit(reset, true)));
        info["isUsingOverage"] = json!(true);
        assert_eq!(reached(info), None);
        assert_eq!(reached(json!({ "status": "allowed_warning" })), None);
        let unknown = reached(json!({ "status": "rejected" }));
        assert_eq!(unknown, Some(limit(None, false)));

        let is_refused = |kind: &str| {
            let line = json!({ "type": "result", "is_error": true, "api_error_type": kind });
            let events = read(&line.to_string());
            matches!(
                events[0],
                AgentEvent::Finished {
                    is_refused: true,
                    ..
                }
            )
        };
        assert!(is_refused("rate_limit_error"));
        assert!(!is_refused("overloaded_error"));
    }

    #[test]
    fn reads_the_model_from_the_start_and_from_messages() {
        let model = |name: &str| AgentEvent::Model(name.into());
        let output = r#"
{"type":"system","subtype":"init","model":"claude-opus-5-6[1m]"}
{"type":"assistant","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"Hi."}]},"parent_tool_use_id":null}
{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[]},"parent_tool_use_id":"toolu_1"}
{"type":"assistant","message":{"model":"claude-sonnet-5-6","content":[]}}"#;
        let mut events = read(output);
        assert!(matches!(events.remove(3), AgentEvent::Did(_)));
        assert_eq!(
            events,
            [
                AgentEvent::Started,
                model("claude-opus-5-6"),
                model("claude-opus-5-6"),
                model("claude-sonnet-5-6"),
            ]
        );
        assert_eq!(shown(output), ["Hi."]);
    }

    #[test]
    fn the_size_of_the_context_is_that_of_the_last_own_step() {
        let output = r#"
{"type":"assistant","message":{"content":[],"usage":{"input_tokens":5,"cache_read_input_tokens":100,"cache_creation_input_tokens":20,"output_tokens":7}},"parent_tool_use_id":null}
{"type":"assistant","message":{"content":[],"usage":{"input_tokens":3,"cache_read_input_tokens":125}}}
{"type":"assistant","message":{"content":[],"usage":{"input_tokens":9000}},"parent_tool_use_id":"toolu_1"}
{"type":"assistant","message":{"model":"<synthetic>","content":[],"usage":{"input_tokens":0,"cache_read_input_tokens":0}}}
{"type":"result","subtype":"success","is_error":false,"usage":{"input_tokens":8,"cache_read_input_tokens":225}}"#;
        let mut events = read(output);
        events.retain(|event| matches!(event, AgentEvent::ContextSize(_)));
        let expected = [125, 128].map(AgentEvent::ContextSize);
        assert_eq!(events, expected);
    }

    #[test]
    fn a_placeholder_is_no_model() {
        for name in ["\"<synthetic>\"", "\"\"", "\" \"", "null", "3"] {
            let start = format!(r#"{{"type":"system","subtype":"init","model":{name}}}"#);
            assert_eq!(read(&start), [AgentEvent::Started], "{name}");
            let message =
                format!(r#"{{"type":"assistant","message":{{"model":{name},"content":[]}}}}"#);
            assert_eq!(read(&message), [], "{name}");
        }
    }

    // Shortened from the output of Claude Code 2.1.358, which got a SIGINT.
    #[test]
    fn reads_the_pieces_of_an_interrupted_message() {
        let output = r#"
{"type":"stream_event","event":{"type":"message_start","message":{"content":[]}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Secret"}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"every evening at d"}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{}"}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"A subagent"}},"parent_tool_use_id":"toolu_1"}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"\ud83d"}},"parent_tool_use_id":null}
{"type":"assistant","message":{"content":[{"type":"text","text":"every evening at d"}]},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_stop","index":1},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":null}},"parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"end_turn"}},"parent_tool_use_id":null}"#;
        let events = read(output);
        let steps = events.iter().filter_map(|event| match event {
            AgentEvent::Writes(step) => Some(step.clone()),
            _ => None,
        });
        let piece = Step::Piece("every evening at d".into());
        let expected = [Step::New, Step::New, Step::New, piece, Step::Cut];
        assert_eq!(steps.collect::<Vec<_>>(), expected);
        // Without the pieces, which are not kept, the entries are the same.
        let kept = output.lines().filter(|line| !super::super::is_piece(line));
        let kept: Vec<_> = kept.collect();
        assert_eq!(kept.len(), 2, "an empty line and the whole message");
        assert_eq!(log(&kept.join("\n")), log(output));
    }

    // Shortened from the output of a session whose last process left a command running.
    #[test]
    fn a_resumed_session_can_begin_with_an_empty_turn() {
        let output = r#"
{"type":"system","subtype":"task_notification","status":"stopped","reason":"unfinished_at_resume"}
{"type":"system","subtype":"init"}
{"type":"result","subtype":"success","is_error":false,"num_turns":0,"result":"","origin":{"kind":"task-notification"},"result_index":0,"total_cost_usd":0.5}
{"type":"system","subtype":"init"}
{"type":"assistant","message":{"content":[{"type":"text","text":"Working."}]}}"#;
        let events = read(output);
        let finished = AgentEvent::Finished {
            error: None,
            is_refused: false,
            unusable: None,
            cost_usd: Some(0.5),
            denied: Vec::new(),
        };
        assert_eq!(events[..2], [AgentEvent::Started, finished]);
        assert_eq!(events[3], AgentEvent::Started);
        assert_eq!(log(output).entries().len(), 2);
        assert_eq!(shown(output), ["Turn ended", "Working."]);
    }
}
