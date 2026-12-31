//! The board: the columns of the TUI with their cards. The page has the texts of the cards already,
//! see [`crate::overview`], so this only says which card is where.

use crate::messages::{BoardCard, BoardColumn, ToPage};
use choreographer_core::board::{Card, Cards, Column, Subject};
use choreographer_core::known::Known;
use choreographer_core::queue::ordinal;

pub fn arrange(known: Known<'_>) -> ToPage {
    let cards = Cards::of(known);
    let columns = Column::ALL.into_iter().map(|column| BoardColumn {
        column,
        name: column.name().into(),
        nothing: column.nothing().into(),
        cards: cards
            .column(column)
            .iter()
            .map(|one| card(known, one))
            .collect(),
    });
    ToPage::Board {
        columns: columns.collect(),
        first: cards.most_urgent(),
    }
}

fn card(known: Known<'_>, card: &Card) -> BoardCard {
    let (task, work, with) = match card.subject {
        Subject::Task(id) => (Some(id), None, known.fellows(&known.plan.graph, id)),
        Subject::Work(id) => (None, Some(id), Vec::new()),
    };
    BoardCard {
        task,
        work,
        place: card.place.map(ordinal),
        with,
    }
}
