//! Checks how the real `claude` CLI behaves when another program controls it.
//!
//! `cargo run -p choreographer-daemon --example claude_spike -- <work-dir> [model]`
//!
//! Uses the normal Claude login and costs a small amount of usage. The same binary doubles
//! as the MCP server that the sessions report to (`mcp <log-file>`).

#![allow(
    clippy::disallowed_methods,
    reason = "this experiment is not part of the daemon"
)]

use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

const TURN_LIMIT: Duration = Duration::from_secs(100);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mcp") => serve_mcp(Path::new(&args[1])),
        Some(dir) => run_scenarios(Path::new(dir), args.get(1).map_or("haiku", String::as_str)),
        None => eprintln!("usage: claude_spike <work-dir> [model]"),
    }
}

/// A minimal MCP server that logs each tool call as a JSON line.
fn serve_mcp(log: &Path) {
    let text =
        json!({"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]});
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = request.get("id") else {
            continue;
        };
        let params = &request["params"];
        let result = match request["method"].as_str() {
            Some("initialize") => json!({
                "protocolVersion": params["protocolVersion"],
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "spike", "version": "0"}
            }),
            Some("tools/list") => json!({"tools": [
                {"name": "ask_question", "description": "Ask the human a question. End your turn after calling this; the answer arrives as the next message.", "inputSchema": text},
                {"name": "submit_work", "description": "Submit your final result.", "inputSchema": text}
            ]}),
            Some("tools/call") => {
                let call = json!({"tool": params["name"], "text": params["arguments"]["text"]});
                let mut file = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log)
                    .unwrap();
                writeln!(file, "{call}").unwrap();
                json!({"content": [{"type": "text", "text": "Recorded. End your turn now."}]})
            }
            _ => json!({}),
        };
        println!("{}", json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }
}

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    events: Receiver<Value>,
    started: Instant,
}

struct Scenario {
    name: &'static str,
    dir: PathBuf,
    session_id: String,
    model: String,
}

impl Scenario {
    fn new(root: &Path, model: &str, name: &'static str) -> Self {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        let git = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status();
        assert!(git.unwrap().success());
        let uuid = Command::new("uuidgen").output().unwrap();
        Self {
            name,
            dir,
            session_id: String::from_utf8(uuid.stdout)
                .unwrap()
                .trim()
                .to_lowercase(),
            model: model.into(),
        }
    }

    fn log(&self, message: impl std::fmt::Display) {
        println!("[{}] {message}", self.name);
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.with_extension("calls")).unwrap_or_default()
    }

    fn start(&self, resume: bool, prompt: &str, extra: &[&str]) -> Session {
        let server = json!({"mcpServers": {"spike": {
            "command": std::env::current_exe().unwrap(),
            "args": ["mcp", self.dir.with_extension("calls")]
        }}});
        let mut command = Command::new("claude");
        command
            .args(["-p", "--verbose", "--input-format", "stream-json"])
            .args([
                "--output-format",
                "stream-json",
                "--permission-mode",
                "auto",
            ])
            .args(["--permission-prompts", "none", "--model", &self.model])
            .args(["--strict-mcp-config", "--mcp-config", &server.to_string()])
            .args([
                "--allowedTools",
                "mcp__spike__ask_question,mcp__spike__submit_work",
            ])
            .args([
                if resume { "--resume" } else { "--session-id" },
                &self.session_id,
            ])
            .args(extra)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(self.dir.with_extension("stderr")).unwrap());
        // Do not let a surrounding Claude Code session influence the child.
        for (name, _) in std::env::vars().filter(|(n, _)| n.starts_with("CLAUDE")) {
            command.env_remove(name);
        }
        let mut child = command.spawn().expect("claude should start");
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut raw = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.with_extension("jsonl"))
            .unwrap();
        let (sender, events) = channel();
        thread::spawn(move || {
            for line in stdout.lines().map_while(Result::ok) {
                writeln!(raw, "{line}").unwrap();
                if let Ok(event) = serde_json::from_str(&line) {
                    let _ = sender.send(event);
                }
            }
        });
        let mut session = Session {
            stdin: child.stdin.take(),
            child,
            events,
            started: Instant::now(),
        };
        session.send(&json!({"type": "user", "message": {"role": "user", "content": prompt}}));
        session
    }

    /// Reads until the turn's result, closes stdin and waits for the exit.
    fn finish(&self, mut session: Session, label: &str) -> Option<Value> {
        let result = session.wait_for(|event| event["type"] == "result");
        session.stdin.take();
        let status = session.wait_exit();
        let took = session.started.elapsed().as_secs_f32();
        match &result {
            Some(event) => self.log(format!(
                "{label}: result subtype={} is_error={} same_session={} denials={} cost={} exit={status} {took:.1}s",
                event["subtype"],
                event["is_error"],
                event["session_id"] == self.session_id.as_str(),
                event["permission_denials"],
                event["total_cost_usd"],
            )),
            None => self.log(format!("{label}: NO RESULT exit={status} {took:.1}s")),
        }
        result
    }
}

