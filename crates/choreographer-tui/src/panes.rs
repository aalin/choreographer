//! Which panes are visible, how wide they are, and which one has the focus.

use crate::layout::{PaneLayout, Share};
use std::cell::Cell;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Tasks,
    Details,
    Planner,
}

impl Pane {
    pub const ALL: [Self; 3] = [Self::Tasks, Self::Details, Self::Planner];

    /// The key that focuses it.
    pub fn number(self) -> usize {
        self as usize + 1
    }
}

/// How many panes fit next to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    One,
    /// The tasks, and the details or the conversation.
    Two,
    Three,
}

impl Columns {
    pub fn of(width: u16) -> Self {
        match width {
            0..60 => Self::One,
            60..120 => Self::Two,
            _ => Self::Three,
        }
    }
}

/// The columns between two panes.
pub const GAP: u16 = 1;

/// The tasks do not get narrower than this: their title, the button that hides them and the one
/// for the board fit exactly.
const LEAST_TASKS: u16 = 25;
/// The conversation does not get narrower than this. The title of an unsent message fits with its
/// button.
const LEAST_PLANNER: u16 = 34;

/// What is left for the pane in the middle, at least.
fn least_middle(columns: Columns) -> u16 {
    match columns {
        // Both tabs fit, and at 60 columns there is still something to choose.
        Columns::One | Columns::Two => 30,
        // Two tabs, a button for hidden tasks and the one for the board fit, and code of a review
        // can still be read.
        Columns::Three => 40,
    }
}

/// How many columns a key adds or removes.
const STEP: u16 = 2;
/// Two clicks within this time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// The normal widths of the tasks and of the conversation. With three panes, all of them grow with
/// the terminal. The middle gets the rest.
fn side_widths(columns: Columns, width: u16) -> (u16, u16) {
    /// The middle does not get narrower than this.
    const DETAILS: u16 = 50;
    let percent = |part: u16| (u32::from(width) * u32::from(part) / 100) as u16;
    match columns {
        Columns::One => (0, 0),
        Columns::Two => (percent(35).clamp(LEAST_TASKS, 30), 0),
        Columns::Three => {
            let planner = percent(32).clamp(38, 90);
            let rest = width.saturating_sub(planner + 2 * GAP + DETAILS);
            (percent(26).min(rest).clamp(30, 60), planner)
        }
    }
}

/// A place on the screen: the pane that it shows, and the ones that can be reached from there.
#[derive(Debug, PartialEq, Eq)]
pub struct Place {
    pub shown: Pane,
    pub tabs: Vec<Pane>,
}

/// The button of the mouse was pressed on the border of a side pane.
#[derive(Debug, Clone, Copy)]
struct Grab {
    pane: Pane,
    /// How far the mouse was to the right of the border.
    offset: i32,
    /// A double click ends with a pressed button, too, but must not move anything.
    moves: bool,
}

/// The pane with the focus is always visible.
#[derive(Debug)]
pub struct Panes {
    focused: Pane,
    /// What two columns show next to the tasks.
    beside: Pane,
    /// What the user has changed. It stays when the terminal is too small for it.
    layout: PaneLayout,
    /// Whether the tasks and the conversation make room for a review or the graph. Nothing of this
    /// is kept, and it says nothing about what the user has hidden.
    away: [bool; 2],
    grab: Option<Grab>,
    /// The last click on a border.
    clicked: Option<(Pane, Instant)>,
    /// Set by drawing, because only it knows the size of the terminal.
    pub columns: Cell<Columns>,
    width: Cell<u16>,
    /// Whether the tasks and the conversation slide in or out. Until they have arrived, the others
    /// are laid out without them. Set by drawing.
    pub moving: Cell<[bool; 2]>,
    /// The next drawing shows the panes at once, without any movement.
    pub has_jumped: Cell<bool>,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            focused: Pane::Tasks,
            beside: Pane::Details,
            layout: PaneLayout::default(),
            away: [false; 2],
            grab: None,
            clicked: None,
            columns: Cell::new(Columns::Three),
            width: Cell::new(0),
            moving: Cell::new([false; 2]),
            has_jumped: Cell::new(false),
        }
    }
}

