//! Which panes are visible, and which one has the focus.

use std::cell::Cell;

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

/// The widths of the tasks and of the conversation. With three panes, all of them grow with the
/// terminal. The middle gets the rest.
pub fn side_widths(columns: Columns, width: u16) -> (u16, u16) {
    /// The middle does not get narrower than this.
    const DETAILS: u16 = 50;
    let percent = |part: u16| (u32::from(width) * u32::from(part) / 100) as u16;
    match columns {
        Columns::One => (0, 0),
        Columns::Two => (percent(35).clamp(22, 30), 0),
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

/// The pane with the focus is always visible.
#[derive(Debug)]
pub struct Panes {
    focused: Pane,
    /// What two columns show next to the tasks.
    beside: Pane,
    tasks_hidden: bool,
    /// Only for three columns. Two have no place for the conversation of its own.
    planner_hidden: bool,
    /// Set by drawing, because only it knows the size of the terminal.
    pub columns: Cell<Columns>,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            focused: Pane::Tasks,
            beside: Pane::Details,
            tasks_hidden: false,
            planner_hidden: false,
            columns: Cell::new(Columns::Three),
        }
    }
}

impl Panes {
    pub fn focused(&self) -> Pane {
        self.focused
    }

    pub fn is_visible(&self, pane: Pane) -> bool {
        match (self.columns.get(), pane) {
            (Columns::One, _) => self.focused == pane,
            (_, Pane::Tasks) => !self.tasks_hidden,
            (Columns::Two, _) => self.beside == pane,
            (Columns::Three, Pane::Details) => true,
            (Columns::Three, Pane::Planner) => !self.planner_hidden,
        }
    }

    pub fn focus(&mut self, pane: Pane) {
        self.focused = pane;
        match pane {
            Pane::Tasks => self.tasks_hidden = false,
            Pane::Details => self.beside = pane,
            Pane::Planner => {
                self.beside = pane;
                self.planner_hidden = false;
            }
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
            (_, Pane::Tasks) => self.tasks_hidden = true,
            (Columns::Three, Pane::Planner) => {
                self.planner_hidden = true;
                self.beside = Pane::Details;
            }
            (_, Pane::Details) => return,
        }
        if self.focused == pane {
            let is_two = self.columns.get() == Columns::Two;
            self.focus(if is_two { self.beside } else { Pane::Details });
        }
    }

    /// Focuses the next pane, or the previous one. Panes that the user has hidden are left out.
    pub fn next(&mut self, forward: bool) {
        let is_hidden = |pane| match self.columns.get() {
            Columns::One => false,
            Columns::Two => pane == Pane::Tasks && self.tasks_hidden,
            Columns::Three => !self.is_visible(pane),
        };
        let step = if forward { 1 } else { Pane::ALL.len() - 1 };
        let next = |pane| Pane::ALL[(pane as usize + step) % Pane::ALL.len()];
        let mut pane = next(self.focused);
        while is_hidden(pane) {
            pane = next(pane);
        }
        self.focus(pane);
    }

    /// The visible panes from left to right. A hidden one is a tab of the pane in the middle.
    pub fn places(&self) -> Vec<Place> {
        let columns = self.columns.get();
        let has_place = |pane| {
            columns != Columns::One
                && self.is_visible(pane)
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
}
