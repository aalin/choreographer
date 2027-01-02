//! Going to a text that the search has found: which view shows it, what has to be loaded for that,
//! and which lines are marked for a moment. Drawing scrolls there, because only it knows the lines.

use super::help::Help;
use super::{Action, App, Selection, Shown, View};
use crate::panes::Pane;
use choreographer_core::protocol::{ChatMessage, Command, LogEntry, Speaker};
use choreographer_core::search::{Around, Hit, Kind, Whole};
use choreographer_texts::tui as texts;
use ratatui::text::Line;
use std::cell::Cell;

/// How long the place is marked, in milliseconds.
const MARKED: i64 = 2500;
/// So many words after the first one that matches tell the place from others.
const WORDS: usize = 12;
/// Stands for what is left out between an older text and the newest ones.
const LEFT_OUT: &str = texts::notices::SEARCH_LEFT_OUT;

/// The text that the user has opened last from the search.
#[derive(Debug)]
pub struct Place {
    pub kind: Kind,
    pub id: i64,
    /// The words of the passage, from the first one that matches.
    words: Vec<String>,
    /// The whole text and when it was written, if no view shows it otherwise.
    pub text: Option<(i64, String)>,
    /// What the middle pane showed when it was opened there.
    shown: Shown,
    /// The next drawing that has the text scrolls to it.
    is_new: Cell<bool>,
    /// When the mark ends.
    until: Cell<Option<i64>>,
}

