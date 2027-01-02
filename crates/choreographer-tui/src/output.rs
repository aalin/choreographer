//! What the middle pane knows about the output of an agent: the entries, which of them are open,
//! and how they look. [`crate::view`] draws them.

use crate::review::{Code, Kind, Marks, Row};
use choreographer_core::activity::{DiffLine, Entry, EntryId, FileChange, Log, What};
use ratatui::text::Line;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// How an entry looks at some width.
#[derive(Debug)]
pub struct Block {
    pub width: usize,
    pub is_open: bool,
    pub count: usize,
    /// Nothing for a message. Markdown keeps its lines, because it has to know which of its links
    /// are visible.
    pub lines: Option<Vec<Line<'static>>>,
    /// The rows that open and close it. Empty if there is nothing more to see.
    pub switches: Vec<usize>,
    /// It has a single line, so that several of them need no space in between.
    pub is_short: bool,
    /// The rows with changed code, and the index of each in [`Changes`].
    pub code: Vec<(usize, usize)>,
}

/// The changed files of an entry, in the form of a review.
#[derive(Debug)]
pub struct Changes {
    rows: Vec<Row>,
    code: Code,
}

impl Changes {
    /// The rows before the lines of each file: its name and the start of the first part.
    pub const HEAD: usize = 2;

    fn new(changes: &[FileChange]) -> Self {
        let row = |kind, text: &str, number: Option<u32>| Row {
            kind,
            text: text.to_owned(),
            number: number.map(|number| number as usize),
        };
        let mut rows = Vec::new();
        for change in changes {
            rows.push(row(Kind::File, &change.path, None));
            rows.push(row(Kind::Hunk, "", None));
            rows.extend(change.lines.iter().map(|line| match line {
                DiffLine::Added(number, text) => row(Kind::Added, text, *number),
                DiffLine::Removed(number, text) => row(Kind::Removed, text, *number),
                DiffLine::Same(number, text) => row(Kind::Context, text, *number),
                // What follows is somewhere else in the file.
                DiffLine::Gap | DiffLine::LeftOut(_) => row(Kind::Hunk, "", None),
            }));
        }
        Self {
            code: Code::new(&rows),
            rows,
        }
    }

    /// A line, and what is special in it. This parses the part of the file around it.
    pub fn line(&self, index: usize) -> Option<(&Row, &Marks)> {
        Some((self.rows.get(index)?, self.code.marks(&self.rows, index)?))
    }
}

fn changes(entry: &Entry) -> &[FileChange] {
    match &entry.what {
        What::Call(call) => &call.changes,
        _ => &[],
    }
}

#[derive(Debug, Default)]
pub struct Output {
    log: Log,
    /// When something happened last, in milliseconds since the Unix epoch, if it is known.
    pub since: Option<i64>,
    /// Long results are open, apart from the exceptions. This stays when another task is shown.
    all_open: bool,
    exceptions: BTreeSet<EntryId>,
    /// Formatting takes time, so it is only done again when something changes. The theme does not
    /// change as long as the program runs.
    blocks: RefCell<HashMap<EntryId, Rc<Block>>>,
    /// The changes that were visible. They do not depend on the width or on what is open.
    changes: RefCell<HashMap<EntryId, Rc<Changes>>>,
    /// How many blocks were formatted, and how many lines were copied to draw them.
    #[cfg(test)]
    pub work: std::cell::Cell<(usize, usize)>,
}

impl Output {
    pub fn clear(&mut self) {
        self.set(Vec::new(), None);
        self.exceptions.clear();
    }

    /// Shows these entries instead of the ones before.
    pub fn set(&mut self, entries: Vec<Entry>, since: Option<i64>) {
        self.log = entries.into_iter().collect();
        self.since = since;
        self.blocks.borrow_mut().clear();
        self.changes.borrow_mut().clear();
    }

    /// Adds an entry, or a new state of one.
    pub fn add(&mut self, entry: Entry, now: i64) {
        self.since = Some(now);
        self.blocks.borrow_mut().remove(&entry.id);
        let entries = self.log.entries();
        let known = entries.binary_search_by_key(&entry.id, |known| known.id);
        if known.is_ok_and(|known| changes(&entries[known]) != changes(&entry)) {
            self.changes.borrow_mut().remove(&entry.id);
        }
        let first = |log: &Log| log.entries().first().map(|entry| entry.id);
        let before = first(&self.log);
        self.log.add(entry);
        let first = first(&self.log);
        if let Some(first) = first.filter(|_| first != before) {
            self.blocks.borrow_mut().retain(|id, _| *id >= first);
            self.changes.borrow_mut().retain(|id, _| *id >= first);
            self.exceptions = self.exceptions.split_off(&first);
        }
    }

    pub fn log(&self) -> &Log {
        &self.log
    }

    pub fn is_open(&self, id: EntryId) -> bool {
        self.all_open != self.exceptions.contains(&id)
    }

