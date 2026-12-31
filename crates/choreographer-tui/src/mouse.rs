//! What the mouse can reach. Drawing records it, so that a click always means what is visible.

use crate::app::finding::Goal;
use crate::app::finished::Section;
use crate::app::related;
use crate::app::scrollbars::{Scrollbars, Scrolled};
use crate::app::usage::Spot;
use crate::app::{Selection, View};
use crate::board::Column;
use crate::choice::Spot as Answer;
use crate::panes::Pane;
use crate::rows::Row as ItemRow;
use crate::theme::{self, Color};
use choreographer_core::activity::EntryId;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::ProposalId;
use choreographer_core::idea::IdeaId;
use choreographer_core::question::QuestionId;
use choreographer_core::settled::SettledId;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};
use std::time::{Duration, Instant};

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The same as a key outside of a text box.
    Key(KeyEvent),
    /// A key for the text box in which the user writes.
    Typed(KeyEvent),
    Pane(Pane),
    /// Something else in the middle pane.
    View(View),
    /// Shows a proposal that waits.
    Proposal(ProposalId),
    /// Shows a question of the planner that waits, with the list to answer it.
    Question(QuestionId),
    /// Shows an idea with the list to answer this question, or else its current one.
    IdeaQuestion(IdeaId, Option<QuestionId>),
    /// Shows an idea at its draft.
    IdeaDraft(IdeaId),
    /// Goes to work that needs a decision, and asks for it.
    Decide(AssignmentId),
    /// Selects a task or work, or opens it if it is selected already.
    Select(Selection),
    /// Opens or closes the finished tasks in a part of the list.
    Finished(Section),
    /// Shows a task or work, from anywhere.
    Show(Selection),
    /// Goes to a result of the search.
    Found(Goal),
    /// Opens a column of the board.
    Column(Column),
    /// Shows the conversation of an idea.
    Idea(Option<IdeaId>),
    /// Something in the view of the tokens that were used.
    Usage(Spot),
    /// Shows the items that did not fit into a row at the top.
    More(ItemRow),
    /// Goes to a task that belongs to the shown one, or shows more of them.
    Related(related::Row),
    /// Moves to a row of the review, or comments on it if the cursor is already there.
    Row(usize),
    /// Opens or closes a block of the output.
    Fold(EntryId),
    /// Moves the border of a side pane, as long as the button is pressed.
    Border(Pane),
    /// Hides or shows a side pane.
    Toggle(Pane),
    /// Scrolls, as long as the button is pressed.
    Scrollbar(Scrolled),
    /// Goes to the first new message of the conversation, or to its end.
    Newest,
    /// Chooses an answer in the list.
    Choice(Answer),
    /// Chooses the model in this row of the list for a task.
    Model(usize),
    /// Keeps the color theme in this row of the list.
    Theme(usize),
    /// Goes to this row of what connected agents may do.
    Permission(usize),
    /// Confirms or revokes what is in this row.
    ChangePermission(usize),
    /// Opens the list of what connected agents decided.
    Decisions,
    /// Chooses this one in the list.
    Decision(SettledId),
    /// Goes to the file or function in this row of the list.
    File(usize),
    /// Removes this image from the message that the user writes.
    Image(usize),
    /// Rejects the finished work that is shown. The key `x` can also remove a selected image.
    Reject,
    /// Opens this image of the message in the program of the system.
    Preview(usize),
    /// Reads on in the notices, or asks whether their commands are allowed.
    Trust,
}

/// What the wheel moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Pane(Pane),
    /// The part of the middle pane with the graph.
    Graph,
    /// A column of the board.
    Column(Column),
    /// The view of the tokens that were used.
    Usage,
    /// The conversation about an idea, and the list of all ideas.
    Idea,
    Ideas,
    /// The questions, decisions and draft of an idea, or the list to answer one.
    Settled,
    Help,
    /// The text box in which the user writes.
    Form,
    /// The unsent message to the planner, while the user does something else.
    Draft,
    /// The list in which the user answers: the question, and the options below it.
    Question,
    Options,
    /// Problems of the project, and commands that the user has to allow.
    Notice,
    /// The search, and the field in it.
    Find,
    FindText,
    /// The list of what waits for the main branch.
    Ready,
    /// The list of the color themes.
    Themes,
    /// The window about connected agents, and the chosen one of their decisions in it.
    Permissions,
    Decision,
    /// The list of the changed files.
    Files,
}

/// A button that must not react to a click that was meant for what was there before.
#[derive(Debug)]
struct Fresh {
    area: Rect,
    target: Target,
    /// The same key can decide about something else.
    about: String,
    since: Instant,
}