impl Panes {
    pub fn focused(&self) -> Pane {
        self.focused
    }

    pub fn is_visible(&self, pane: Pane) -> bool {
        let [tasks_away, planner_away] = self.away;
        match (self.columns.get(), pane) {
            (Columns::One, _) => self.focused == pane,
            // The focus can be there since the terminal was smaller.
            (_, Pane::Tasks) => !self.layout.tasks_hidden && !tasks_away || self.focused == pane,
            (Columns::Two, _) => self.beside == pane,
            (Columns::Three, Pane::Details) => true,
            (Columns::Three, Pane::Planner) => {
                !self.layout.planner_hidden && !planner_away || self.focused == pane
            }
        }
    }

    pub fn focus(&mut self, pane: Pane) {
        self.focused = pane;
        if pane != Pane::Tasks {
            self.beside = pane;
        }
        // A pane without a place of its own says nothing about what the user wants in a larger
        // terminal.
        match (self.columns.get(), pane) {
            (Columns::Two | Columns::Three, Pane::Tasks) => {
                self.layout.tasks_hidden = false;
                self.away[0] = false;
            }
            (Columns::Three, Pane::Planner) => {
                self.layout.planner_hidden = false;
                self.away[1] = false;
            }
            _ => {}
        }
    }

    /// Makes a pane visible. The focus only moves if it has to.
    pub fn show(&mut self, pane: Pane) {
        if self.is_visible(pane) {
            return;
        }
        let focused = self.focused;
        self.focus(pane);
        self.focus(focused);
        if !self.is_visible(pane) {
            self.focus(pane);
        }
    }

    /// Hides or shows a pane at the side.
    pub fn toggle(&mut self, pane: Pane) {
        if !self.is_visible(pane) {
            return self.show(pane);
        }
        match (self.columns.get(), pane) {
            (Columns::One, _) => return self.focus(Pane::Details),
            (Columns::Two, Pane::Planner) => self.beside = Pane::Details,
            (_, Pane::Tasks) => self.layout.tasks_hidden = true,
            (Columns::Three, Pane::Planner) => {
                self.layout.planner_hidden = true;
                self.beside = Pane::Details;
            }
            (_, Pane::Details) => return,
        }
        if self.focused == pane {
            let is_two = self.columns.get() == Columns::Two;
            self.focus(if is_two { self.beside } else { Pane::Details });
        }
    }

    /// Gives the middle the whole width for a while.
    pub fn make_room(&mut self) {
        self.focus(Pane::Details);
        self.away = [true; 2];
    }

    /// Brings back what has made room. What the user has hidden stays hidden.
    pub fn end_room(&mut self) {
        self.away = [false; 2];
    }

    /// Whether the middle has the whole width, for whatever reason.
    pub fn is_middle_alone(&self) -> bool {
        self.is_visible(Pane::Details)
            && !self.is_visible(Pane::Tasks)
            && !self.is_visible(Pane::Planner)
    }

    /// Whether [`Self::end_room`] would show another pane.
    pub fn can_end_room(&self) -> bool {
        let [tasks, planner] = self.away;
        match self.columns.get() {
            Columns::One => false,
            Columns::Two => tasks && !self.layout.tasks_hidden,
            Columns::Three => {
                tasks && !self.layout.tasks_hidden || planner && !self.layout.planner_hidden
            }
        }
    }

    /// Focuses the next pane, or the previous one. Panes that the user has hidden are left out.
    pub fn next(&mut self, forward: bool) {
        let is_hidden = |pane| match self.columns.get() {
            Columns::One => false,
            _ if pane == self.focused => false,
            Columns::Two => pane == Pane::Tasks && self.layout.tasks_hidden,
            Columns::Three => match pane {
                Pane::Tasks => self.layout.tasks_hidden,
                Pane::Details => false,
                Pane::Planner => self.layout.planner_hidden,
            },
        };
        let step = if forward { 1 } else { Pane::ALL.len() - 1 };
        let next = |pane| Pane::ALL[(pane as usize + step) % Pane::ALL.len()];
        let mut pane = next(self.focused);
        while is_hidden(pane) {
            pane = next(pane);
        }
        self.focus(pane);
    }

