//! The graph as a picture: which one is needed, which one the terminal has, and how a new one takes
//! its place.
//!
//! Drawing the screen says with [`GraphPicture::want`] what should be visible, and gets the picture
//! that the terminal has now. After each drawing, [`GraphPicture::settle`] asks a thread for a new
//! one if something visible has changed. [`GraphPicture::send`] gives it to the terminal in pieces,
//! so that a key never waits for all of it. The one before stays until then.

pub mod font;
pub mod paint;
pub mod part;

use crate::graphics::{self, Used};
use choreographer_core::graph::TaskId;
use choreographer_core::layout::Layout;
use paint::Scene;
use part::Part;
use ratatui::layout::Rect;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

/// The name of the thread that draws. If it panics, the TUI goes on.
pub const PAINTER: &str = "picture";

/// A picture of the graph, and what a click in it hits.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub scene: Scene,
    /// The cells that it takes, within the area of the graph.
    pub place: Rect,
    /// Within the area of the graph as well.
    pub targets: Vec<(Rect, TaskId)>,
    /// What it was made from.
    pub part: Part,
    pub layout: Arc<Layout>,
}

impl Picture {
    /// By how many columns and rows this picture has to move to be where another part has the same.
    /// Nothing if that shows something else, or has another scale.
    pub fn moved(&self, part: &Part, layout: &Layout) -> (i32, i32) {
        let is_same = self.part.cell == part.cell
            && (self.part.scale - part.scale).abs() < 1e-9
            && *self.layout == *layout;
        if !is_same {
            return (0, 0);
        }
        let cells = |from: f64, to: f64, cell: f64| ((to - from) / cell).round() as i32;
        (
            cells(self.part.left, part.left, part.cell.0),
            cells(self.part.top, part.top, part.cell.1),
        )
    }
}

/// Something for the thread that draws. Newer ones have higher numbers.
#[derive(Debug)]
pub struct Job {
    number: u64,
    picture: Arc<Picture>,
}

/// What the thread has made of it.
#[derive(Debug)]
pub struct Drawn {
    number: u64,
    picture: Arc<Picture>,
    /// As the terminal wants it.
    data: String,
}

#[derive(Debug)]
struct Sending {
    number: u8,
    picture: Arc<Picture>,
    pieces: VecDeque<String>,
}

#[derive(Debug, Default)]
struct State {
    /// What the current drawing needs.
    wanted: Option<Picture>,
    /// The graph was visible as a picture in the last drawing.
    is_visible: bool,
    /// The newest one that the thread was asked for, and its number.
    asked: Option<Arc<Picture>>,
    last: u64,
    /// The newest one that is finished.
    drawn: Option<Drawn>,
    sending: Option<Sending>,
    /// What the terminal has, with its number there.
    shown: Option<(u8, Arc<Picture>)>,
    /// The number of the one before, which the next drawing does not use any more.
    old: Option<u8>,
    /// Commands for other pictures. They have to wait until the last piece is sent.
    held: String,
}

#[derive(Debug, Default)]
pub struct GraphPicture {
    is_supported: Cell<bool>,
    state: RefCell<State>,
    used: Used,
}

impl State {
    /// Whether the newest picture is finished, but not on its way to the terminal.
    fn has_new(&self) -> bool {
        let Some(drawn) = self.drawn.as_ref() else {
            return false;
        };
        let shown = self.shown.as_ref();
        let is_shown = shown.is_some_and(|(_, shown)| Arc::ptr_eq(shown, &drawn.picture));
        self.is_visible && self.sending.is_none() && !is_shown
    }
}

impl GraphPicture {
    pub fn new(used: Used) -> Self {
        Self {
            used,
            ..Self::default()
        }
    }

    /// The terminal can show images in the exact colors of the theme.
    pub fn support(&self) {
        self.is_supported.set(true);
    }

    pub fn is_supported(&self) -> bool {
        self.is_supported.get()
    }

    pub fn start_frame(&self) {
        self.state.borrow_mut().wanted = None;
    }

    /// Says what should be visible. Returns what the terminal has now, with its number.
    pub fn want(&self, picture: Picture) -> Option<(u8, Arc<Picture>)> {
        let mut state = self.state.borrow_mut();
        state.wanted = Some(picture);
        state.shown.clone()
    }

