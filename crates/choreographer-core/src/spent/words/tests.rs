use super::*;
use crate::graph::{Milestone, MilestoneId, TaskId};
use crate::known::tests::planned;

/// Tasks 1 and 2, of which the first is in a milestone.
fn graph() -> Graph {
    let mut graph = planned(&[&[], &[]]).plan.graph;
    graph.tasks[0].milestone = Some(MilestoneId(1));
    graph.milestones.push(Milestone {
        id: MilestoneId(1),
        title: "Checkout".into(),
        goal: String::new(),
    });
    graph
}

#[test]
fn a_task_that_left_the_plan_keeps_its_title() {
    let titles = [(TaskId(1), "Before".into()), (TaskId(9), "Gone".into())];
    let numbers = Numbers {
        titles: titles.into(),
        ..Numbers::default()
    };
    let shown = |of, numbers| names(&of, &graph(), numbers);
    let tasks = || Of::Tasks(vec![TaskId(1), TaskId(9)]);
    let expected = ("#1, #9".into(), "Task 1; Gone".into());
    assert_eq!(shown(tasks(), Some(&numbers)), expected);
    assert_eq!(shown(tasks(), None), ("#1, #9".into(), "Task 1".into()));
    let milestone = Of::Milestone(Some(MilestoneId(1)));
    assert_eq!(shown(milestone, None), (String::new(), "Checkout".into()));
}

#[test]
fn only_a_milestone_says_how_many_tasks_it_has() {
    let shown = |of| {
        let sum = Sum::default();
        task_count(&Row { of, sum, tasks: 1 }, &graph())
    };
    assert_eq!(shown(Of::Milestone(Some(MilestoneId(1)))), "1 of 1 task");
    assert_eq!(shown(Of::Milestone(None)), "1 task");
    assert_eq!(shown(Of::Planner), "");
}

#[test]
fn notes_say_what_the_numbers_leave_out() {
    let sum = Sum {
        runs: 4,
        unclear_costs: 2,
        running: 1,
        ..Sum::default()
    };
    let numbers = Numbers {
        left_out: 1200,
        ..Numbers::default()
    };
    let shown = |measure, period, is_old| notes(sum, measure, period, Some(&numbers), is_old);
    assert_eq!(
        shown(Measure::Dollars, Period::All, true),
        [
            "\u{2265} at least: 2 runs have no known cost, 1 run goes on",
            "1,200 older runs are not included, because there are too many",
            "The newest numbers cannot be loaded, so these are older",
        ]
    );
    assert_eq!(
        shown(Measure::Tokens, Period::Week, false),
        ["\u{2265} at least: 1 run goes on"]
    );
}

#[test]
fn what_is_not_known_has_no_share_and_no_number() {
    let some = |new| Sum {
        new,
        ..Sum::default()
    };
    let unknown = Sum {
        unclear_tokens: 1,
        ..Sum::default()
    };
    let sums = [some(1_000_000), some(1), some(0), unknown];
    let expected = ["100%", "<1%", "0%", "unknown"];
    assert_eq!(shares(sums, Measure::Tokens), expected);
    let sum = Sum {
        output: 1234,
        ..unknown
    };
    assert_eq!(
        exact_amounts(sum, Measure::Tokens),
        "unknown new context, \u{2265} 1,234 output, unknown cached"
    );
    assert_eq!(exact_amounts(sum, Measure::Dollars), "$0.00 at list prices");
}