    /// Whether a pane slides in or out.
    pub fn is_moving(&self, pane: Pane) -> bool {
        let [tasks, planner] = self.moving.get();
        match pane {
            Pane::Tasks => tasks,
            Pane::Details => false,
            Pane::Planner => planner,
        }
    }

    /// Whether a pane is visible and does not slide.
    pub fn is_settled(&self, pane: Pane) -> bool {
        self.is_visible(pane) && !self.is_moving(pane)
    }

    /// The visible panes from left to right. A hidden one is a tab of the pane in the middle, and
    /// so is one that slides.
    pub fn places(&self) -> Vec<Place> {
        let columns = self.columns.get();
        let has_place = |pane| {
            columns != Columns::One
                && self.is_settled(pane)
                && (columns == Columns::Three || pane == Pane::Tasks)
        };
        let place = |shown| Place {
            shown,
            tabs: vec![shown],
        };
        let mut places = Vec::new();
        if has_place(Pane::Tasks) {
            places.push(place(Pane::Tasks));
        }
        let shown = match columns {
            Columns::One => self.focused,
            Columns::Two => self.beside,
            Columns::Three => Pane::Details,
        };
        let is_tab = |pane: &Pane| *pane == shown || !has_place(*pane);
        places.push(Place {
            shown,
            tabs: Pane::ALL.into_iter().filter(is_tab).collect(),
        });
        if has_place(Pane::Planner) {
            places.push(place(Pane::Planner));
        }
        places
    }

    pub fn layout(&self) -> PaneLayout {
        self.layout
    }

    /// Continues with an earlier layout.
    pub fn restore(&mut self, layout: PaneLayout) {
        self.layout = layout;
        self.has_jumped.set(true);
        let is_hidden = match self.focused {
            Pane::Tasks => layout.tasks_hidden,
            Pane::Details => false,
            Pane::Planner => layout.planner_hidden,
        };
        if is_hidden {
            self.focus(Pane::Details);
        }
    }

    /// The widths of the tasks and of the conversation in a terminal of this width, or 0 for what
    /// has no place of its own. The middle gets the rest.
    pub fn widths(&self, width: u16) -> (u16, u16) {
        self.width.set(width);
        self.fitting()
    }

    /// The same widths, but as if the panes that slide were hidden.
    pub fn settled_widths(&self) -> (u16, u16) {
        self.fit(self.wanted_of(|pane| self.is_settled(pane)))
    }

    /// What the user wants, even if there is no room for it.
    fn wanted(&self) -> (u16, u16) {
        self.wanted_of(|pane| self.is_visible(pane))
    }

    fn wanted_of(&self, has_place: impl Fn(Pane) -> bool) -> (u16, u16) {
        let (columns, width) = (self.columns.get(), self.width.get());
        let (tasks, planner) = side_widths(columns, width);
        let share = |share: Option<Share>, normal| share.map_or(normal, |share| share.at(width));
        let tasks = match columns {
            Columns::One => return (0, 0),
            Columns::Two => share(self.layout.tasks_of_two, tasks),
            Columns::Three => share(self.layout.tasks, tasks),
        };
        let planner = share(self.layout.planner, planner).max(LEAST_PLANNER);
        let has_planner = columns == Columns::Three && has_place(Pane::Planner);
        (
            if has_place(Pane::Tasks) {
                tasks.max(LEAST_TASKS)
            } else {
                0
            },
            if has_planner { planner } else { 0 },
        )
    }

    fn fitting(&self) -> (u16, u16) {
        self.fit(self.wanted())
    }

