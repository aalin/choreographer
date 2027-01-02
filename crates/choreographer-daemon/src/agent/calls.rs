//! Numbers what an agent does, and brings the results of tools to their calls.

use super::{AgentEvent, Opened};
use crate::text;
use choreographer_core::activity::{
    Call, CallState, ChangeKind, DiffLine, Entry, EntryId, FileChange, Subagent, What, duration,
};
use serde_json::Value;
use std::collections::HashMap;

/// More changed files of one call are only counted.
pub const FILES: usize = 20;
/// The lines of all files of one call, in bytes.
const BYTES: usize = 16_000;

/// The calls of one run.
pub struct Calls {
    run: i64,
    next: u32,
    /// The clock of the daemon, if the agent works now.
    pub now: Option<i64>,
    /// Messages of the planner go to the conversation, which keeps all of them.
    pub has_whole_messages: bool,
    /// The calls without a result, by the ID that the agent gave them.
    open: HashMap<String, Open>,
    /// The entries of all calls.
    numbers: HashMap<String, u32>,
}

/// A call without a result.
struct Open {
    entry: Entry,
    input: Value,
    began: Times,
}

/// The same moment by the clocks of the agent and of the daemon, as far as they are known.
#[derive(Clone, Copy)]
struct Times {
    agent: Option<i64>,
    daemon: Option<i64>,
}

impl Times {
    /// How long it took until `end`. The clocks can differ, so both times are from the same one.
    fn until(self, end: Self) -> Option<u64> {
        let agent = self.agent.zip(end.agent);
        let (began, ended) = agent.or(self.daemon.zip(end.daemon))?;
        duration(began, ended)
    }
}

/// Who did something, and when.
#[derive(Default, Clone, Copy)]
pub struct Origin<'a> {
    /// The ID of the call that started the subagent, if it was one.
    pub parent: Option<&'a str>,
    pub at: Option<i64>,
}

impl Calls {
    pub fn new(run: i64) -> Self {
        Self {
            run,
            next: 0,
            now: None,
            has_whole_messages: false,
            open: HashMap::new(),
            numbers: HashMap::new(),
        }
    }

    pub fn entry(&mut self, origin: Origin<'_>, what: What) -> Entry {
        let id = EntryId {
            run: self.run,
            number: self.next,
        };
        self.next += 1;
        Entry {
            id,
            subagent: origin.parent.map(|parent| Subagent {
                call: self.numbers.get(parent).copied(),
            }),
            since: None,
            took: None,
            what,
        }
    }

    /// Takes an entry that has a number already.
    pub fn known(&mut self, entry: Entry) -> AgentEvent {
        self.next = self.next.max(entry.id.number + 1);
        AgentEvent::Did(entry)
    }

    pub fn message(&mut self, origin: Origin<'_>, message: &str) -> Option<AgentEvent> {
        let text = match self.has_whole_messages {
            true => text::clean(message).trim().to_owned(),
            false => text::message(message),
        };
        let what = What::Message { text };
        (what
            != What::Message {
                text: String::new(),
            })
        .then(|| AgentEvent::Did(self.entry(origin, what)))
    }

    /// A call begins. If it is known already, this is a new state of it.
    pub fn begin(&mut self, id: &str, origin: Origin<'_>, call: Call, input: Value) -> AgentEvent {
        let what = What::Call(Box::new(call));
        let (mut entry, began) = match self.open.get(id) {
            Some(known) => {
                let entry = Entry {
                    what,
                    ..known.entry.clone()
                };
                (entry, known.began)
            }
            None => (self.entry(origin, what), self.times(origin.at)),
        };
        entry.since = entry.since.or(origin.at).or(self.now);
        if id.is_empty() {
            // Its result could belong to any call.
            return AgentEvent::Did(entry);
        }
        self.numbers.insert(id.to_owned(), entry.id.number);
        let open = Open {
            entry: entry.clone(),
            input,
            began,
        };
        self.open.insert(id.to_owned(), open);
        AgentEvent::Did(entry)
    }

    /// The time of a line, which the agent may say itself.
    fn times(&self, at: Option<i64>) -> Times {
        Times {
            agent: at,
            daemon: self.now,
        }
    }