#[derive(Debug, Default)]
pub struct Hits {
    /// Nothing is where a pane slides, because a click there does nothing.
    targets: Vec<(Rect, Option<Target>)>,
    areas: Vec<(Rect, Option<Area>)>,
    /// The buttons of decisions, also those of the drawing before.
    decisions: Vec<Fresh>,
    decisions_before: Vec<Fresh>,
    /// All cells of links with their marks and texts, row by row.
    links: Vec<(Position, Color, String)>,
    /// Where the parts of a pane that slides begin.
    sheet: (usize, usize),
    /// What a pane shows that slides in. Keys can be about it already.
    arriving: Vec<Target>,
    /// The drawing before.
    last: Seen,
    /// What the user saw before panes began to slide, and how long this matters.
    unmoved: Option<(Seen, Instant)>,
    /// Where cards of the board were before others took their places, and how long this matters.
    rearranged: Vec<(Rect, Selection, Instant)>,
    pub scrollbars: Scrollbars,
}

/// What was where in an earlier drawing.
#[derive(Debug, Default)]
struct Seen {
    targets: Vec<(Rect, Option<Target>)>,
    areas: Vec<(Rect, Option<Area>)>,
    links: Vec<(Position, Color, String)>,
}

impl Hits {
    pub fn clear(&mut self) {
        std::mem::swap(&mut self.targets, &mut self.last.targets);
        std::mem::swap(&mut self.areas, &mut self.last.areas);
        std::mem::swap(&mut self.links, &mut self.last.links);
        self.targets.clear();
        self.areas.clear();
        self.links.clear();
        self.scrollbars.clear();
        self.arriving.clear();
        self.decisions_before = std::mem::take(&mut self.decisions);
    }

    pub fn add(&mut self, area: Rect, target: Target) {
        self.targets.push((area, Some(target)));
    }

    /// Adds a button that decides about something.
    pub fn add_decision(&mut self, area: Rect, target: Target, about: &str) {
        let mut before = self.decisions_before.iter();
        let same =
            before.find(|one| (one.area, one.target) == (area, target) && one.about == about);
        self.decisions.push(Fresh {
            area,
            target,
            about: about.into(),
            since: same.map_or_else(Instant::now, |one| one.since),
        });
        self.add(area, target);
    }

    /// Whether a button that decides about something has appeared here a moment ago.
    pub fn is_new(&self, position: Position, moment: Duration) -> bool {
        let mut here = self.decisions.iter();
        here.any(|one| one.area.contains(position) && one.since.elapsed() < moment)
    }

    pub fn add_area(&mut self, place: Rect, area: Area) {
        self.areas.push((place, Some(area)));
    }

    /// What is added from now on belongs to a pane that slides.
    pub fn start_sheet(&mut self) {
        self.sheet = (self.targets.len(), self.areas.len());
    }

    /// The pane is drawn, but not at the place where it will be visible.
    pub fn end_sheet(&mut self, arrives: bool) {
        let (targets, areas) = self.sheet;
        let targets = self.targets.drain(targets..);
        let arriving = targets.filter_map(|(_, target)| target.filter(|_| arrives));
        self.arriving.extend(arriving);
        self.areas.truncate(areas);
    }

    /// Hides everything below from the mouse.
    pub fn cover(&mut self, area: Rect) {
        self.targets.push((area, None));
        self.areas.push((area, None));
    }

    /// Hides everything from the mouse. What decides about something is new when it is back.
    pub fn cover_all(&mut self, screen: Rect) {
        self.cover(screen);
        self.decisions.clear();
    }

    /// Panes slide, and what they change is new to the user until the given time.
    pub fn slide(&mut self, now: Instant, until: Instant) {
        self.unmoved = match self.unmoved.take() {
            Some((seen, before)) if now < before => Some((seen, until.max(before))),
            _ => Some((std::mem::take(&mut self.last), until)),
        };
    }

    /// Cards of the board have got other places, and until the given time, the user can still aim
    /// at the ones before.
    pub fn rearrange(
        &mut self,
        before: impl Iterator<Item = (Rect, Selection)>,
        now: Instant,
        until: Instant,
    ) {
        self.rearranged.retain(|(.., until)| now < *until);
        let before = before.filter(|(area, _)| !area.is_empty());
        self.rearranged
            .extend(before.map(|(area, selection)| (area, selection, until)));
    }

    /// The board is not visible any more.
    pub fn forget_cards(&mut self) {
        self.rearranged.clear();
    }

    /// Whether another card was here a moment ago.
    fn had_other_card(&self, position: Position, target: Target, now: Instant) -> bool {
        let Target::Select(selection) = target else {
            return false;
        };
        let mut before = self.rearranged.iter();
        before
            .any(|(area, one, until)| now < *until && *one != selection && area.contains(position))
    }