    /// Takes away what the middle needs, from both sides by what they have to spare.
    fn fit(&self, (tasks, planner): (u16, u16)) -> (u16, u16) {
        let room = self.room(tasks > 0, planner > 0);
        let missing = (u32::from(tasks) + u32::from(planner)).saturating_sub(room.into());
        let spare_tasks = u32::from(tasks.saturating_sub(LEAST_TASKS));
        let spare = spare_tasks + u32::from(planner.saturating_sub(LEAST_PLANNER));
        if missing == 0 || spare == 0 {
            return (tasks, planner);
        }
        let missing = missing.min(spare);
        let from_tasks = missing * spare_tasks / spare;
        let from_planner = missing - from_tasks;
        (tasks - from_tasks as u16, planner - from_planner as u16)
    }

    /// What both sides can have together.
    fn room(&self, has_tasks: bool, has_planner: bool) -> u16 {
        let gaps = GAP * (u16::from(has_tasks) + u16::from(has_planner));
        let middle = least_middle(self.columns.get());
        self.width.get().saturating_sub(gaps + middle)
    }

    /// Changes the width of a side pane as far as possible. The other one stays as it is. Returns
    /// whether something has changed.
    fn resize(&mut self, pane: Pane, size: u16) -> bool {
        let (tasks, planner) = self.fitting();
        let (shown, other, least) = match pane {
            Pane::Tasks => (tasks, planner, LEAST_TASKS),
            Pane::Details => return false,
            Pane::Planner => (planner, tasks, LEAST_PLANNER),
        };
        let most = self.room(tasks > 0, planner > 0).saturating_sub(other);
        if shown == 0 || most < least {
            return false;
        }
        let size = size.clamp(least, most);
        if size == shown {
            return false;
        }
        // Otherwise the other one would take the room that this one leaves.
        let wanted = self.wanted();
        if pane != Pane::Tasks && wanted.0 != tasks {
            self.store(Pane::Tasks, tasks);
        }
        if pane != Pane::Planner && wanted.1 != planner {
            self.store(Pane::Planner, planner);
        }
        self.store(pane, size);
        true
    }

    fn store(&mut self, pane: Pane, columns: u16) {
        let of = self.width.get();
        *self.share(pane) = Some(Share { columns, of });
    }

    /// Where the width of a side pane is kept. Two columns have their own, because a third one
    /// changes what is a good width.
    fn share(&mut self, pane: Pane) -> &mut Option<Share> {
        match (pane, self.columns.get()) {
            (Pane::Planner, _) => &mut self.layout.planner,
            (_, Columns::Two) => &mut self.layout.tasks_of_two,
            _ => &mut self.layout.tasks,
        }
    }

    /// Makes the pane with the focus wider or narrower. The middle takes from both sides, or gives
    /// to both. Returns whether something has changed.
    pub fn widen(&mut self, wider: bool) -> bool {
        let step = |size: u16, wider: bool, step: u16| {
            if wider {
                size.saturating_add(step)
            } else {
                size.saturating_sub(step)
            }
        };
        let (tasks, planner) = self.fitting();
        match (self.focused, self.columns.get()) {
            (_, Columns::One) => false,
            (Pane::Tasks, _) => self.resize(Pane::Tasks, step(tasks, wider, STEP)),
            (_, Columns::Two) => self.resize(Pane::Tasks, step(tasks, !wider, STEP)),
            (Pane::Planner, _) => self.resize(Pane::Planner, step(planner, wider, STEP)),
            (Pane::Details, _) => {
                let mut changed = 0;
                // If one side has nothing left, the other one gives everything.
                for pane in [Pane::Tasks, Pane::Planner].repeat(STEP.into()) {
                    let (tasks, planner) = self.fitting();
                    let size = if pane == Pane::Tasks { tasks } else { planner };
                    if changed < STEP && self.resize(pane, step(size, !wider, 1)) {
                        changed += 1;
                    }
                }
                changed > 0
            }
        }
    }

    /// Brings back the normal widths for as many columns as there are now.
    pub fn reset(&mut self) {
        *self.share(Pane::Tasks) = None;
        if self.columns.get() == Columns::Three {
            *self.share(Pane::Planner) = None;
        }
    }