    /// Ends a drawing. `others` are commands for other pictures. Returns what the terminal has to
    /// do now, and what has to be drawn.
    pub fn settle(&self, others: &str) -> (String, Option<Job>) {
        let state = &mut *self.state.borrow_mut();
        let mut commands = String::from(others);
        let old = state.old.take();
        let mut job = None;
        state.is_visible = state.wanted.is_some();
        match state.wanted.take() {
            None => {
                let gone = state.shown.take().map(|(number, _)| number);
                commands.extend(gone.map(graphics::remove));
                state.asked = None;
            }
            Some(wanted) if state.asked.as_deref() != Some(&wanted) => {
                state.last += 1;
                let number = state.last;
                let mut known = state.drawn.as_mut();
                if let Some(drawn) = known.as_mut().filter(|one| *one.picture == wanted) {
                    // It is the newest one again. What is drawn meanwhile is not needed.
                    drawn.number = number;
                    state.asked = Some(drawn.picture.clone());
                } else {
                    if state.shown.is_none() && state.sending.is_none() {
                        // From the last time that the graph was visible.
                        state.drawn = None;
                    }
                    let picture = Arc::new(wanted);
                    state.asked = Some(picture.clone());
                    job = Some(Job { number, picture });
                }
            }
            Some(_) => {}
        }
        commands.extend(old.map(graphics::remove));
        if state.sending.is_some() {
            state.held.push_str(&commands);
            commands.clear();
        }
        (commands, job)
    }

    pub fn drawn(&self, drawn: Drawn) {
        let state = &mut *self.state.borrow_mut();
        let newest = state.drawn.as_ref().map_or(0, |drawn| drawn.number);
        if drawn.number > newest {
            state.drawn = Some(drawn);
        }
    }

    /// The next piece for the terminal. Nothing if no picture is on its way, and only then other
    /// pictures can be sent.
    pub fn send(&self) -> Option<String> {
        let state = &mut *self.state.borrow_mut();
        if state.has_new()
            && let Some(drawn) = &state.drawn
        {
            let shown = state.shown.as_ref().map(|(number, _)| *number);
            let mut numbers = graphics::GRAPH.into_iter();
            let number = numbers.find(|number| Some(*number) != shown)?;
            let Picture { scene, place, .. } = &*drawn.picture;
            let size = (scene.width, scene.height);
            let pieces = graphics::pieces(number, &drawn.data, size, place.width, place.height);
            self.used.add(number);
            self.used.set_sending(true);
            state.sending = Some(Sending {
                number,
                picture: drawn.picture.clone(),
                pieces: pieces.into(),
            });
        }
        let sending = state.sending.as_mut()?;
        let mut piece = sending.pieces.pop_front().unwrap_or_default();
        if sending.pieces.is_empty()
            && let Some(sent) = state.sending.take()
        {
            self.used.set_sending(false);
            let before = state.shown.replace((sent.number, sent.picture));
            state.old = before.map(|(number, _)| number);
            piece.push_str(&std::mem::take(&mut state.held));
        }
        Some(piece)
    }

    /// The terminal has lost all pictures.
    pub fn lost(&self) {
        let state = &mut *self.state.borrow_mut();
        state.sending = None;
        state.shown = None;
        state.old = None;
        state.held.clear();
        self.used.set_sending(false);
    }

    /// How long nothing has to be drawn.
    pub fn idle(&self) -> Option<Duration> {
        let state = self.state.borrow();
        (state.sending.is_some() || state.has_new()).then_some(Duration::ZERO)
    }
}

/// Starts the thread that draws. It ends with the sender.
pub fn start_painter(report: impl Fn(Drawn) + Send + 'static) -> Sender<Job> {
    let (sender, jobs) = channel::<Job>();
    let work = move || {
        while let Ok(job) = jobs.recv() {
            // Only the newest one matters if several wait.
            let job = jobs.try_iter().last().unwrap_or(job);
            // A mistake must not end the thread. The picture before stays then.
            if let Ok(Some(drawn)) = catch_unwind(AssertUnwindSafe(|| job.run())) {
                report(drawn);
            }
        }
    };
    // Without the thread, the text graph stays.
    let _ = thread::Builder::new().name(PAINTER.into()).spawn(work);
    sender
}

impl Job {
    fn run(self) -> Option<Drawn> {
        let data = graphics::compress(&self.picture.scene.draw()?)?;
        Some(Drawn {
            number: self.number,
            picture: self.picture,
            data,
        })
    }
}

#[cfg(test)]
mod tests;
