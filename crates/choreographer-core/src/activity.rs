//! What an agent does during a run, as entries that a client can draw. The daemon makes them from
//! the output of the agent, and has cleaned and shortened every text in them.

use serde::{Deserialize, Serialize};

/// Older entries are dropped from a [`Log`]. The run's files have everything.
pub const MAX_ENTRIES: usize = 1000;
/// The same for the size of all texts together, in bytes.
pub const MAX_BYTES: usize = 4_000_000;

/// Later entries have a higher ID. It stays the same when the entry changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntryId {
    pub run: i64,
    /// Counts the entries of the run, from 0.
    pub number: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: EntryId,
    /// Set if a subagent did it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent: Option<Subagent>,
    /// When it began, as long as it runs. Milliseconds since the Unix epoch. A note has it while
    /// it is about a wait that goes on, and is no running command because of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// How long it took, in milliseconds, once it has ended. Nothing if that is not known. If a
    /// command of the agent waited for its turn, this includes the wait, which also has a note
    /// with a duration of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<u64>,
    pub what: What,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subagent {
    /// The number of the call that started it, if it is known.
    pub call: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum What {
    /// The agent wrote it, as Markdown.
    Message { text: String },
    /// The agent used a tool.
    Call(Box<Call>),
    /// We run a command of the project, for the setup or as a check.
    Command {
        command: String,
        state: CallState,
        output: Output,
    },
    /// We say what happens.
    Note { text: String },
    /// The turn of the agent ended.
    Ended {
        error: Option<String>,
        /// Actions that were not allowed.
        denied: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    Running,
    Worked,
    Failed,
    /// The run ended before there was a result.
    Unfinished,
}

/// Fields without a value say that the agent did not report it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    /// What the tool was used on, such as a file or a command. It can have several lines.
    pub target: String,
    pub state: CallState,
    /// The result in a few words, such as "Read 120 lines". It is enough for most readers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Output::is_empty")]
    pub output: Output,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<FileChange>,
    /// How many more files changed.
    #[serde(default)]
    pub more_changes: usize,
    /// Something else ran at the same time, and can have made some of the changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maybe_others: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// The files of the images that it opened, as in [`SeenImage`](crate::seen::SeenImage). They
    /// can have been removed since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

/// The lines of a text whose middle can be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    pub start: Vec<String>,
    /// How many lines are missing between the start and the end.
    #[serde(default)]
    pub left_out: usize,
    #[serde(default)]
    pub end: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    pub kind: ChangeKind,
    /// How many lines were added and removed, also those that are left out below.
    pub added: usize,
    pub removed: usize,
    /// Empty if it is only known that the file changed, such as for a binary file.
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Changed,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLine {
    /// The number is the one in the new file, or in the old one for a removed line.
    Added(Option<u32>, String),
    Removed(Option<u32>, String),
    Same(Option<u32>, String),
    /// Lines between two changes, which the agent did not report.
    Gap,
    /// So many lines are missing here.
    LeftOut(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub text: String,
    pub state: StepState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Done,
    Current,
    Open,
}

impl Call {
    /// A call that has just begun.
    pub fn new(name: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            target: target.into(),
            state: CallState::Running,
            summary: None,
            output: Output::default(),
            changes: Vec::new(),
            more_changes: 0,
            maybe_others: false,
            steps: Vec::new(),
            images: Vec::new(),
        }
    }
}

impl Output {
    pub fn is_empty(&self) -> bool {
        self.start.is_empty() && self.end.is_empty() && self.left_out == 0
    }

    fn bytes(&self) -> usize {
        self.start.iter().chain(&self.end).map(String::len).sum()
    }
}

/// How long something took, in milliseconds. Nothing if the clock was set back meanwhile.
pub fn duration(began: i64, ended: i64) -> Option<u64> {
    u64::try_from(ended - began).ok()
}

impl Entry {
    /// It ends now, by the same clock as `since`.
    pub fn end(&mut self, now: i64) {
        self.took = self.since.take().and_then(|began| duration(began, now));
    }

    /// The state of a call or a command.
    pub fn state(&self) -> Option<CallState> {
        match &self.what {
            What::Call(call) => Some(call.state),
            What::Command { state, .. } => Some(*state),
            What::Message { .. } | What::Note { .. } | What::Ended { .. } => None,
        }
    }

    /// Whether the daemon did it, and not the agent.
    fn is_ours(&self) -> bool {
        matches!(self.what, What::Command { .. } | What::Note { .. })
    }

    /// Everything in one short text, without results.
    pub fn line(&self) -> String {
        let first = |text: &str| text.lines().next().unwrap_or_default().to_owned();
        match &self.what {
            What::Message { text } | What::Note { text } => text.clone(),
            What::Call(call) if call.target.is_empty() => format!("> {}", call.name),
            What::Call(call) => format!("> {}: {}", call.name, first(&call.target)),
            What::Command { command, .. } => format!("$ {command}"),
            What::Ended {
                error: Some(error), ..
            } => format!("Turn failed: {error}"),
            What::Ended { denied, .. } if !denied.is_empty() => {
                format!("Turn ended. Not allowed: {}", denied.join(", "))
            }
            What::Ended { .. } => "Turn ended".into(),
        }
    }

    fn bytes(&self) -> usize {
        // The fields around the texts need space, too.
        const REST: usize = 100;
        let texts = match &self.what {
            What::Message { text } | What::Note { text } => text.len(),
            What::Command {
                command, output, ..
            } => command.len() + output.bytes(),
            What::Ended { error, denied } => {
                error.as_ref().map_or(0, String::len)
                    + denied.iter().map(String::len).sum::<usize>()
            }
            What::Call(call) => {
                let lines = call.changes.iter().flat_map(|change| &change.lines);
                let lines = lines.map(|line| match line {
                    DiffLine::Added(_, text)
                    | DiffLine::Removed(_, text)
                    | DiffLine::Same(_, text) => text.len(),
                    DiffLine::Gap | DiffLine::LeftOut(_) => 0,
                });
                let steps = call.steps.iter().map(|step| step.text.len());
                let images = call.images.iter().map(String::len);
                let parts = lines.chain(steps).chain(images);
                call.target.len() + call.output.bytes() + parts.sum::<usize>()
            }
        };
        REST + texts
    }

    /// Says that nothing more will come, if it still runs.
    fn close(&mut self) -> bool {
        let state = match &mut self.what {
            What::Call(call) => &mut call.state,
            What::Command { state, .. } => state,
            // A wait whose end nobody saw.
            What::Note { .. } => return self.since.take().is_some(),
            _ => return false,
        };
        if *state != CallState::Running {
            return false;
        }
        *state = CallState::Unfinished;
        self.since = None;
        true
    }
}

/// What the last agent did for an assignment, and what we did after that. The daemon and the
/// clients both use it, so they always agree about what is in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Log {
    entries: Vec<Entry>,
    bytes: usize,
}

impl Log {
    /// Adds an entry, or replaces the earlier state of it.
    pub fn add(&mut self, entry: Entry) {
        match self
            .entries
            .binary_search_by_key(&entry.id, |known| known.id)
        {
            Ok(index) => {
                self.bytes = self.bytes + entry.bytes() - self.entries[index].bytes();
                self.entries[index] = entry;
            }
            // It was dropped before its result came.
            Err(index) if index < self.entries.len() => return,
            Err(_) => {
                if !entry.is_ours() {
                    // Another agent goes on, so what the one before did is history.
                    let run = entry.id.run;
                    self.drop_first(self.entries.partition_point(|known| known.id.run < run));
                }
                self.bytes += entry.bytes();
                self.entries.push(entry);
            }
        }
        let mut excess = self.entries.len().saturating_sub(MAX_ENTRIES);
        let kept = self.entries[excess..].iter();
        let mut bytes: usize = self.bytes - self.size_of_first(excess);
        // The newest entry always stays.
        for entry in kept.take(self.entries.len() - excess - 1) {
            if bytes <= MAX_BYTES {
                break;
            }
            bytes -= entry.bytes();
            excess += 1;
        }
        self.drop_first(excess);
    }

    fn size_of_first(&self, count: usize) -> usize {
        self.entries[..count].iter().map(Entry::bytes).sum()
    }

    fn drop_first(&mut self, count: usize) {
        self.bytes -= self.size_of_first(count);
        self.entries.drain(..count);
    }

    /// Ends everything that still runs, because its run is over. Returns what changed.
    pub fn close(&mut self) -> Vec<Entry> {
        let mut changed = Vec::new();
        for entry in &mut self.entries {
            if entry.close() {
                changed.push(entry.clone());
            }
        }
        changed
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn into_entries(self) -> Vec<Entry> {
        self.entries
    }

    /// Whether an agent did any of it.
    pub fn has_agent(&self) -> bool {
        self.entries.iter().any(|entry| !entry.is_ours())
    }

    /// How many entries at the start of the run were dropped.
    pub fn dropped(&self) -> usize {
        self.entries
            .first()
            .map_or(0, |entry| entry.id.number as usize)
    }

    /// The entry that runs now, the newest one if there are several.
    pub fn running(&self) -> Option<&Entry> {
        let mut entries = self.entries.iter().rev();
        entries.find(|entry| entry.state() == Some(CallState::Running))
    }
}

impl FromIterator<Entry> for Log {
    fn from_iter<T: IntoIterator<Item = Entry>>(entries: T) -> Self {
        let mut log = Self::default();
        entries.into_iter().for_each(|entry| log.add(entry));
        log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(run: i64, number: u32, what: What) -> Entry {
        Entry {
            id: EntryId { run, number },
            subagent: None,
            since: None,
            took: None,
            what,
        }
    }

    fn message(run: i64, number: u32, text: &str) -> Entry {
        entry(run, number, What::Message { text: text.into() })
    }

    fn call(run: i64, number: u32, state: CallState) -> Entry {
        let mut call = Call::new("Bash", "cargo test\nmore");
        call.state = state;
        entry(run, number, What::Call(Box::new(call)))
    }

    fn command(run: i64, number: u32) -> Entry {
        let what = What::Command {
            command: "./check".into(),
            state: CallState::Running,
            output: Output::default(),
        };
        entry(run, number, what)
    }

    fn ids(log: &Log) -> Vec<(i64, u32)> {
        let ids = log.entries().iter().map(|entry| entry.id);
        ids.map(|id| (id.run, id.number)).collect()
    }

    #[test]
    fn a_result_replaces_its_call_and_nothing_is_repeated() {
        let mut log = Log::default();
        for number in 0..3 {
            log.add(call(1, number, CallState::Running));
        }
        log.add(call(1, 1, CallState::Worked));
        log.add(call(1, 1, CallState::Worked));
        assert_eq!(ids(&log), [(1, 0), (1, 1), (1, 2)]);
        assert_eq!(log.running().unwrap().id.number, 2);
        let closed = log.close();
        assert_eq!(closed.len(), 2, "one had a result");
        assert_eq!(closed[0].state(), Some(CallState::Unfinished));
        assert!(log.running().is_none() && log.close().is_empty());
    }

    #[test]
    fn another_agent_replaces_the_one_before_but_our_commands_do_not() {
        let mut log: Log = [message(1, 0, "a"), command(2, 0)].into_iter().collect();
        assert_eq!(ids(&log), [(1, 0), (2, 0)]);
        log.add(message(2, 1, "b"));
        assert_eq!(ids(&log), [(2, 0), (2, 1)]);
        log.add(command(3, 0));
        assert_eq!(ids(&log), [(2, 0), (2, 1), (3, 0)]);
    }

    #[test]
    fn old_entries_are_dropped_and_their_results_do_not_come_back() {
        let mut log = Log::default();
        let count = MAX_ENTRIES as u32 + 5;
        (0..count).for_each(|number| log.add(call(1, number, CallState::Running)));
        assert_eq!((log.entries().len(), log.dropped()), (MAX_ENTRIES, 5));
        log.add(call(1, 2, CallState::Worked));
        assert_eq!((log.entries().len(), log.dropped()), (MAX_ENTRIES, 5));

        let long = "x".repeat(MAX_BYTES / 4);
        let long = (0..9).map(|number| message(2, number, &long));
        let mut log: Log = long.collect();
        assert_eq!(log.dropped(), 6);
        log.add(message(2, 9, &"x".repeat(MAX_BYTES * 2)));
        assert_eq!(ids(&log), [(2, 9)], "the newest one stays");
        log.add(message(2, 10, "short"));
        assert_eq!(ids(&log), [(2, 10)]);
    }

    #[test]
    fn every_entry_has_a_short_line() {
        let ended = |error: Option<&str>, denied: &[&str]| {
            let error = error.map(Into::into);
            let denied = denied.iter().map(|one| (*one).into()).collect();
            entry(1, 0, What::Ended { error, denied }).line()
        };
        assert_eq!(call(1, 0, CallState::Failed).line(), "> Bash: cargo test");
        assert_eq!(command(1, 0).line(), "$ ./check");
        assert_eq!(ended(None, &[]), "Turn ended");
        assert_eq!(ended(Some("overloaded"), &[]), "Turn failed: overloaded");
        let denied = ended(None, &["Bash: git push", "Read: x"]);
        assert_eq!(denied, "Turn ended. Not allowed: Bash: git push, Read: x");
    }

    #[test]
    fn entries_survive_a_round_trip() {
        let mut full = Call::new("Edit", "a.rs");
        full.changes.push(FileChange {
            path: "a.rs".into(),
            kind: ChangeKind::Changed,
            added: 1,
            removed: 0,
            lines: vec![DiffLine::Added(Some(3), "x".into()), DiffLine::Gap],
        });
        let full = entry(1, 1, What::Call(Box::new(full)));
        for entry in [full, command(1, 2), message(1, 3, "Hi")] {
            let text = serde_json::to_string(&entry).unwrap();
            assert_eq!(serde_json::from_str::<Entry>(&text).unwrap(), entry);
        }
    }
}