    /// The side pane whose border the user holds.
    pub fn grabbed(&self) -> Option<Pane> {
        self.grab.map(|grab| grab.pane)
    }

    /// The button was pressed on the border of a side pane. The second time in short order brings
    /// back its normal width.
    pub fn grab(&mut self, pane: Pane, x: u16, now: Instant) {
        let clicked = self.clicked.take();
        let is_double = clicked.is_some_and(|(before, at)| {
            before == pane && now.saturating_duration_since(at) < DOUBLE_CLICK
        });
        if is_double {
            *self.share(pane) = None;
        } else {
            self.clicked = Some((pane, now));
        }
        let (tasks, planner) = self.fitting();
        let border = match pane {
            Pane::Planner => self.width.get().saturating_sub(planner + GAP),
            _ => tasks,
        };
        self.grab = Some(Grab {
            pane,
            offset: i32::from(x) - i32::from(border),
            moves: !is_double,
        });
    }

    /// Moves the border that the user holds to the mouse, as far as possible.
    pub fn drag_to(&mut self, x: u16) {
        let Some(grab) = self.grab.filter(|grab| grab.moves) else {
            return;
        };
        let border = i32::from(x) - grab.offset;
        let size = match grab.pane {
            Pane::Planner => i32::from(self.width.get()) - border - i32::from(GAP),
            _ => border,
        };
        let size = size.clamp(0, u16::MAX.into()) as u16;
        if self.resize(grab.pane, size) {
            // This was no click.
            self.clicked = None;
        }
    }

