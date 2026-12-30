//! What fills the context of an agent: its size is measured, and the sizes of the parts are
//! estimated from the saved output.
//!
//! The unit is the session. A later run of it has everything from the earlier ones in its context,
//! but its output does not repeat that.

use crate::agent::{claude, codex};
use crate::server::Server;
use crate::store::RunId;
use crate::supervise::OUTPUT;
use crate::{Result, text};
use choreographer_core::protocol::Reply;
use choreographer_core::usage::{ContextItem, ContextKind, ContextOf, Purpose, SessionContext};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use tracing::warn;

/// How many characters make up a token. Measured in 301 steps of Claude without thoughts, in which
/// at least 4,000 characters were added. Half of them were off by less than 5%, and nine of ten by
/// less than 18%.
const CHARACTERS_PER_TOKEN: f64 = 2.5;

/// The size of an image says little about its file. In 39 steps of Claude it was between 250 and
/// 4,800 tokens, and this in the middle.
const IMAGE_TOKENS: u64 = 1_250;

/// More items are not shown.
const ITEMS: usize = 20;

/// Something that was added to the context.
struct Piece {
    /// The ID of its line, which says what stays after a compaction.
    line: String,
    kind: ContextKind,
    name: String,
    tokens: u64,
}

/// What the outputs of a session say, in their order.
#[derive(Default)]
struct Session {
    pieces: Vec<Piece>,
    /// How many of them were there in the last step whose size is known.
    seen: usize,
    /// The message of that step. It is repeated for each of its parts.
    step: String,
    /// The size of the first step, unless something before it is missing.
    first: Option<u64>,
    measured: Option<u64>,
    /// What the calls are, by their ID: a kind for the result, and a name.
    calls: HashMap<String, (ContextKind, String)>,
    compactions: usize,
    /// The next message is the summary that a compaction left.
    expects_summary: bool,
    is_incomplete: bool,
}

/// What was found, with parts that add up.
struct Filled {
    parts: Vec<(ContextKind, u64)>,
    items: Vec<ContextItem>,
}

fn estimate(text: &str) -> u64 {
    (text.chars().count() as f64 / CHARACTERS_PER_TOKEN).round() as u64
}

/// The size of what a tool returned, as the model reads it.
fn result_size(content: &Value) -> u64 {
    if let Some(text) = content.as_str() {
        return estimate(text);
    }
    let blocks = content.as_array().into_iter().flatten();
    let sizes = blocks.map(|block| match block["type"].as_str() {
        Some("image") => IMAGE_TOKENS,
        _ => estimate(block["text"].as_str().unwrap_or_default()),
    });
    sizes.sum()
}

/// A name in one line.
fn one_line(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    text::cut(&words.join(" "))
}

/// Removes the directories of worktrees from all paths in a text. Each is `<project>/<name>` in
/// `worktrees`, which can have several paths.
fn relative(text: &str, worktrees: &[impl AsRef<str>]) -> String {
    let mut result = text.to_owned();
    for directory in worktrees {
        let directory = directory.as_ref();
        let mut parts = result.split(directory);
        let mut shorter = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            match part.splitn(4, '/').collect::<Vec<_>>()[..] {
                ["", _, _, rest] => shorter += rest,
                _ => {
                    shorter += directory;
                    shorter += part;
                }
            }
        }
        result = shorter;
    }
    result
}

impl Session {
    fn add(&mut self, line: &str, kind: ContextKind, name: &str, tokens: u64) {
        if tokens > 0 {
            self.pieces.push(Piece {
                line: line.to_owned(),
                kind,
                name: name.to_owned(),
                tokens,
            });
        }
    }

    /// Reads one line of an output. The lines of both agents have different types.
    fn read(&mut self, event: &Value) {
        if event["parent_tool_use_id"].is_string() {
            // A subagent has a context of its own.
            return;
        }
        let line = event["uuid"].as_str().unwrap_or_default();
        let message = &event["message"];
        let blocks = message["content"].as_array().into_iter().flatten();
        match event["type"].as_str() {
            Some("system") if event["subtype"] == "compact_boundary" => {
                self.compact(&event["compact_metadata"]);
            }
            Some("assistant") => {
                self.step(message);
                for block in blocks {
                    self.write(line, block);
                }
            }
            Some("user") => {
                let is_summary = event["isSynthetic"] == true && self.expects_summary;
                for block in blocks {
                    if block["type"] == "tool_result" {
                        self.result(line, block);
                    } else if is_summary && let Some(text) = block["text"].as_str() {
                        self.expects_summary = false;
                        let name = "Summary of what was there before";
                        self.add(line, ContextKind::Summary, name, estimate(text));
                    }
                }
            }
            Some("item.completed") => self.item(&event["item"]),
            _ => {}
        }
    }

