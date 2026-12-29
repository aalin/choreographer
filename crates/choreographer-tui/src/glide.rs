//! Which cards of the board glide to another place, and where they are now. `view/glide.rs` draws
//! them.
//!
//! Like the slides, this belongs to drawing: the board has its final state at once, and each
//! drawing compares the order of the cards with that of the one before. Only another order starts a
//! movement. So scrolling, selecting or another width never does.

use crate::animation::{Animations, Movement};
use crate::app::Selection;
use crate::board::Column;
use ratatui::layout::{Rect, Size};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// How long a card glides, or a new one takes to appear.
pub const DURATION: Duration = Duration::from_millis(250);
/// How long a card that has arrived stays highlighted, and the time between two frames of it.
const HIGHLIGHT: Duration = Duration::from_millis(400);
const HIGHLIGHT_FRAME: Duration = Duration::from_millis(50);
/// If more cards change at once, nobody can follow them.
const MANY: usize = 5;

/// Where a card belongs in a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub selection: Selection,
    pub column: Column,
    /// The part of the column for its cards.
    pub inner: Rect,
    /// The first line of the card, counted from the first visible one. Nothing if the column shows
    /// no cards.
    pub line: Option<i32>,
    pub height: u16,
    /// Its place on the screen, or the one at the edge where it disappears.
    pub at: (i32, i32),
}

impl Spot {
    /// The visible part of the card.
    pub fn part(&self) -> Rect {
        let Some(line) = self.line else {
            return Rect::ZERO;
        };
        let height = i32::from(self.inner.height);
        let first = line.clamp(0, height);
        let end = (line + i32::from(self.height)).clamp(0, height);
        Rect {
            y: self.inner.y + first as u16,
            height: (end - first) as u16,
            ..self.inner
        }
    }

    fn is_visible(&self) -> bool {
        !self.part().is_empty()
    }