impl Place {
    /// The line where the passage begins. Lines are broken and formatted, so only words count.
    pub fn line(&self, lines: &[Line<'_>]) -> Option<usize> {
        let first = self.words.first()?;
        let shown = lines.iter().enumerate().flat_map(|(index, line)| {
            let text: String = line.spans.iter().map(|span| &*span.content).collect();
            words(&text).into_iter().map(move |word| (index, word))
        });
        let shown: Vec<_> = shown.collect();
        let mut best = None;
        for (start, (line, word)) in shown.iter().enumerate() {
            if word != first {
                continue;
            }
            let same = shown[start..].iter().zip(&self.words);
            let same = same.take_while(|((_, one), other)| one == *other).count();
            if best.is_none_or(|(most, _)| same > most) {
                best = Some((same, *line));
            }
        }
        best.map(|(_, line)| line)
    }

    /// Whether to scroll there now. This is so once, and the mark begins with it.
    pub fn arrive(&self, now: i64) -> bool {
        let is_new = self.is_new.take();
        if is_new {
            self.until.set(Some(now + MARKED));
        }
        is_new
    }

    pub fn is_marked(&self, now: i64) -> bool {
        self.until.get().is_some_and(|until| now < until)
    }

    /// How long the mark stays.
    pub fn left(&self, now: i64) -> Option<u64> {
        let left = self.until.get()? - now;
        u64::try_from(left).ok().filter(|left| *left > 0)
    }
}

fn words(text: &str) -> Vec<String> {
    let words = text.split(|character: char| !character.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect()
}

impl App {
    /// Shows a text that the search has found. A text that the user writes is kept as a draft.
    pub(super) fn open_text(&mut self, hit: &Hit) -> Vec<Action> {
        // A log entry says little about its task, but the task says all.
        let task = hit.task.map(Selection::Task);
        let in_plan = hit
            .task
            .is_some_and(|task| self.plan.graph.task(task).is_some());
        if hit.kind == Kind::Log
            && in_plan
            && let Some(task) = task
        {
            self.go_to_found(task);
            return Vec::new();
        }
        let selection = hit.assignment.map(|id| self.selection_of(id));
        let selection = match hit.kind {
            Kind::Instructions => task.filter(|_| in_plan),
            _ => selection.filter(|one| match one {
                Selection::Task(_) => true,
                Selection::Work(id) => self.assignments.iter().any(|work| work.id == *id),
            }),
        };
        if selection.is_none() && !matches!(hit.kind, Kind::Conversation | Kind::Log) {
            self.notice = Some(texts::notices::TASK_GONE.into());
            return Vec::new();
        }
        self.find = None;
        self.help = Help::Closed;
        self.after = None;
        self.leave();
        self.leave_choice();
        self.uncover_panes();
        let is_loaded = match hit.kind {
            Kind::Conversation => {
                self.panes.focus(Pane::Planner);
                self.chat
                    .messages
                    .iter()
                    .any(|message| message.id == hit.id)
            }
            Kind::Log => {
                self.uncover();
                self.as_graph = false;
                self.selection = None;
                self.chosen = None;
                self.panes.focus(Pane::Details);
                self.log.iter().any(|entry| entry.id == hit.id)
            }
            kind => {
                let view = match kind {
                    Kind::Instructions => View::Instructions,
                    _ => View::Output,
                };
                if let Some(selection) = selection {
                    self.select_in_list(selection);
                }
                self.show_view(view);
                self.panes.focus(Pane::Details);
                // The output shows a question only until it is answered.
                let question = self.work().and_then(|work| work.question.as_ref());
                let is_open = question.is_some_and(|question| question.id.0 == hit.id);
                match kind {
                    Kind::Questions => is_open,
                    Kind::Reviews => false,
                    _ => true,
                }
            }
        };
        let start = hit.marks.first().map_or(0, |mark| mark.start);
        let mut words = words(&hit.passage[start..]);
        words.truncate(WORDS);
        self.place = Some(Place {
            kind: hit.kind,
            id: hit.id,
            words,
            text: None,
            shown: self.showing(),
            is_new: Cell::new(true),
            until: Cell::new(None),
        });
        if is_loaded {
            return Vec::new();
        }
        let (kind, id) = (hit.kind, hit.id);
        self.send(|path| Command::ReadFound { path, kind, id })
    }

    /// Forgets the place when the middle pane shows something else.
    pub(super) fn check_place(&mut self) {
        let shown = self.showing();
        self.place
            .take_if(|place| place.kind != Kind::Conversation && place.shown != shown);
    }

    fn waits_for(&mut self, kind: Kind, id: i64) -> Option<&mut Place> {
        let place = self.place.as_mut();
        place.filter(|place| (place.kind, place.id) == (kind, id))
    }

    /// The whole text of a place has arrived.
    pub(super) fn text_read(&mut self, whole: Whole) {
        let Some(place) = self.waits_for(whole.kind, whole.id) else {
            return;
        };
        if whole.kind != Kind::Log {
            place.text = Some((whole.at, whole.text));
            return;
        }
        let Some(first) = self.log.first() else {
            return;
        };
        let entry = |id, message| LogEntry {
            id,
            project: first.project,
            at: whole.at,
            message,
        };
        let mut log = vec![entry(whole.id, whole.text)];
        if whole.id + 1 < first.id {
            log.push(entry(whole.id + 1, LEFT_OUT.into()));
        }
        self.log.retain(|entry| entry.id > whole.id);
        self.log.splice(..0, log);
    }

    /// Older messages have arrived. They come before those that are loaded, with a line that says
    /// what is left out. Their numbers grow, so the position in the conversation stays right.
    pub(super) fn messages_read(&mut self, around: Around) {
        if self.waits_for(Kind::Conversation, around.id).is_none() {
            return;
        }
        // Only one older part is kept, because there would be a gap between two of them.
        if let Some(gap) = self.chat.gap.take() {
            self.chat.messages.retain(|message| message.id > gap);
        }
        let first = self
            .chat
            .messages
            .first()
            .map_or(i64::MAX, |message| message.id);
        let mut messages = around.messages;
        messages.retain(|message| message.id < first);
        if let Some(next) = around.next.filter(|next| *next < first) {
            let at = messages.last().map_or(0, |message| message.at);
            messages.push(ChatMessage {
                id: next,
                speaker: Speaker::Event,
                text: LEFT_OUT.into(),
                at,
                asks: Vec::new(),
                closes: None,
                settled_by: None,
                agent: None,
                revision: None,
                images: Vec::new(),
                is_unfinished: false,
                for_architect: false,
            });
            self.chat.gap = Some(next);
        }
        self.chat.messages.splice(..0, messages);
        self.seen.ask_planner();
    }
}