    pub fn release(&mut self) {
        self.grab = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pane::{Details, Planner, Tasks};

    fn panes(columns: Columns) -> Panes {
        let panes = Panes::default();
        panes.columns.set(columns);
        panes
    }

    fn visible(panes: &Panes) -> Vec<Pane> {
        let shown: Vec<_> = panes.places().iter().map(|place| place.shown).collect();
        let visible = Pane::ALL.into_iter().filter(|pane| panes.is_visible(*pane));
        assert_eq!(shown, visible.collect::<Vec<_>>());
        assert!(shown.contains(&panes.focused()), "{panes:?}");
        shown
    }

    #[test]
    fn the_width_decides_how_many_panes_fit() {
        let columns = [200, 120, 119, 60, 59, 0].map(Columns::of);
        use Columns::{One, Three, Two};
        assert_eq!(columns, [Three, Three, Two, Two, One, One]);
    }

    #[test]
    fn the_sides_grow_with_the_terminal() {
        let widths = [120, 160, 200, 300].map(|width| {
            let (tasks, planner) = side_widths(Columns::Three, width);
            (tasks, width - tasks - planner - 2 * GAP, planner)
        });
        assert_eq!(
            widths,
            [(30, 50, 38), (41, 66, 51), (52, 82, 64), (60, 148, 90)]
        );
        for width in 120..400 {
            let (tasks, planner) = side_widths(Columns::Three, width);
            assert!(width - tasks - planner - 2 * GAP >= 50, "{width}");
        }
        assert_eq!(side_widths(Columns::Two, 80).0, 28);
    }

    #[test]
    fn both_sides_can_be_hidden_and_get_the_focus_back() {
        let mut panes = panes(Columns::Three);
        assert_eq!(visible(&panes), [Tasks, Details, Planner]);
        panes.toggle(Tasks);
        assert_eq!(
            (visible(&panes), panes.focused()),
            (vec![Details, Planner], Details)
        );
        panes.toggle(Planner);
        assert_eq!(visible(&panes), [Details]);
        assert_eq!(panes.places()[0].tabs, Pane::ALL, "they are still tabs");
        panes.next(true);
        assert_eq!(visible(&panes), [Details]);
        panes.toggle(Tasks);
        assert_eq!(
            (visible(&panes), panes.focused()),
            (vec![Tasks, Details], Details)
        );
        panes.focus(Planner);
        assert_eq!(visible(&panes), [Tasks, Details, Planner]);
    }

    #[test]
    fn two_columns_show_the_conversation_in_place_of_the_details() {
        let mut panes = panes(Columns::Two);
        panes.toggle(Planner);
        assert_eq!(
            (visible(&panes), panes.focused()),
            (vec![Tasks, Planner], Tasks)
        );
        panes.show(Details);
        assert_eq!(
            (visible(&panes), panes.focused()),
            (vec![Tasks, Details], Tasks)
        );
        panes.focus(Planner);
        panes.toggle(Tasks);
        assert_eq!(visible(&panes), [Planner]);
        panes.toggle(Planner);
        assert_eq!((visible(&panes), panes.focused()), (vec![Details], Details));
        panes.next(false);
        assert_eq!(panes.focused(), Planner, "hidden tasks are left out");
    }

    #[test]
    fn one_column_shows_the_pane_with_the_focus() {
        let mut panes = panes(Columns::One);
        for pane in [Tasks, Details, Planner] {
            assert_eq!(visible(&panes), [pane]);
            panes.next(true);
        }
        panes.toggle(Planner);
        assert_eq!(visible(&panes), [Planner]);
        panes.toggle(Planner);
        assert_eq!(visible(&panes), [Details]);
    }

    #[test]
    fn the_focus_stays_visible_when_the_terminal_changes_its_size() {
        let all = [Columns::One, Columns::Two, Columns::Three];
        for (before, after) in all.iter().flat_map(|a| all.map(|b| (*a, b))) {
            for steps in 0..243_usize {
                let mut panes = panes(before);
                let mut rest = steps;
                for _ in 0..5 {
                    match rest % 3 {
                        0 => panes.toggle(Tasks),
                        1 => panes.toggle(Planner),
                        _ => panes.next(true),
                    }
                    rest /= 3;
                    visible(&panes);
                }
                panes.columns.set(after);
                visible(&panes);
            }
        }
    }

    /// Three panes, or as many as fit, that have been drawn.
    fn drawn(width: u16) -> Panes {
        let panes = panes(Columns::of(width));
        panes.widths(width);
        panes
    }

    /// Draws the panes in another terminal, and returns the widths of all three.
    fn resized(panes: &Panes, width: u16) -> [u16; 3] {
        panes.columns.set(Columns::of(width));
        let (tasks, planner) = panes.widths(width);
        let gaps = GAP * (u16::from(tasks > 0) + u16::from(planner > 0));
        [tasks, width - tasks - planner - gaps, planner]
    }

    #[test]
    fn the_borders_stop_where_a_pane_would_get_too_narrow() {
        // The width, the border, and the widths when it is dragged to both ends.
        for (width, pane, left, right) in [
            (60, Tasks, [25, 34, 0], [29, 30, 0]),
            (80, Tasks, [25, 54, 0], [49, 30, 0]),
            (119, Tasks, [25, 93, 0], [88, 30, 0]),
            (120, Tasks, [25, 55, 38], [40, 40, 38]),
            (120, Planner, [30, 40, 48], [30, 54, 34]),
            (200, Tasks, [25, 109, 64], [94, 40, 64]),
            (200, Planner, [52, 40, 106], [52, 112, 34]),
        ] {
            for (to, expected) in [(0, left), (width * 2, right)] {
                let mut panes = drawn(width);
                let border = match pane {
                    Planner => width - panes.widths(width).1 - GAP,
                    _ => panes.widths(width).0,
                };
                panes.grab(pane, border, Instant::now());
                panes.drag_to(to);
                assert_eq!(resized(&panes, width), expected, "{pane:?} at {width}");
                assert!(panes.is_visible(pane), "it is never hidden by this");
            }
        }
    }

    #[test]
    fn the_layout_comes_back_with_the_size_of_the_terminal() {
        let mut panes = drawn(200);
        panes.grab(Tasks, 52, Instant::now());
        panes.drag_to(80);
        panes.release();
        assert_eq!(resized(&panes, 200), [80, 54, 64]);
        for width in (0..400).chain([80, 120, 60]) {
            let [tasks, middle, planner] = resized(&panes, width);
            if width >= 120 {
                assert!(tasks >= 25 && middle >= 40 && planner >= 34, "{width}");
            } else if width >= 60 {
                assert!(tasks >= 25 && middle >= 30, "{width}");
            }
        }
        assert_eq!(resized(&panes, 80), [28, 51, 0], "two have their own width");
        assert_eq!(resized(&panes, 200), [80, 54, 64]);
    }

    #[test]
    fn the_other_side_does_not_move() {
        let mut panes = drawn(200);
        for (pane, from, to) in [(Planner, 135, 100), (Tasks, 52, 59)] {
            panes.grab(pane, from, Instant::now());
            panes.drag_to(to);
        }
        assert_eq!(resized(&panes, 200), [59, 40, 99]);
        // At 120 columns there is not enough room for it.
        let [tasks, _, planner] = resized(&panes, 120);
        panes.grab(Tasks, tasks, Instant::now());
        panes.drag_to(tasks - 2);
        assert_eq!(resized(&panes, 120), [tasks - 2, 42, planner]);
    }

    #[test]
    fn a_double_click_brings_back_the_normal_width() {
        let start = Instant::now();
        let later = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut panes = drawn(200);
        panes.grab(Tasks, 53, start);
        panes.drag_to(71);
        assert_eq!(resized(&panes, 200)[0], 70, "it was held beside the border");
        panes.grab(Tasks, 70, later(100));
        assert_eq!(resized(&panes, 200)[0], 70, "the drag was no click");
        panes.grab(Tasks, 70, later(900));
        assert_eq!(resized(&panes, 200)[0], 70, "too slow");
        panes.grab(Planner, 135, later(1000));
        assert_eq!(resized(&panes, 200)[0], 70, "another border");
        panes.grab(Tasks, 70, later(1100));
        panes.grab(Tasks, 70, later(1200));
        assert_eq!(resized(&panes, 200)[0], 52);
        panes.drag_to(90);
        assert_eq!(
            resized(&panes, 200)[0],
            52,
            "the second click moves nothing"
        );
    }

    #[test]
    fn keys_change_the_width_of_the_pane_with_the_focus() {
        for (width, pane, wider, narrower) in [
            (80, Tasks, [30, 49, 0], [26, 53, 0]),
            (80, Details, [26, 53, 0], [30, 49, 0]),
            (80, Planner, [26, 53, 0], [30, 49, 0]),
            (200, Tasks, [54, 80, 64], [50, 84, 64]),
            (200, Details, [51, 84, 63], [53, 80, 65]),
            (200, Planner, [52, 80, 66], [52, 84, 62]),
        ] {
            for (is_wider, expected) in [(true, wider), (false, narrower)] {
                let mut panes = drawn(width);
                panes.focus(pane);
                assert!(panes.widen(is_wider));
                assert_eq!(resized(&panes, width), expected, "{pane:?} at {width}");
                panes.reset();
                assert_eq!(panes.layout(), PaneLayout::default());
            }
        }
        let mut panes = drawn(200);
        panes.focus(Details);
        while panes.widen(true) {}
        assert_eq!(resized(&panes, 200), [25, 139, 34]);
        while panes.widen(false) {}
        assert_eq!(resized(&panes, 200)[1], 40);
        assert!(!drawn(50).widen(true));
    }

    #[test]
    fn a_small_terminal_does_not_forget_what_is_hidden() {
        let mut panes = drawn(200);
        panes.toggle(Tasks);
        panes.toggle(Planner);
        for width in [50, 80] {
            panes.columns.set(Columns::of(width));
            panes.focus(Planner);
            panes.focus(Details);
        }
        panes.columns.set(Columns::One);
        panes.focus(Tasks);
        panes.focus(Details);
        panes.columns.set(Columns::Three);
        assert_eq!(visible(&panes), [Details]);
    }
}