    /// The model has read everything so far.
    fn step(&mut self, message: &Value) {
        let Some(size) = claude::context_size(&message["usage"]) else {
            return;
        };
        let id = message["id"].as_str().unwrap_or_default();
        if !id.is_empty() && id == self.step {
            return;
        }
        id.clone_into(&mut self.step);
        if self.measured.is_none() && self.compactions == 0 && !self.is_incomplete {
            self.first = Some(size);
        }
        self.measured = Some(size);
        self.seen = self.pieces.len();
    }

    /// Something that the agent wrote.
    fn write(&mut self, line: &str, block: &Value) {
        match block["type"].as_str() {
            Some("text") => self.say(line, block["text"].as_str().unwrap_or_default()),
            Some("tool_use") => {
                let (name, input) = (block["name"].as_str().unwrap_or_default(), &block["input"]);
                let call = claude::call(name, input);
                let full = one_line(&format!("{} {}", call.name, call.target));
                let size = estimate(name) + estimate(&input.to_string());
                self.add(line, ContextKind::Own, &full, size);
                let result = match name {
                    "Read" => (ContextKind::Files, one_line(&call.target)),
                    "Bash" => (ContextKind::Commands, one_line(&call.target)),
                    _ => (ContextKind::Tools, full),
                };
                if let Some(id) = block["id"].as_str() {
                    self.calls.insert(id.to_owned(), result);
                }
            }
            // Thoughts are empty, and their signature is no text.
            _ => {}
        }
    }

    fn say(&mut self, line: &str, message: &str) {
        let name = one_line(&format!("Message: {}", text::target(message)));
        self.add(line, ContextKind::Own, &name, estimate(message));
    }

    fn result(&mut self, line: &str, block: &Value) {
        let id = block["tool_use_id"].as_str().unwrap_or_default();
        let known = self.calls.get(id).cloned();
        let (kind, name) = known.unwrap_or((ContextKind::Tools, "Unknown call".into()));
        self.add(line, kind, &name, result_size(&block["content"]));
    }

    /// Only what Claude Code kept word for word is still there, and a summary follows.
    fn compact(&mut self, about: &Value) {
        let kept = about["preserved_messages"]["uuids"].as_array();
        let kept = kept.into_iter().flatten().filter_map(Value::as_str);
        let kept: HashSet<_> = kept.collect();
        self.pieces
            .retain(|piece| kept.contains(piece.line.as_str()));
        self.compactions += 1;
        self.expects_summary = true;
        self.measured = None;
        self.seen = 0;
        self.step.clear();
    }

    /// Something that Codex did. It does not say what it changed in files.
    fn item(&mut self, item: &Value) {
        if item["type"] == "agent_message" {
            return self.say("", item["text"].as_str().unwrap_or_default());
        }
        let Some(call) = codex::call(item) else {
            return;
        };
        let target = one_line(&call.target);
        let full = one_line(&format!("{} {}", call.name, call.target));
        match item["type"].as_str() {
            Some("command_execution") => {
                let text = |field: &str| estimate(item[field].as_str().unwrap_or_default());
                self.add("", ContextKind::Own, &full, text("command"));
                let output = text("aggregated_output");
                self.add("", ContextKind::Commands, &target, output);
            }
            Some("mcp_tool_call") => {
                let input = estimate(&item["arguments"].to_string());
                self.add("", ContextKind::Own, &full, input);
                let result = match item["error"]["message"].as_str() {
                    Some(error) => estimate(error),
                    None => result_size(&item["result"]["content"]),
                };
                self.add("", ContextKind::Tools, &full, result);
            }
            _ => {}
        }
    }

