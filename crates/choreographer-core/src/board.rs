//! The board: which card belongs into which column, and in which order. All clients that show it
//! share this.

use crate::assignment::{Assignment, AssignmentId, AssignmentState};
use crate::graph::{Graph, Progress, TaskId};
use crate::known::Known;
use crate::protocol::TaskState;
use crate::queue::Queue;
use crate::state::{self, State};
use serde::{Deserialize, Serialize};

/// What a card is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Task(TaskId),
    /// Work that is not in the plan.
    Work(AssignmentId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Column {
    OnHold,
    Next,
    Working,
    NeedsYou,
    Done,
}

impl Column {
    /// From left to right, in the order in which a task goes through them.
    pub const ALL: [Self; 5] = [
        Self::OnHold,
        Self::Next,
        Self::Working,
        Self::NeedsYou,
        Self::Done,
    ];
    /// What matters most to the user comes first.
    pub const BY_URGENCY: [Self; 5] = [
        Self::NeedsYou,
        Self::Working,
        Self::Next,
        Self::OnHold,
        Self::Done,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::OnHold => "On hold",
            Self::Next => "Next",
            Self::Working => "Working",
            Self::NeedsYou => "Needs you",
            Self::Done => "Done",
        }
    }

    /// What to say if it has no cards.
    pub fn nothing(self) -> &'static str {
        match self {
            Self::OnHold => "Nothing is on hold.",
            Self::Next => "Nothing is planned.",
            Self::Working => "Nobody works.",
            Self::NeedsYou => "Nothing right now.",
            Self::Done => "Nothing yet.",
        }
    }

    /// Whether the user can change the order of its tasks. In the others, work goes on or is over.
    pub fn has_order(self) -> bool {
        matches!(self, Self::OnHold | Self::Next)
    }

    /// Nothing for cancelled work, which is not shown.
    pub fn of(state: &State) -> Option<Self> {
        Some(match state {
            State::OnHold(_) | State::WorkPaused(_) | State::WorkPausing | State::BehindHold(_) => {
                Self::OnHold
            }
            State::Blocked(_)
            | State::HeldBack(_)
            | State::NeedsInstructions
            | State::PlannerPrepares
            | State::WaitsForWorker
            | State::Paused
            | State::CannotStart
            | State::LimitReached(_) => Self::Next,
            State::Working
            | State::PreparesApproach
            | State::ResolvesConflicts
            | State::FixesChecksAfterMerge
            | State::FixesCheck
            | State::AgentReviews
            | State::WaitsForReviewer
            | State::ReviewLimitReached(_)
            | State::AsksPlanner
            | State::ArchitectDecides
            | State::WaitsForMerge
            | State::Merging => Self::Working,
            State::NeedsAnswer | State::NeedsApproval | State::NeedsReview | State::Failed => {
                Self::NeedsYou
            }
            State::Done => Self::Done,
            State::Cancelled => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub subject: Subject,
    pub state: State,
    /// Its place among the coming tasks. 1 starts next.
    pub place: Option<usize>,
}

/// The cards of all columns, in the order in which they are shown.
#[derive(Debug, Default)]
pub struct Cards([Vec<Card>; 5]);

/// The place of a card in its column. The smallest comes first.
type Rank = (usize, i64);

impl Cards {
    pub fn of(known: Known<'_>) -> Self {
        let queue = Queue::new(known);
        let mut columns: [Vec<(Rank, Card)>; 5] = Default::default();
        let tasks = known.plan.graph.tasks.iter().zip(&known.plan.states);
        for (index, (task, now)) in tasks.enumerate() {
            let card = Card {
                subject: Subject::Task(task.id),
                state: state::of_task(known, &queue, task, now),
                place: queue.place(task.id),
            };
            if let Some(column) = Column::of(&card.state) {
                let rank = of_task(known, &card.state, card.place, column, index, now);
                columns[column as usize].push((rank, card));
            }
        }
        for work in known.other_work() {
            let card = Card {
                subject: Subject::Work(work.id),
                state: state::of_work(known, work),
                place: None,
            };
            if let Some(column) = Column::of(&card.state) {
                columns[column as usize].push((of_work(column, work), card));
            }
        }
        Self(columns.map(|mut cards| {
            cards.sort_by_key(|(rank, _)| *rank);
            cards.into_iter().map(|(_, card)| card).collect()
        }))
    }

    /// The order of a column if the tasks of the plan had the order of this graph. Each card stays
    /// in its column, because that follows from the state of its work.
    pub fn order(
        &self,
        known: Known<'_>,
        queue: &Queue,
        column: Column,
        graph: &Graph,
    ) -> Vec<Subject> {
        let order = queue.order_in(graph);
        let rank = |card: &Card| {
            let id = match card.subject {
                Subject::Task(id) => id,
                Subject::Work(id) => {
                    let mut work = known.assignments.iter();
                    return of_work(column, work.find(|work| work.id == id)?).into();
                }
            };
            let index = graph.tasks.iter().position(|task| task.id == id)?;
            let place = order.iter().position(|one| *one == id);
            let now = known.plan.states.iter().find(|now| now.task == id)?;
            Some(of_task(known, &card.state, place, column, index, now))
        };
        let cards = self.column(column).iter();
        let mut cards: Vec<_> = cards.map(|card| (rank(card), card.subject)).collect();
        cards.sort_by_key(|(rank, _)| *rank);
        cards.into_iter().map(|(_, subject)| subject).collect()
    }

    pub fn column(&self, column: Column) -> &[Card] {
        &self.0[column as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }

    pub fn counts(&self) -> [usize; 5] {
        self.0.each_ref().map(Vec::len)
    }

    /// The column of a card, and its place in it.
    pub fn find(&self, subject: Option<Subject>) -> Option<(Column, usize)> {
        let subject = subject?;
        Column::ALL.into_iter().find_map(|column| {
            let mut cards = self.column(column).iter();
            let index = cards.position(|card| card.subject == subject)?;
            Some((column, index))
        })
    }

    /// The column to look at first.
    pub fn most_urgent(&self) -> Column {
        let mut columns = Column::BY_URGENCY.into_iter();
        let found = columns.find(|column| !self.column(*column).is_empty());
        found.unwrap_or(Column::Next)
    }
}

/// The rank of a task. `index` is its position in the plan.
fn of_task(
    known: Known<'_>,
    state: &State,
    place: Option<usize>,
    column: Column,
    index: usize,
    now: &TaskState,
) -> Rank {
    let index = index as i64;
    match (column, known.work_on(now.task)) {
        // Paused work has begun, so nothing can be moved in front of it.
        (Column::OnHold, Some(work)) if now.progress != Progress::Open => of_work(column, work),
        (Column::OnHold, _) => {
            let is_behind = matches!(state, State::BehindHold(_));
            (1 + usize::from(is_behind), index)
        }
        // The daemon continues work that exists before it starts a new task.
        (Column::Next, Some(work)) if now.progress != Progress::Open => of_work(column, work),
        (Column::Next, _) => match place {
            Some(place) => (1, place as i64),
            None => (2, index),
        },
        // Nobody records when work was finished.
        (Column::Done, _) => (0, -now.task.0),
        (Column::Working | Column::NeedsYou, Some(work)) => of_work(column, work),
        // Such work is always known. If it were not, it would be the newest.
        (Column::Working | Column::NeedsYou, None) => (usize::MAX, index),
    }
}

/// The rank of work that exists already. The daemon takes the oldest first.
fn of_work(column: Column, work: &Assignment) -> Rank {
    match column {
        Column::NeedsYou => {
            // The same order as in the row NEEDS YOU.
            let urgency = match work.state {
                AssignmentState::NeedsInput => 0,
                AssignmentState::InReview => 1,
                _ => 2,
            };
            (urgency, work.id.0)
        }
        // It has no number that could be compared with those of the tasks.
        Column::Done => (1, -work.id.0),
        Column::OnHold | Column::Next | Column::Working => (0, work.id.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Readiness;
    use crate::known::tests::{Kept, assignment, planned as without_instructions};
    use crate::needs;
    use crate::project::ProjectState;

    /// Tasks with instructions, see `known::tests::planned`.
    fn planned(needs: &[&[i64]]) -> Kept {
        let mut kept = without_instructions(needs);
        for task in &mut kept.plan.graph.tasks {
            task.specification = Some("Do it".into());
        }
        kept
    }

    fn hold(kept: &mut Kept, task: i64) {
        let index = task as usize - 1;
        kept.plan.graph.tasks[index].on_hold = Some("later".into());
        kept.plan.states[index].readiness = Readiness::OnHold;
    }

    /// Gives a task work in this state. Its number is 10 higher.
    fn work(kept: &mut Kept, task: i64, state: AssignmentState) {
        let id = AssignmentId(task + 10);
        kept.assignments.retain(|work| work.id != id);
        kept.assignments.push(assignment(id.0, state));
        let now = &mut kept.plan.states[task as usize - 1];
        now.progress = Progress::of(Some(state));
        now.assignment = Some(id);
    }

    fn shown(kept: &Kept, column: Column) -> Vec<i64> {
        let cards = Cards::of(kept.known());
        let cards = cards.column(column).iter();
        let id = |card: &Card| match card.subject {
            Subject::Task(task) => task.0,
            // Other work is told apart by the sign.
            Subject::Work(id) => -id.0,
        };
        cards.map(id).collect()
    }

    fn coming(kept: &Kept) -> Vec<(i64, Option<usize>)> {
        let cards = Cards::of(kept.known());
        let cards = cards.column(Column::Next).iter().map(|card| card.place);
        shown(kept, Column::Next).into_iter().zip(cards).collect()
    }

    #[test]
    fn every_state_has_a_column() {
        use Column::{Done, NeedsYou, Next, OnHold, Working};
        for (state, column) in [
            (State::OnHold("later".into()), Some(OnHold)),
            (State::WorkPausing, Some(OnHold)),
            (State::BehindHold(vec![TaskId(1)]), Some(OnHold)),
            (State::Blocked(vec![TaskId(1)]), Some(Next)),
            (State::HeldBack(TaskId(1)), Some(Next)),
            (State::PlannerPrepares, Some(Next)),
            (State::NeedsInstructions, Some(Next)),
            (State::WaitsForWorker, Some(Next)),
            (State::Paused, Some(Next)),
            (State::CannotStart, Some(Next)),
            (State::LimitReached(String::new()), Some(Next)),
            (State::ReviewLimitReached(String::new()), Some(Working)),
            (State::Working, Some(Working)),
            (State::ResolvesConflicts, Some(Working)),
            (State::FixesChecksAfterMerge, Some(Working)),
            (State::FixesCheck, Some(Working)),
            (State::AgentReviews, Some(Working)),
            (State::WaitsForReviewer, Some(Working)),
            (State::AsksPlanner, Some(Working)),
            (State::ArchitectDecides, Some(Working)),
            (State::WaitsForMerge, Some(Working)),
            (State::Merging, Some(Working)),
            (State::NeedsAnswer, Some(NeedsYou)),
            (State::NeedsReview, Some(NeedsYou)),
            (State::Failed, Some(NeedsYou)),
            (State::Done, Some(Done)),
            (State::Cancelled, None),
        ] {
            assert_eq!(Column::of(&state), column, "{state:?}");
        }
    }

    #[test]
    fn next_has_the_order_in_which_the_daemon_starts_work() {
        let mut kept = planned(&[&[], &[], &[], &[], &[], &[], &[]]);
        // 1 and 5 have no instructions yet, and 3 changes the same code as 2.
        for task in [1, 5] {
            kept.plan.graph.tasks[task - 1].specification = None;
            kept.plan.states[task - 1].readiness = Readiness::NeedsSpecification;
        }
        for task in [2, 3] {
            kept.plan.graph.tasks[task - 1].paths = ["src/".to_owned()].into();
        }
        assert_eq!(shown(&kept, Column::Next), [2, 4, 6, 7, 1, 3, 5]);
        // Work that was interrupted, the oldest first.
        work(&mut kept, 7, AssignmentState::Queued);
        work(&mut kept, 6, AssignmentState::Queued);
        assert_eq!(shown(&kept, Column::Next), [6, 7, 2, 4, 1, 3, 5]);
        // A cancelled task is open again.
        work(&mut kept, 6, AssignmentState::Cancelled);
        assert_eq!(shown(&kept, Column::Next), [7, 2, 4, 6, 1, 3, 5]);
        kept.project.state = ProjectState::Paused;
        assert_eq!(shown(&kept, Column::Next), [7, 2, 4, 6, 1, 3, 5]);
    }

    #[test]
    fn next_has_all_coming_tasks_with_their_place() {
        // 5 needs 2 and 4, 2 needs 1 and 3, 3 needs 1, 6 needs 4, and 7 needs nothing.
        let mut kept = planned(&[&[], &[1, 3], &[1], &[], &[2, 4], &[4], &[]]);
        assert_eq!(shown(&kept, Column::Next), [1, 4, 7, 3, 2, 5, 6]);
        work(&mut kept, 1, AssignmentState::Running);
        work(&mut kept, 4, AssignmentState::Queued);
        // What exists already comes first, and has no place.
        let first = |task, place| (task, Some(place));
        let expected = [
            (4, None),
            first(7, 1),
            first(3, 2),
            first(2, 3),
            first(5, 4),
            first(6, 5),
        ];
        assert_eq!(coming(&kept), expected);
        assert!(shown(&kept, Column::OnHold).is_empty());
    }

    #[test]
    fn what_waits_for_a_task_on_hold_is_on_hold_too() {
        // 1 needs 3, 2 needs 1, and 5 needs 4.
        let mut kept = planned(&[&[3], &[1], &[], &[], &[4], &[]]);
        for task in [6, 3] {
            hold(&mut kept, task);
        }
        assert_eq!(shown(&kept, Column::OnHold), [3, 6, 1, 2]);
        assert_eq!(coming(&kept), [(4, Some(1)), (5, Some(2))]);
    }

    #[test]
    fn the_other_columns_are_sorted_too() {
        use AssignmentState::{Cancelled, Done, Failed, InReview, NeedsInput, Running};
        let states = [
            Failed, InReview, Running, NeedsInput, Done, InReview, Running, Done,
        ];
        let mut kept = planned(&[&[][..]; 8]);
        for (task, state) in (1..).zip(states) {
            work(&mut kept, task, state);
        }
        for (id, state) in [(30, Done), (31, Done), (32, Cancelled), (33, Running)] {
            kept.assignments.push(assignment(id, state));
        }
        assert_eq!(shown(&kept, Column::NeedsYou), [4, 2, 6, 1]);
        assert_eq!(shown(&kept, Column::Working), [3, 7, -33]);
        assert_eq!(shown(&kept, Column::Done), [8, 5, -31, -30]);
        // The items at the top have the same order.
        let decisions = needs::decisions(kept.known(), &[], &[]).into_iter();
        let decisions: Vec<_> = decisions.map(|need| need.about).collect();
        let expected = [14, 12, 16, 11].map(|id| needs::About::Work(AssignmentId(id)));
        assert_eq!(decisions, expected);
    }
}