    fn base(&self, is_across: bool) -> (i32, i32) {
        match self.line {
            Some(line) if !is_across => (self.inner.x.into(), i32::from(self.inner.y) + line),
            _ => self.at,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It closes a gap or makes room.
    Displaced,
    New,
    /// It is above the others, and highlighted when it arrives.
    Moved,
}

#[derive(Debug, Clone, Copy)]
pub struct Glide {
    pub selection: Selection,
    pub kind: Kind,
    /// It comes from another column. Otherwise it never leaves its own one.
    pub is_across: bool,
    /// How far away from its place it was at the start.
    offset: (f32, f32),
    /// From 1 to 0.
    way: Movement,
}

impl Glide {
    /// The column and row of the card. They can be outside of the screen.
    pub fn place(&self, spot: &Spot, now: Instant) -> (i32, i32) {
        let (x, y) = spot.base(self.is_across);
        let left = self.way.at(now);
        let (right, down) = self.offset;
        (
            x + (right * left).round() as i32,
            y + (down * left).round() as i32,
        )
    }

    pub fn is_moving(&self, now: Instant) -> bool {
        self.kind != Kind::New && !self.way.is_over(now)
    }

    /// How much of the way is behind it.
    pub fn done(&self, now: Instant) -> f32 {
        1.0 - self.way.at(now)
    }

    /// How much of the highlight is over.
    pub fn faded(&self, now: Instant) -> f32 {
        let passed = now.saturating_duration_since(self.way.end());
        (passed.as_secs_f32() / HIGHLIGHT.as_secs_f32()).min(1.0)
    }

    fn end(&self, spot: &Spot) -> Instant {
        match self.kind {
            Kind::Moved if spot.is_visible() => self.way.end() + HIGHLIGHT,
            _ => self.way.end(),
        }
    }
}

/// A card that the user has moved.
#[derive(Debug, Clone, Copy)]
struct Hint {
    selection: Selection,
    /// The mouse has carried it to its place already.
    is_dropped: bool,
}

#[derive(Debug, Default)]
pub struct Glides {
    /// The last drawing. Nothing if it did not show the board.
    before: RefCell<Option<(Size, Vec<Spot>)>>,
    glides: RefCell<Vec<Glide>>,
    hint: Cell<Option<Hint>>,
}

impl Glides {
    /// Everything is at its place, and the next drawing is not compared with this one.
    pub fn stop(&self) {
        self.before.replace(None);
        self.glides.borrow_mut().clear();
        self.hint.set(None);
    }

    /// The user has moved this card. If two cards change places, only this tells which one it was.
    pub fn moved(&self, selection: Selection, is_dropped: bool) {
        self.hint.set(Some(Hint {
            selection,
            is_dropped,
        }));
    }

    /// Compares the cards with those of the last drawing. `spots` has all of them, column by
    /// column. If they have another order, returns the places that they had.
    pub fn advance(
        &self,
        spots: Vec<Spot>,
        screen: Size,
        held: Option<Selection>,
        has_shades: bool,
        animations: &Animations,
    ) -> Option<Vec<Spot>> {
        let Some(now) = animations.now() else {
            self.stop();
            return None;
        };
        let hint = self.hint.take();
        let before = self.before.replace(Some((screen, spots.clone())));
        let mut glides = self.glides.borrow_mut();
        let Some((_, before)) = before.filter(|(size, _)| *size == screen) else {
            glides.clear();
            return None;
        };
        let order = |spots: &[Spot]| -> Vec<_> {
            let order = spots.iter().map(|spot| (spot.selection, spot.column));
            order.collect()
        };
        let has_changed = order(&before) != order(&spots);
        if has_changed {
            *glides = change(&before, &spots, &glides, hint, now);
        }
        glides.retain(|glide| {
            let is_shown = glide.kind != Kind::New || has_shades;
            let spot = find(&spots, glide.selection);
            is_shown
                && held != Some(glide.selection)
                && spot.is_some_and(|spot| now < glide.end(spot))
        });
        for glide in glides.iter() {
            if !glide.way.is_over(now) {
                glide.way.request(animations);
            } else if has_shades {
                animations.request(HIGHLIGHT_FRAME);
            } else {
                let end = glide.way.end() + HIGHLIGHT;
                animations.request(end.saturating_duration_since(now));
            }
        }
        has_changed.then_some(before)
    }

    pub fn all(&self) -> Vec<Glide> {
        self.glides.borrow().clone()
    }
}

pub fn find(spots: &[Spot], selection: Selection) -> Option<&Spot> {
    spots.iter().find(|spot| spot.selection == selection)
}

/// What moves after the order has changed.
fn change(
    before: &[Spot],
    spots: &[Spot],
    glides: &[Glide],
    hint: Option<Hint>,
    now: Instant,
) -> Vec<Glide> {
    let moved = moved(before, spots, hint.map(|hint| hint.selection));
    let missing = |all: &[Spot], from: &[Spot]| {
        let missing = all.iter().filter(|s| find(from, s.selection).is_none());
        missing.count()
    };
    if moved.len() + missing(spots, before) + missing(before, spots) > MANY {
        return Vec::new();
    }
    let way = Movement::new(1.0, 0.0, now, DURATION);
    let glide = |spot: &Spot| {
        let selection = spot.selection;
        let Some(old) = find(before, selection) else {
            return spot.is_visible().then_some(Glide {
                selection,
                kind: Kind::New,
                is_across: false,
                offset: (0.0, 0.0),
                way,
            });
        };
        let going = glides.iter().find(|glide| glide.selection == selection);
        let stays = old.column == spot.column;
        let is_across = !stays || going.is_some_and(|one| one.is_across && one.is_moving(now));
        if stays && old.line == spot.line && (!is_across || old.at == spot.at) {
            return going.copied();
        }
        if stays && hint.is_some_and(|hint| hint.is_dropped && hint.selection == selection) {
            return None;
        }
        let (mut x, mut y) = going.map_or(old.base(is_across), |going| going.place(old, now));
        if !is_across {
            // The whole column can have another place now, which is no movement of its cards.
            x += i32::from(spot.inner.x) - i32::from(old.inner.x);
            y += i32::from(spot.inner.y) - i32::from(old.inner.y);
        }
        let to = spot.base(is_across);
        let is_seen = if is_across {
            going.is_some() || old.is_visible() || spot.is_visible()
        } else {
            // It can also pass by.
            let (top, height) = (i32::from(spot.inner.y), i32::from(spot.height));
            spot.line.is_some()
                && old.line.is_some()
                && y.min(to.1) < i32::from(spot.inner.bottom())
                && y.max(to.1) + height > top
        };
        let was_moved = going.is_some_and(|going| going.kind == Kind::Moved);
        is_seen.then_some(Glide {
            selection,
            kind: match was_moved || moved.contains(&selection) {
                true => Kind::Moved,
                false => Kind::Displaced,
            },
            is_across,
            offset: ((x - to.0) as f32, (y - to.1) as f32),
            way,
        })
    };
    spots.iter().filter_map(glide).collect()
}

/// The cards that have changed their column or their place among the others. The rest only closes
/// gaps and makes room.
fn moved(before: &[Spot], spots: &[Spot], hint: Option<Selection>) -> Vec<Selection> {
    let mut moved = Vec::new();
    for column in Column::ALL {
        let mut stayed = Vec::new();
        for spot in spots.iter().filter(|spot| spot.column == column) {
            let index = before.iter().position(|s| s.selection == spot.selection);
            match index {
                Some(index) if before[index].column != column || hint == Some(spot.selection) => {
                    moved.push(spot.selection);
                }
                Some(index) => stayed.push((index, spot.selection)),
                None => {}
            }
        }
        let indexes: Vec<_> = stayed.iter().map(|(index, _)| *index).collect();
        let kept = longest_rising(&indexes);
        let others = (0..)
            .zip(&stayed)
            .filter(|(place, _)| !kept.contains(place));
        moved.extend(others.map(|(_, (_, selection))| *selection));
    }
    moved
}

/// The places of the longest part of a list, not necessarily without gaps, that has its order.
fn longest_rising(list: &[usize]) -> Vec<usize> {
    // The place of the lowest end of all rising parts of each length, and what comes before each.
    let mut ends: Vec<usize> = Vec::new();
    let mut previous = Vec::new();
    for (place, value) in list.iter().enumerate() {
        let length = ends.partition_point(|end| list[*end] < *value);
        previous.push(length.checked_sub(1).map(|length| ends[length]));
        if length == ends.len() {
            ends.push(place);
        } else {
            ends[length] = place;
        }
    }
    let last = ends.last().copied();
    std::iter::successors(last, |place| previous[*place]).collect()
}