    /// Adds up what was there in the last step, or everything if no size is known.
    fn fill(&self, worktrees: &[impl AsRef<str>]) -> Filled {
        let pieces = match self.measured {
            Some(_) => &self.pieces[..self.seen],
            None => &self.pieces,
        };
        let estimated: u64 = pieces.iter().map(|piece| piece.tokens).sum();
        // A compaction can leave out a part of the instructions.
        let instructions = self.first.map(|first| match self.measured {
            Some(measured) => first.min(measured),
            None => first,
        });
        let room = self.measured.map_or(estimated, |measured| {
            (measured - instructions.unwrap_or(0)).min(estimated)
        });
        let scaled = |tokens: u64| match estimated {
            0 => 0,
            _ => (u128::from(tokens) * u128::from(room) / u128::from(estimated)) as u64,
        };

        let mut parts = Vec::new();
        let mut before = 0;
        for kind in ContextKind::ALL {
            let of_kind = pieces.iter().filter(|piece| piece.kind == kind);
            let until = before + of_kind.map(|piece| piece.tokens).sum::<u64>();
            let size = match kind {
                ContextKind::Instructions => instructions.unwrap_or(0),
                ContextKind::NotVisible => self.measured.map_or(0, |measured| {
                    measured - instructions.unwrap_or(0) - scaled(estimated)
                }),
                // Rounding loses nothing this way.
                _ => scaled(until) - scaled(before),
            };
            before = until;
            if size > 0 {
                parts.push((kind, size));
            }
        }

        let mut same: HashMap<(ContextKind, &str), (u64, usize)> = HashMap::new();
        for piece in pieces {
            let sum = same.entry((piece.kind, &piece.name)).or_default();
            *sum = (sum.0 + piece.tokens, sum.1 + 1);
        }
        let items = same
            .into_iter()
            .map(|((kind, name), (tokens, times))| ContextItem {
                kind,
                name: text::clean(&relative(name, worktrees)),
                tokens: scaled(tokens),
                times,
            });
        let mut items: Vec<_> = items.collect();
        items.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.name.cmp(&b.name)));
        items.truncate(ITEMS);
        Filled { parts, items }
    }
}

/// Reads the output of one run line by line, because it can be large.
fn read(session: &mut Session, file: &Path, may_go_on: bool) -> std::io::Result<()> {
    let mut output = BufReader::new(File::open(file)?);
    let mut line = Vec::new();
    while output.read_until(b'\n', &mut line)? > 0 {
        match serde_json::from_str(&String::from_utf8_lossy(&line)) {
            Ok(event) => session.read(&event),
            // The agent is writing this line.
            Err(_) if may_go_on && !line.ends_with(b"\n") => {}
            Err(_) => session.is_incomplete |= line.starts_with(b"{"),
        }
        line.clear();
    }
    Ok(())
}

fn read_all(runs: &[RunId], directory: &Path, is_running: bool) -> Session {
    let mut session = Session::default();
    for (index, run) in runs.iter().enumerate() {
        let file = directory.join(run.0.to_string()).join(OUTPUT);
        let may_go_on = is_running && index + 1 == runs.len();
        if let Err(error) = read(&mut session, &file, may_go_on) {
            warn!(%error, run = run.0, "could not read the output of a run");
            session.is_incomplete = true;
        }
    }
    session
}

impl Server {
    /// Finds what fills the context in one session. Nobody has to wait for this, because the state
    /// is only locked to find the runs.
    pub(crate) fn read_context(
        &self,
        path: &Path,
        of: &ContextOf,
        chosen: Option<usize>,
    ) -> Result<Reply> {
        let sessions = {
            let state = self.state();
            let project = state.locate(path)?.id;
            state.store.sessions(project, of)?
        };
        let Some(last) = sessions.len().checked_sub(1) else {
            return Ok(Reply::Context { session: None });
        };
        let work = sessions
            .iter()
            .rposition(|one| one.purpose == Purpose::Work);
        let index = chosen.or(work).unwrap_or(last).min(last);
        let one = &sessions[index];
        let read = read_all(&one.runs, &self.paths.runs(), one.is_running);
        // Agents can name the real path where ours has a symbolic link.
        let worktrees = self.paths.worktrees();
        let real = worktrees.canonicalize().unwrap_or(worktrees.clone());
        let filled = read.fill(&[&real, &worktrees].map(|path| path.to_string_lossy()));
        Ok(Reply::Context {
            session: Some(Box::new(SessionContext {
                index,
                count: sessions.len(),
                purpose: one.purpose,
                started_at: one.started_at,
                model: one.model.clone(),
                is_running: one.is_running,
                measured: read.measured,
                parts: filled.parts,
                items: filled.items,
                compactions: read.compactions,
                is_incomplete: read.is_incomplete,
            })),
        })
    }
}

#[cfg(test)]
mod tests;