    /// The result of a call arrives, at this time if the agent says it. Nothing if the call is not
    /// known.
    pub fn end(
        &mut self,
        id: &str,
        at: Option<i64>,
        finish: impl FnOnce(&mut Call, &Value),
    ) -> Option<AgentEvent> {
        let Open {
            mut entry,
            input,
            began,
        } = self.open.remove(id)?;
        entry.since = None;
        entry.took = began.until(self.times(at));
        if let What::Call(call) = &mut entry.what {
            call.state = CallState::Worked;
            finish(call, &input);
        }
        Some(AgentEvent::Did(entry))
    }

    /// The images in the content of a result, if it has just arrived. Claude Code reports them like
    /// the API, and MCP servers in their own way.
    pub fn opened(
        &self,
        entry: EntryId,
        path: Option<String>,
        content: &Value,
    ) -> Option<AgentEvent> {
        self.now?;
        let blocks = content.as_array()?.iter();
        let blocks = blocks.filter(|block| block["type"] == "image");
        let data = blocks.filter_map(|block| {
            let data = block["source"]["data"].as_str();
            data.or_else(|| block["data"].as_str()).map(str::to_owned)
        });
        let images: Vec<_> = data.collect();
        let opened = Opened {
            entry,
            path,
            images,
        };
        (!opened.images.is_empty()).then_some(AgentEvent::Opened(opened))
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.open.contains_key(id)
    }
}

/// A changed file. `lines` are not cleaned yet.
pub fn change(path: &str, kind: ChangeKind, lines: Vec<DiffLine>) -> FileChange {
    let count = |is: fn(&DiffLine) -> bool| lines.iter().filter(|line| is(line)).count();
    let added = count(|line| matches!(line, DiffLine::Added(..)));
    let removed = count(|line| matches!(line, DiffLine::Removed(..)));
    let clean = |text: String| text::cut(&text::clean(&text).replace('\n', " "));
    let lines = lines.into_iter().map(|line| match line {
        DiffLine::Added(number, text) => DiffLine::Added(number, clean(text)),
        DiffLine::Removed(number, text) => DiffLine::Removed(number, clean(text)),
        DiffLine::Same(number, text) => DiffLine::Same(number, clean(text)),
        line => line,
    });
    let (mut lines, left_out, end) = text::lines(lines.collect(), size);
    if left_out > 0 {
        lines.push(DiffLine::LeftOut(left_out));
        lines.extend(end);
    }
    FileChange {
        path: text::target(path),
        kind,
        added,
        removed,
        lines,
    }
}

fn size(line: &DiffLine) -> usize {
    match line {
        DiffLine::Added(_, text) | DiffLine::Removed(_, text) | DiffLine::Same(_, text) => {
            text.len()
        }
        DiffLine::Gap | DiffLine::LeftOut(_) => 0,
    }
}

/// Adds a part of a patch. `old` and `new` are the numbers of its first line, if they are known.
/// Each line begins with its sign.
pub fn hunk<'a>(
    result: &mut Vec<DiffLine>,
    mut old: Option<u32>,
    mut new: Option<u32>,
    lines: impl Iterator<Item = &'a str>,
) {
    if !result.is_empty() {
        result.push(DiffLine::Gap);
    }
    let next = |line: &mut Option<u32>| {
        let now = *line;
        *line = now.map(|now| now.saturating_add(1));
        now
    };
    for line in lines {
        let mut rest = line.chars();
        let sign = rest.next();
        let text = rest.as_str().to_owned();
        result.push(match sign {
            Some('+') => DiffLine::Added(next(&mut new), text),
            Some('-') => DiffLine::Removed(next(&mut old), text),
            // It only says that the file does not end with a line break.
            Some('\\') => continue,
            _ => {
                next(&mut old);
                DiffLine::Same(next(&mut new), text)
            }
        });
    }
}

/// Adds changed files to a call, as long as there is room.
pub fn add_changes(call: &mut Call, changes: impl Iterator<Item = FileChange>) {
    let mut bytes = 0;
    for change in changes {
        if call.changes.len() >= FILES || bytes >= BYTES {
            call.more_changes += 1;
            continue;
        }
        bytes += change.lines.iter().map(size).sum::<usize>();
        call.changes.push(change);
    }
}