    /// Opens or closes one block.
    pub fn toggle(&mut self, id: EntryId) {
        if !self.exceptions.remove(&id) {
            self.exceptions.insert(id);
        }
    }

    /// Opens all blocks, or closes them if they are open.
    pub fn toggle_all(&mut self) {
        self.all_open = !self.all_open;
        self.exceptions.clear();
    }

    pub fn all_open(&self) -> bool {
        self.all_open
    }

    /// Whether a block can be opened or closed, as far as they were drawn.
    pub fn can_fold(&self) -> bool {
        let blocks = self.blocks.borrow();
        blocks.values().any(|block| !block.switches.is_empty())
    }

    /// Returns how an entry looks, and formats it only if that is not known.
    pub fn block(
        &self,
        entry: &Entry,
        width: usize,
        format: impl FnOnce(bool) -> Block,
    ) -> Rc<Block> {
        let is_open = self.is_open(entry.id);
        let mut blocks = self.blocks.borrow_mut();
        let known = blocks.get(&entry.id);
        if let Some(block) = known.filter(|block| (block.width, block.is_open) == (width, is_open))
        {
            return block.clone();
        }
        let block = Rc::new(format(is_open));
        #[cfg(test)]
        self.count_work(1, 0);
        blocks.insert(entry.id, block.clone());
        block
    }

    /// The changes of an entry that is visible.
    pub fn changes(&self, entry: &Entry) -> Rc<Changes> {
        let mut known = self.changes.borrow_mut();
        let new = || Rc::new(Changes::new(changes(entry)));
        known.entry(entry.id).or_insert_with(new).clone()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use choreographer_core::activity::{Call, CallState, Output as Text, What};

    pub fn entry(number: u32, what: What) -> Entry {
        Entry {
            id: EntryId { run: 1, number },
            subagent: None,
            since: None,
            took: None,
            what,
        }
    }

    /// What an agent did when this is the short text about it.
    pub fn did(line: &str) -> What {
        if let Some(command) = line.strip_prefix("$ ") {
            return What::Command {
                command: command.into(),
                state: CallState::Running,
                output: Text::default(),
            };
        }
        if let Some(call) = line.strip_prefix("> ") {
            let (name, target) = call.split_once(": ").unwrap_or((call, ""));
            return What::Call(Box::new(Call::new(name, target)));
        }
        let denied = line.strip_prefix("Turn ended. Not allowed: ");
        if line == "Turn ended" || denied.is_some() {
            return What::Ended {
                error: None,
                denied: denied.into_iter().map(Into::into).collect(),
            };
        }
        match line.strip_prefix("Turn failed: ") {
            Some(error) => What::Ended {
                error: Some(error.into()),
                denied: Vec::new(),
            },
            None => What::Message { text: line.into() },
        }
    }

    impl Output {
        /// How many parts of changed files were parsed.
        pub fn parsed(&self) -> usize {
            let changes = self.changes.borrow();
            changes.values().map(|changes| changes.code.parsed()).sum()
        }

        pub fn count_work(&self, blocks: usize, lines: usize) {
            let (formatted, copied) = self.work.get();
            self.work.set((formatted + blocks, copied + lines));
        }

        /// Replaces everything by entries with these short texts.
        pub fn show<T: AsRef<str>>(&mut self, lines: impl IntoIterator<Item = T>) {
            let entries = (0..).zip(lines);
            let entries = entries.map(|(number, line)| entry(number, did(line.as_ref())));
            self.set(entries.collect(), None);
        }

        /// The short texts of all entries.
        pub fn lines(&self) -> Vec<String> {
            self.log.entries().iter().map(Entry::line).collect()
        }
    }

    #[test]
    fn a_block_is_formatted_again_only_if_something_changed() {
        let mut output = Output::default();
        output.show(["one", "two"]);
        let count = std::cell::Cell::new(0);
        let format = |output: &Output, width: usize| {
            for entry in output.log().entries() {
                output.block(entry, width, |is_open| {
                    count.set(count.get() + 1);
                    Block {
                        width,
                        is_open,
                        count: 1,
                        lines: None,
                        switches: Vec::new(),
                        is_short: true,
                        code: Vec::new(),
                    }
                });
            }
            count.take()
        };
        assert_eq!(format(&output, 80), 2);
        assert_eq!(format(&output, 80), 0);
        assert_eq!(format(&output, 70), 2, "another width");
        output.add(entry(1, did("changed")), 0);
        assert_eq!(format(&output, 70), 1, "a new state");
        output.toggle(EntryId { run: 1, number: 0 });
        assert_eq!(format(&output, 70), 1, "it is open now");
        output.toggle_all();
        assert_eq!(format(&output, 70), 1, "the other one is open now");
        assert!(output.is_open(EntryId { run: 1, number: 0 }));
    }
}
