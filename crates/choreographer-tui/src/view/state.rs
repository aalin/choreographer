//! The colors of the states of tasks and of other work. What they are called is in the core.

use crate::app::{App, Selection};
use crate::signs;
use crate::theme::{self, Color};
pub use choreographer_core::state::{State, of_task, of_work};
use ratatui::style::Stylize;
use ratatui::text::Span;

pub trait Colored {
    fn color(&self) -> Color;
}

impl Colored for State {
    fn color(&self) -> Color {
        match self.symbol() {
            "\u{25cf}" => theme::WORKING,
            "\u{2713}" => theme::DONE,
            "\u{2717}" => theme::FAILED,
            "?" | "\u{25c6}" => theme::NEEDS_YOU,
            "\u{25cb}" => theme::WAITING,
            "\u{25a0}" => theme::ON_HOLD,
            _ => theme::SECONDARY,
        }
    }
}

/// The symbol of a state in its color. It moves while an agent works.
pub fn sign(app: &App, selection: Selection, state: &State) -> Span<'static> {
    let symbol = state.symbol().fg(state.color());
    match app.work_of(selection) {
        Some(work) if signs::works(app, work) => signs::moving(symbol),
        _ => symbol,
    }
}

#[cfg(test)]
mod tests {
    use crate::app::tests::planned_work;
    use crate::view::tests::sized;
    use choreographer_core::assignment::AssignmentState;

    #[test]
    fn the_list_the_heading_and_the_graph_agree() {
        use crate::app::tests::press;
        let mut app = planned_work(&[AssignmentState::InReview]);
        press(&mut app, 'j');
        let shown = sized(&app, 120, 30);
        assert!(shown.contains("\u{25c6} 1 InReview"), "{shown}");
        assert!(
            shown.contains("\u{25b8}\u{25c6} Review: InReview"),
            "{shown}"
        );
        assert_eq!(shown.matches("needs your review").count(), 1, "{shown}");
        press(&mut app, 'g');
        let shown = sized(&app, 120, 30);
        assert!(shown.contains("1 \u{25c6} needs your review"), "{shown}");
    }
}
