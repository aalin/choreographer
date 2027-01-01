//! What is below the mouse pointer, and whether a click there would do something. Moving the mouse
//! is no activity of the user: it changes nothing but this.

use super::{App, View};
use crate::board::Cards;
use crate::choice::Spot;
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::pointer::Shape;
use ratatui::crossterm::event::{KeyCode, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use std::cell::RefCell;
use std::time::Duration;

/// What the pointer is on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Under {
    /// What is highlighted. Nothing for a text box.
    pub cells: Vec<Rect>,
    /// Something can cover a part of the cells. Nothing if this is a link.
    pub target: Option<Target>,
    pub shape: Shape,
    /// It has just appeared and reacts in a moment.
    is_new: bool,
}

#[derive(Debug, Default)]
pub struct Pointer {
    /// Nothing if the pointer is outside.
    position: Option<Position>,
    /// The user has pressed a key since, so nothing is highlighted.
    rests: bool,
    is_dragging: bool,
    /// What the last drawing showed.
    drawn: RefCell<Under>,
}

impl Pointer {
    pub fn shape(&self) -> Shape {
        self.drawn.borrow().shape
    }

    /// Where the mouse is, also after a key.
    pub fn position(&self) -> Option<Position> {
        self.position
    }

    pub fn leave(&mut self) {
        self.position = None;
    }

    pub(super) fn rest(&mut self) {
        self.rests = true;
    }

    pub(super) fn follow(&mut self, mouse: &MouseEvent) {
        self.position = Some(Position::new(mouse.column, mouse.row));
        self.rests = false;
        self.is_dragging = matches!(mouse.kind, MouseEventKind::Drag(_));
    }
}

impl App {
    /// The mouse has moved without a button. Returns whether the screen looks different now.
    pub fn point(&mut self, position: Position) -> bool {
        self.pointer.position = Some(position);
        self.pointer.rests = false;
        self.pointer.is_dragging = false;
        self.under() != *self.pointer.drawn.borrow() || self.dims_other_pane()
    }

    /// What has to be drawn at the pointer. Call it when everything else is drawn.
    pub fn draw_under(&self) -> Under {
        let under = self.under();
        self.pointer.drawn.replace(under.clone());
        under
    }

    /// How long until something at the pointer reacts that has just appeared.
    pub(super) fn pointer_idle(&self) -> Option<Duration> {
        self.pointer.drawn.borrow().is_new.then_some(self.caution)
    }

    fn under(&self) -> Under {
        let only = |shape| Under {
            shape,
            ..Under::default()
        };
        let Some(position) = self.pointer.position.filter(|_| !self.pointer.rests) else {
            return Under::default();
        };
        if self.dragging.held().is_some() {
            return only(Shape::Grabbing);
        }
        if self.pointer.is_dragging {
            // The shape stays while the mouse holds something.
            return only(match self.pointer.shape() {
                Shape::Grabbing => Shape::Default,
                shape => shape,
            });
        }
        let hits = self.hits.borrow();
        let target = hits.target(position);
        if hits.is_new(position, self.caution) || hits.has_slid(position, self.animations.now()) {
            return Under {
                is_new: target.is_some(),
                ..Under::default()
            };
        }
        let area = hits.area(position);
        let is_free = self.confirming.is_none();
        let writes = matches!(area, Some(Area::Form | Area::Draft | Area::FindText));
        if writes && target.is_none() && is_free {
            return only(Shape::Text);
        }
        let has_links =
            is_free && self.find.is_none() && self.ready.is_none() && !self.help.is_open();
        if has_links && self.marked_at(position).is_some() {
            return Under {
                cells: hits.link_cells(position),
                ..only(Shape::Hand)
            };
        }
        let Some(target) = target.filter(|target| self.reacts(*target)) else {
            return Under::default();
        };
        Under {
            cells: hits.region(position, target),
            target: Some(target),
            shape: match target {
                Target::Border(_) => Shape::Resize,
                Target::Scrollbar(_)
                | Target::Row(_)
                | Target::Select(_)
                | Target::Finished(_)
                | Target::Related(_)
                | Target::Fold(_)
                | Target::Found(_)
                | Target::File(_)
                | Target::Permission(_)
                | Target::Decision(_)
                | Target::Theme(_) => Shape::Default,
                _ => Shape::Hand,
            },
            is_new: false,
        }
    }

    /// Whether a click on this changes something.
    fn reacts(&self, target: Target) -> bool {
        if self.confirming.is_some() {
            // A click on anything else means no.
            return match target {
                Target::Key(key) => matches!(key.code, KeyCode::Char('y' | 'n')),
                Target::Border(_) => true,
                _ => false,
            };
        }
        let has_focus = |pane| self.panes.is_visible(pane) && self.panes.focused() == pane;
        match target {
            Target::Pane(pane) => self.covers_panes() || self.form.is_some() || !has_focus(pane),
            Target::View(view) => self.view() != view || !has_focus(Pane::Details),
            Target::Column(column) => {
                self.board.current(&Cards::of(self.known()), self.selection) != column
            }
            Target::Idea(id) => {
                self.ideas.chosen_id() != id || !self.ideas.shows_talk() || self.form.is_some()
            }
            Target::Usage(spot) => self.spot_reacts(spot),
            Target::Proposal(id) => {
                let is_shown = self.shown_proposal().is_some_and(|one| one.id == id);
                !(is_shown && self.view() == View::Changes && has_focus(Pane::Details))
            }
            Target::Row(row) => {
                // Only a review can be commented on.
                self.view() == View::Review
                    || self
                        .so_far
                        .shown()
                        .is_none_or(|shown| shown.reviewing.cursor != row)
            }
            Target::Choice(spot) => self.choosing().is_some_and(|kept| {
                let choice = &kept.choice;
                let current = choice.position().unwrap_or(choice.topics().len());
                let is_here = spot == Spot::Place(current) && self.form.is_none();
                kept.over.is_none() && !is_here
            }),
            _ => true,
        }
    }
}
