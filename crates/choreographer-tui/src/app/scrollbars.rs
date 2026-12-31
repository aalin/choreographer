//! Dragging the scrollbars. Drawing records every bar with what it scrolls, and this is the only
//! place where the mouse moves them.

use super::App;
use crate::board::Column;
use crate::mouse::Target;
use crate::scroll::thumb;
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

/// Stands for the end of a text, however long it is by now. Drawing limits it.
pub const END: usize = usize::MAX;

/// What a scrollbar moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scrolled {
    Tasks,
    /// A text in the middle pane that is read from its start.
    Details,
    /// The output or the log, which grow.
    Output,
    Conversation,
    /// The changes of finished or unfinished work.
    Changes,
    Graph,
    Column(Column),
    /// The list of what used tokens, and that of its runs.
    Usage,
    UsedRuns,
    Help,
    Notices,
    /// The list in which the user answers: the question, and the options below it.
    Question,
    Options,
    Find,
    Ready,
    /// The list of what connected agents decided, and the chosen one.
    Decisions,
    Decision,
    /// The list of ideas.
    Ideas,
    /// The questions, decisions and draft of an idea.
    Settled,
    /// The list of the changed files.
    Files,
    /// The text box in which the user writes, and the unsent message to the planner.
    Form,
    Draft,
}

impl Scrolled {
    /// Whether it belongs to what the middle pane shows now.
    fn is_in_details(self) -> bool {
        matches!(self, Self::Details | Self::Output | Self::Changes)
    }
}

/// A scrollbar on the screen.
#[derive(Debug, Clone, Copy)]
struct Bar {
    scrolled: Scrolled,
    area: Rect,
    /// Where the handle starts, and how long it is.
    handle: (usize, usize),
    /// How many lines are not visible.
    hidden: usize,
}

/// The handle that the mouse holds.
#[derive(Debug)]
struct Held {
    scrolled: Scrolled,
    /// The cell of the handle that stays below the pointer.
    grabbed: usize,
    size: usize,
    /// Where the pointer has put the handle. Nothing if something else has scrolled since.
    start: Option<usize>,
    is_at_end: bool,
    /// The text is not there any more, but the button is still pressed.
    is_over: bool,
}

#[derive(Debug, Default)]
pub struct Scrollbars {
    /// Those of the last drawing.
    bars: Vec<Bar>,
    held: Option<Held>,
}

impl Scrollbars {
    pub fn clear(&mut self) {
        self.bars.clear();
    }

    /// Records a bar that is drawn now. Returns where its handle starts, how long it is, and
    /// whether the mouse holds it. Nothing if everything is visible.
    pub fn add(
        &mut self,
        scrolled: Scrolled,
        area: Rect,
        first: usize,
        visible: usize,
        count: usize,
    ) -> Option<(usize, usize, bool)> {
        let height = usize::from(area.height);
        let mut handle = thumb(first, visible, count, height)?;
        let held = self.held.as_ref();
        let held = held.filter(|held| held.scrolled == scrolled && !held.is_over);
        if let Some(held) = held
            && let Some(start) = held.start
        {
            // The text can have grown, or its lines have another height. The handle stays.
            let size = held.size.min(height);
            let last = height - size;
            handle = (
                if held.is_at_end {
                    last
                } else {
                    start.min(last)
                },
                size,
            );
        }
        self.bars.push(Bar {
            scrolled,
            area,
            handle,
            hidden: count - visible,
        });
        Some((handle.0, handle.1, held.is_some()))
    }

    fn bar(&self, scrolled: Scrolled) -> Option<Bar> {
        let mut bars = self.bars.iter();
        bars.find(|bar| bar.scrolled == scrolled).copied()
    }

    /// Whether the last drawing had more of this than what was visible.
    pub fn has(&self, scrolled: Scrolled) -> bool {
        self.bar(scrolled).is_some()
    }

    /// Whether the text in the middle pane, and not only a list above it, can be scrolled.
    pub fn has_details(&self) -> bool {
        self.bars.iter().any(|bar| bar.scrolled.is_in_details())
    }

    /// What the mouse scrolls as long as the button is pressed.
    pub fn held(&self) -> Option<Scrolled> {
        let held = self.held.as_ref().filter(|held| !held.is_over);
        held.map(|held| held.scrolled)
    }

    /// Something else has scrolled, so the handle is where the text is.
    pub fn let_go_on(&mut self) {
        if let Some(held) = &mut self.held {
            held.start = None;
            held.is_at_end = false;
        }
    }

    /// The middle pane shows something else.
    pub fn leave_details(&mut self) {
        let held = self.held.iter_mut();
        held.filter(|held| held.scrolled.is_in_details())
            .for_each(|held| held.is_over = true);
    }

    /// Takes the handle at the pointer. Beside the handle, its middle comes to the pointer.
    fn grab(&mut self, scrolled: Scrolled, y: u16) {
        let Some(bar) = self.bar(scrolled) else {
            return;
        };
        let (start, size) = bar.handle;
        let at = usize::from(y.saturating_sub(bar.area.y));
        let is_on_handle = (start..start + size).contains(&at);
        let last = usize::from(bar.area.height).saturating_sub(size);
        let wanted = at.saturating_sub(size / 2).min(last);
        self.held = Some(Held {
            scrolled,
            grabbed: at - if is_on_handle { start } else { wanted },
            size,
            start: is_on_handle.then_some(start),
            is_at_end: false,
            is_over: false,
        });
    }