    /// Whether a click here would hit something that moves, or something that a sliding pane or a
    /// card has just brought here or uncovered. The user cannot have aimed at it.
    pub fn has_slid(&self, position: Position, now: Option<Instant>) -> bool {
        let target = topmost(&self.targets, position);
        if target == Some(None) {
            return true;
        }
        if let (Some(Some(target)), Some(now)) = (target, now)
            && self.had_other_card(position, target, now)
        {
            return true;
        }
        let Some((before, _)) = self
            .unmoved
            .as_ref()
            .filter(|one| now.is_some_and(|now| now < one.1))
        else {
            return false;
        };
        let mark = |links: &[(Position, Color, String)]| {
            let link = links.iter().find(|link| link.0 == position);
            link.map(|link| link.1)
        };
        let is_same = target == topmost(&before.targets, position)
            && mark(&self.links) == mark(&before.links)
            // A button is the same one wherever it belongs to.
            && (target.is_some()
                || topmost(&self.areas, position) == topmost(&before.areas, position));
        !is_same
    }

    /// Records all links that are visible now.
    pub fn add_links(&mut self, buffer: &Buffer) {
        self.links.clear();
        for (position, cell) in buffer.area.positions().zip(&buffer.content) {
            let mark = cell.underline_color;
            if theme::link_number(mark).is_some() {
                self.links.push((position, mark, cell.symbol().into()));
            }
        }
    }

    /// The mark of the link at a position, and as much of its text as can be read there.
    pub fn link(&self, position: Position) -> Option<(Color, String)> {
        let (mark, cells) = self.link_at(position)?;
        Some((mark, cells.map(|(_, _, text)| text.as_str()).collect()))
    }

    /// The cells of the link at a position.
    pub fn link_cells(&self, position: Position) -> Vec<Rect> {
        let cells = self.link_at(position).into_iter().flat_map(|link| link.1);
        cells
            .map(|cell| Rect::from((cell.0, (1, 1).into())))
            .collect()
    }

    fn link_at(
        &self,
        position: Position,
    ) -> Option<(Color, impl Iterator<Item = &(Position, Color, String)>)> {
        let mark = self.links.iter().find(|link| link.0 == position)?.1;
        let cells = || self.links.iter().filter(|link| link.1 == mark);
        // The same text can be on the screen twice. The rows of one link follow each other.
        let has_row = |row: u16| cells().any(|(cell, _, _)| cell.y == row);
        let (mut first, mut last) = (position.y, position.y);
        while first > 0 && has_row(first - 1) {
            first -= 1;
        }
        while has_row(last + 1) {
            last += 1;
        }
        let cells = self
            .links
            .iter()
            .filter(move |link| link.1 == mark && (first..=last).contains(&link.0.y));
        Some((mark, cells))
    }

    pub fn target(&self, position: Position) -> Option<Target> {
        topmost(&self.targets, position).flatten()
    }

    /// Whether the last drawing showed something that does this.
    pub fn shows(&self, target: Target) -> bool {
        let mut targets = self.targets.iter();
        targets.any(|(_, shown)| *shown == Some(target)) || self.arriving.contains(&target)
    }

    /// All of what is at a position: the lines below each other that do the same.
    pub fn region(&self, position: Position, target: Target) -> Vec<Rect> {
        let same = self.targets.iter().filter(|(_, one)| *one == Some(target));
        let same = same.map(|(area, _)| *area);
        if let Target::Border(_) = target {
            // The free cells next to it belong to it, too, but not to what it looks like.
            return same.take(1).collect();
        }
        let same: Vec<_> = same.collect();
        let Some(here) = same.iter().rev().find(|area| area.contains(position)) else {
            return Vec::new();
        };
        let mut region = vec![*here];
        let (mut top, mut bottom) = (here.y, here.bottom());
        let is_beside = |area: &&Rect| (area.x, area.width) == (here.x, here.width);
        while let Some(next) = same
            .iter()
            .filter(is_beside)
            .find(|area| area.bottom() == top || area.y == bottom)
        {
            region.push(*next);
            (top, bottom) = (top.min(next.y), bottom.max(next.bottom()));
        }
        region
    }

    /// The first cell of every link that is in such an area, from the top to the bottom.
    pub fn links(&self, is_inside: impl Fn(Option<Area>) -> bool) -> Vec<(Position, Color)> {
        let mut links: Vec<(Position, Color)> = Vec::new();
        for (position, mark, _) in &self.links {
            let is_known = links.iter().any(|(_, known)| known == mark);
            if !is_known && is_inside(self.area(*position)) {
                links.push((*position, *mark));
            }
        }
        links
    }

    /// Where the link with this mark is.
    pub fn marked(&self, mark: Color) -> impl Iterator<Item = Position> {
        let cells = self.links.iter().filter(move |link| link.1 == mark);
        cells.map(|link| link.0)
    }

    pub fn area(&self, position: Position) -> Option<Area> {
        topmost(&self.areas, position).flatten()
    }
}

/// What was drawn last is on top.
fn topmost<T: Copy>(areas: &[(Rect, T)], position: Position) -> Option<T> {
    let mut areas = areas.iter().rev();
    let found = areas.find(|(area, _)| area.contains(position));
    found.map(|(_, value)| *value)
}