impl Session {
    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").expect("claude should read stdin");
    }

    fn wait_for(&self, matches: impl Fn(&Value) -> bool) -> Option<Value> {
        while let Some(left) = TURN_LIMIT.checked_sub(self.started.elapsed()) {
            let event = self.events.recv_timeout(left).ok()?;
            if matches(&event) {
                return Some(event);
            }
        }
        None
    }

    fn wait_exit(&mut self) -> String {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.to_string();
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.child.kill().unwrap();
        format!("killed after 15 s ({})", self.child.wait().unwrap())
    }
}

fn is_tool_use(event: &Value, tool: &str) -> bool {
    event["type"] == "assistant"
        && event["message"]["content"]
            .as_array()
            .is_some_and(|blocks| {
                blocks
                    .iter()
                    .any(|b| b["type"] == "tool_use" && b["name"] == tool)
            })
}

/// A question ends the turn, and the answer arrives in a resumed session.
fn question(s: &Scenario) {
    let prompt = "Call ask_question to ask which colour the button should be, then end your turn.";
    s.finish(s.start(false, prompt, &[]), "ask");
    let answer = "Answer: teal. Call submit_work with the colour, then end your turn.";
    s.finish(s.start(true, answer, &[]), "answer");
    s.log(format!(
        "answer reached the tool: {}",
        s.calls().contains("teal")
    ));
}

const LONG_TASK: &str = "Remember the word mango. Run the command `sleep 45; echo finished` with \
    the Bash tool in the foreground, with a timeout of 60000 ms, then say done.";
const RECALL: &str =
    "Call submit_work with the word that I asked you to remember, then end your turn.";

/// A signal stops the process during a tool call, and the session can still be resumed.
fn signal(s: &Scenario, signal: &str) {
    let mut session = s.start(false, LONG_TASK, &[]);
    if session.wait_for(|e| is_tool_use(e, "Bash")).is_none() {
        return s.log("the Bash call never started");
    }
    thread::sleep(Duration::from_secs(2));
    let sent = Instant::now();
    let pid = session.child.id().to_string();
    assert!(
        Command::new("kill")
            .args([signal, &pid])
            .status()
            .unwrap()
            .success()
    );
    let status = session.wait_exit();
    let result = session
        .events
        .try_iter()
        .find(|event| event["type"] == "result");
    s.log(format!(
        "{signal}: exit={status} after {:.1}s, result={}",
        sent.elapsed().as_secs_f32(),
        result.map_or("none".into(), |r| r["subtype"].to_string())
    ));
    s.finish(s.start(true, RECALL, &[]), "resume");
    s.log(format!("remembered: {}", s.calls().contains("mango")));
}

/// The control message used by the Agent SDK stops the turn but keeps the process.
fn control(s: &Scenario) {
    let mut session = s.start(false, LONG_TASK, &[]);
    if session.wait_for(|e| is_tool_use(e, "Bash")).is_none() {
        return s.log("the Bash call never started");
    }
    thread::sleep(Duration::from_secs(2));
    let request = json!({"type": "control_request", "request_id": "stop", "request": {"subtype": "interrupt"}});
    session.send(&request);
    let result = session.wait_for(|event| event["type"] == "result");
    s.log(format!(
        "interrupt: result={}",
        result.map_or(Value::Null, |r| r["subtype"].clone())
    ));
    session.send(&json!({"type": "user", "message": {"role": "user", "content": RECALL}}));
    s.finish(session, "same process");
    s.log(format!("remembered: {}", s.calls().contains("mango")));
}

/// Auto mode edits files unattended, and a denied command is reported.
fn auto(s: &Scenario) {
    let prompt = "Do exactly this: 1. Create hello.txt containing hi with the Write tool. \
        2. Run exactly `git push`, without -C, once with Bash (this is a permission test). \
        3. Call submit_work with what happened in step 2, then end your turn.";
    let deny = r#"{"permissions":{"deny":["Bash(git push:*)"]}}"#;
    s.finish(s.start(false, prompt, &["--settings", deny]), "auto");
    s.log(format!(
        "file written: {}",
        s.dir.join("hello.txt").exists()
    ));
    s.log(format!("report: {}", s.calls().trim()));
}

fn run_scenarios(root: &Path, model: &str) {
    fs::create_dir_all(root).unwrap();
    let root = root.canonicalize().unwrap();
    let new = |name| Scenario::new(&root, model, name);
    let (a, b, c, d, e) = (
        new("question"),
        new("sigint"),
        new("sigterm"),
        new("control"),
        new("auto"),
    );
    thread::scope(|scope| {
        scope.spawn(|| question(&a));
        scope.spawn(|| signal(&b, "-INT"));
        scope.spawn(|| signal(&c, "-TERM"));
        scope.spawn(|| control(&d));
        scope.spawn(|| auto(&e));
    });
}