    /// Moves the handle to the pointer. Returns the first line that has to be visible then.
    fn drag_to(&mut self, y: u16) -> Option<(Scrolled, usize)> {
        let scrolled = self.held()?;
        let bar = self.bar(scrolled)?;
        let held = self.held.as_mut()?;
        let last = usize::from(bar.area.height).saturating_sub(held.size);
        let at = usize::from(y.saturating_sub(bar.area.y));
        let start = at.saturating_sub(held.grabbed).min(last);
        // It only moved sideways.
        if last == 0 || held.start == Some(start) {
            return None;
        }
        held.start = Some(start);
        held.is_at_end = start == last;
        Some((scrolled, line(start, last, bar.hidden)))
    }

    /// The button is released. Returns what has to go on at its end.
    fn release(&mut self) -> Option<Scrolled> {
        let held = self.held.take()?;
        (held.is_at_end && !held.is_over).then_some(held.scrolled)
    }
}

/// The first visible line for a handle that can start in the cells up to `last`. This is the
/// opposite of [`thumb`].
fn line(start: usize, last: usize, hidden: usize) -> usize {
    match start {
        0 => 0,
        _ if start >= last => END,
        // The handle stays there when it is drawn for this line.
        _ if hidden >= last => (start * hidden).div_ceil(last),
        _ => (start * hidden + last / 2) / last,
    }
}

impl App {
    /// Handles the mouse if it is about a scrollbar. Nothing else reacts then, so that a drag
    /// selects no text and presses nothing where it ends.
    pub(super) fn drags_scrollbar(&mut self, mouse: MouseEvent) -> bool {
        let position = Position::new(mouse.column, mouse.row);
        let hits = self.hits.get_mut();
        let moved = match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                // The terminal may not have told us about the release.
                hits.scrollbars.held = None;
                let target = hits.target(position);
                // A click on anything but an answer means no.
                let Some(Target::Scrollbar(scrolled)) =
                    target.filter(|_| self.confirming.is_none())
                else {
                    return false;
                };
                if !hits.has_slid(position, self.animations.now()) {
                    hits.scrollbars.grab(scrolled, position.y);
                }
                let moved = hits.scrollbars.drag_to(position.y);
                self.dragged = position;
                self.selects_text = false;
                self.panes.release();
                self.pressed = None;
                self.copied = None;
                self.selecting.get_mut().clear();
                moved
            }
            MouseEventKind::Drag(MouseButton::Left) if hits.scrollbars.held.is_some() => {
                hits.scrollbars.drag_to(position.y)
            }
            MouseEventKind::Up(MouseButton::Left) if hits.scrollbars.held.is_some() => {
                // What has arrived in the meantime is behind the end that the user saw.
                hits.scrollbars.release().map(|scrolled| (scrolled, END))
            }
            MouseEventKind::ScrollDown
            | MouseEventKind::ScrollUp
            | MouseEventKind::ScrollLeft
            | MouseEventKind::ScrollRight => {
                hits.scrollbars.let_go_on();
                return false;
            }
            _ => return false,
        };
        if let Some((scrolled, line)) = moved {
            self.show_line(scrolled, line);
        }
        true
    }

    /// Makes a line the first visible one, or shows the end.
    fn show_line(&mut self, scrolled: Scrolled, line: usize) {
        match scrolled {
            Scrolled::Tasks => {
                self.tasks_top.set(line);
                self.tasks_stay.set(Some(self.selection));
            }
            Scrolled::Details => self.details_scroll.set(line),
            Scrolled::Output => self.details_follow.show_line(line),
            Scrolled::Conversation => self.talk().follow.show_line(line),
            Scrolled::Changes => {
                if let Some(reviewing) = self.shown_diff() {
                    reviewing.show_row(line);
                }
            }
            Scrolled::Graph => self.pan.set((self.pan.get().0, line)),
            Scrolled::Column(column) => self.board.top(column).set(line),
            Scrolled::Usage => self.spent.top.set(line),
            Scrolled::UsedRuns => self.spent.details_line().set(line),
            Scrolled::Help => self.help_scroll.set(line),
            Scrolled::Notices => self.notices.show_line(line),
            Scrolled::Question => {
                if let Some(kept) = self.choosing() {
                    kept.choice.question_scroll.set(line);
                }
            }
            Scrolled::Options => self.show_option_line(line),
            Scrolled::Find => {
                if let Some(find) = &mut self.find {
                    find.show_line(line);
                }
            }
            Scrolled::Ready => self.show_ready_line(line),
            Scrolled::Decisions => self.show_decision_row(line),
            Scrolled::Decision => {
                if let Some(list) = &self.permission_list {
                    list.decisions.scroll.set(line);
                }
            }
            Scrolled::Ideas => self.ideas.top.set(line),
            Scrolled::Settled => {
                if let Some(idea) = self.ideas.chosen() {
                    idea.settled_top.set(line);
                }
            }
            Scrolled::Files => self.show_file_line(line),
            Scrolled::Form => {
                if let Some(form) = &self.form {
                    form.editor.show_line(line);
                }
            }
            Scrolled::Draft => {
                if let Some(draft) = self.draft(&self.message_purpose()) {
                    draft.editor.show_line(line);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
