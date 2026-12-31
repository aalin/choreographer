use super::*;
use crate::known::tests::planned;
use crate::usage::{ModelTokens, Tokens};
use jiff::civil::date;

/// A run at a time, with its new context, output and cached tokens. Task 0 is the planner.
fn run(tasks: &[i64], started_at: i64, [new, output, cached]: [u64; 3]) -> TokenRun {
    let is_planner = tasks == [0];
    let tokens = Tokens {
        input: new / 4,
        cache_write: new - new / 4,
        cache_read: cached,
        output,
    };
    TokenRun {
        purpose: if is_planner {
            Purpose::Planning
        } else {
            Purpose::Work
        },
        reason: None,
        tasks: match is_planner {
            true => Vec::new(),
            false => tasks.iter().copied().map(TaskId).collect(),
        },
        started_at,
        ended_at: Some(started_at + 720_000),
        model: Some("claude-opus-5-6".into()),
        tokens: RunTokens::Known {
            models: vec![ModelTokens {
                model: None,
                tokens,
            }],
            is_incomplete: false,
        },
        cost: Cost::Unknown,
        largest_context: Some(cached / 10),
        steps: Some(12),
    }
}

fn costing(run: TokenRun, micro_usd: u64) -> TokenRun {
    let cost = Cost::Reported { micro_usd };
    TokenRun { cost, ..run }
}

fn incomplete(mut run: TokenRun) -> TokenRun {
    if let RunTokens::Known { is_incomplete, .. } = &mut run.tokens {
        *is_incomplete = true;
    }
    run
}

fn unknown(run: TokenRun) -> TokenRun {
    TokenRun {
        tokens: RunTokens::Unknown,
        steps: None,
        ..run
    }
}

fn spending(runs: Vec<TokenRun>) -> Spending {
    Spending {
        runs,
        ..Spending::default()
    }
}

fn numbers(runs: Vec<TokenRun>, zone: &TimeZone) -> Numbers {
    Numbers::new(spending(runs), zone)
}

fn tasks(tasks: &[i64]) -> Of {
    Of::Tasks(tasks.iter().copied().map(TaskId).collect())
}

#[test]
fn a_day_begins_at_midnight_of_the_user() {
    let zone = TimeZone::get("Europe/Berlin").unwrap();
    let today = date(2026, 12, 28);
    let at = |day: Date, hour, minute| {
        let time = day.at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap();
        time.timestamp().as_millisecond()
    };
    let yesterday = date(2026, 12, 27);
    let runs = vec![
        run(&[1], at(date(2026, 12, 21), 23, 59), [1, 0, 0]),
        run(&[1], at(date(2026, 12, 22), 0, 0), [10, 0, 0]),
        run(&[1], at(yesterday, 23, 59), [100, 0, 0]),
        // It is still yesterday in UTC.
        run(&[1], at(today, 0, 0), [1000, 0, 0]),
    ];
    let numbers = numbers(runs, &zone);
    let sum = |period| total(&numbers.within(period, today)).new;
    assert_eq!(sum(Period::Today), 1000);
    assert_eq!(sum(Period::Week), 1110);
    assert_eq!(sum(Period::All), 1111);

    let columns = |period, most| {
        let used = numbers.within(period, today);
        let columns = columns(&used, period, today, most);
        let columns = columns.into_iter().map(|one| (one.name, one.sum.new));
        columns.collect::<Vec<_>>()
    };
    let hours = columns(Period::Today, 5);
    assert_eq!(hours.len(), 24);
    assert_eq!(hours[0], ("0:00 to 1:00".into(), 1000));
    let days = columns(Period::Week, 5);
    assert_eq!(days.len(), 7);
    assert_eq!(days[0], ("Tue 22 Dec".into(), 10));
    assert_eq!(days[6], ("Mon 28 Dec".into(), 1000));
    assert_eq!(columns(Period::All, 8).len(), 8);
    let weeks = [
        ("21 Dec to 27 Dec".into(), 111),
        ("28 Dec to 3 Jan".into(), 1000),
    ];
    assert_eq!(columns(Period::All, 7), weeks);
}

#[test]
fn the_largest_row_is_first_and_unclear_numbers_are_marked() {
    let runs = vec![
        run(&[1], 0, [100, 10, 9_000]),
        run(&[2], 0, [300, 10, 0]),
        run(&[1], 0, [100, 10, 0]),
        // The order in which they are named says nothing.
        run(&[4, 3], 0, [500, 0, 0]),
        run(&[3, 4], 0, [500, 0, 0]),
        run(&[0], 0, [5000, 0, 0]),
        incomplete(run(&[2], 0, [1, 0, 0])),
        unknown(run(&[5], 0, [7, 7, 7])),
        TokenRun {
            tokens: RunTokens::NoAgent,
            ..run(&[2], 0, [0, 0, 0])
        },
        run(&[], 0, [2, 0, 0]),
    ];
    let numbers = numbers(runs, &TimeZone::UTC);
    let used = numbers.within(Period::All, date(1970, 1, 1));
    let order = |measure| {
        let rows = rows(&used, measure, Of::clone).into_iter();
        rows.map(|row| (row.of, row.sum.size(measure), row.sum.is_minimum(measure)))
            .collect::<Vec<_>>()
    };
    let expected = [
        (Of::Planner, 5000, false),
        (tasks(&[3, 4]), 1000, false),
        (tasks(&[2]), 311, true),
        (tasks(&[1]), 220, false),
        (Of::Other, 2, false),
        (tasks(&[5]), 0, true),
    ];
    assert_eq!(order(Measure::Tokens), expected);
    assert_eq!(order(Measure::WithCached)[0], (tasks(&[1]), 9220, false));
    let sum = total(&used);
    assert_eq!(
        (sum.runs, sum.unclear_tokens),
        (9, 2),
        "a merge used nothing"
    );
    assert_eq!((sum.steps, sum.unclear_steps), (8 * 12, 1));
}

#[test]
fn milestones_have_the_same_sum_as_tasks() {
    let mut graph = planned(&[&[], &[], &[], &[]]).plan.graph;
    for (task, milestone) in [(0, 1), (1, 1), (2, 2)] {
        graph.tasks[task].milestone = Some(MilestoneId(milestone));
    }
    let runs = vec![
        run(&[1], 0, [100, 0, 0]),
        run(&[2, 1], 0, [50, 0, 0]),
        // Its tasks are in two milestones.
        run(&[2, 3], 0, [30, 0, 0]),
        run(&[3], 0, [20, 0, 0]),
        run(&[4], 0, [7, 0, 0]),
        // It is not in the plan any more.
        run(&[99], 0, [4, 0, 0]),
        run(&[0], 0, [1000, 0, 0]),
        run(&[], 0, [3, 0, 0]),
    ];
    let numbers = numbers(runs, &TimeZone::UTC);
    let used = numbers.within(Period::All, date(1970, 1, 1));
    let rows = rows(&used, Measure::Tokens, |of| of.milestone(&graph));
    let shown: Vec<_> = rows
        .iter()
        .map(|row| (row.of.clone(), row.sum.new, row.tasks))
        .collect();
    let milestone = |id| Of::Milestone(Some(MilestoneId(id)));
    let expected = [
        (Of::Planner, 1000, 0),
        (milestone(1), 150, 2),
        (Of::Several, 30, 2),
        (milestone(2), 20, 1),
        (Of::Milestone(None), 11, 2),
        (Of::Other, 3, 0),
    ];
    assert_eq!(shown, expected);
    let sum: u64 = shown.iter().map(|(_, size, _)| size).sum();
    assert_eq!(sum, total(&used).new);
}

#[test]
fn numbers_and_axes_are_round() {
    let numbers = [0, 999, 1000, 9_940, 9_960, 326_104, 999_600, 1_600_000];
    let shown = numbers.map(short);
    let expected = ["0", "999", "1k", "9.9k", "10k", "326k", "1M", "1.6M"];
    assert_eq!(shown, expected);
    assert_eq!([7, 1000, 1_234_567].map(exact), ["7", "1,000", "1,234,567"]);
    assert_eq!(
        [0, 3, 870_000, 1_000_001].map(axis),
        [2, 4, 1_000_000, 2_000_000]
    );
    assert_eq!(percents([1, 1, 1, 0]), [34, 33, 33, 0]);
    assert_eq!(percents([0; 4]), [0; 4]);
}

#[test]
fn the_kinds_are_the_total_and_unused_ones_are_left_out() {
    let because = |reason, new| TokenRun {
        reason,
        ..costing(run(&[1], 0, [new, 0, 0]), new * 1_000)
    };
    let runs = vec![
        because(None, 10),
        because(Some(WorkReason::First), 20),
        because(Some(WorkReason::Conflicts), 30),
        because(Some(WorkReason::RequestedChanges), 0),
        costing(run(&[0], 0, [40, 0, 0]), 40_000),
        unknown(TokenRun {
            purpose: Purpose::Review,
            ..run(&[1], 0, [0; 3])
        }),
    ];
    let numbers = numbers(runs, &TimeZone::UTC);
    let used = numbers.within(Period::All, date(1970, 1, 1));
    let shown = |measure| {
        let kinds = words::kinds(&used, measure);
        let all: u64 = kinds.iter().map(|(_, size, _)| size).sum();
        assert_eq!(all, total(&used).size(measure));
        let kinds = kinds.iter();
        let kinds = kinds.map(|(kind, _, share)| format!("{} {share}", kind.name()));
        kinds.collect::<Vec<_>>()
    };
    let expected = [
        "Work 30%",
        "Conflicts 30%",
        "Planning 40%",
        "Reviews unknown",
    ];
    assert_eq!(shown(Measure::Tokens), expected);
    assert_eq!(shown(Measure::Dollars), expected);
}

#[test]
fn a_sum_is_a_minimum_only_in_what_is_unknown() {
    let runs = vec![
        costing(run(&[1], 0, [100, 10, 0]), 1_500_000),
        // Codex reports tokens, but no cost.
        run(&[2], 0, [300, 10, 0]),
    ];
    let numbers = numbers(runs, &TimeZone::UTC);
    let sum = total(&numbers.within(Period::All, date(1970, 1, 1)));
    let shown = |measure| (sum.size(measure), sum.is_minimum(measure));
    assert_eq!(shown(Measure::Tokens), (420, false));
    assert_eq!(shown(Measure::Dollars), (1_500_000, true));
}

#[test]
fn dollars_are_short_and_their_axes_are_round() {
    let measure = Measure::Dollars;
    let numbers = [0, 300, 1_204_999, 99_994_999, 99_996_000, 1_234_000_000];
    let shown = numbers.map(|number| measure.short(number));
    assert_eq!(
        shown,
        ["$0.00", "<$0.01", "$1.20", "$99.99", "$100", "$1.2k"]
    );
    assert_eq!(measure.exact(1_234_567_000), "$1,234.57");
    let marks = [0, 130_000, 900_000, 1_300_000, 170_000_000].map(|most| {
        let top = measure.axis(most);
        [top, top / 2].map(|number| measure.mark(number))
    });
    let expected = [
        ["2\u{a2}", "1\u{a2}"],
        ["20\u{a2}", "10\u{a2}"],
        ["$1", "50\u{a2}"],
        ["$2", "$1"],
        ["$200", "$100"],
    ];
    assert_eq!(marks, expected);
}

#[test]
fn the_rows_are_tasks_or_milestones_or_the_tasks_in_one() {
    let mut graph = planned(&[&[], &[], &[]]).plan.graph;
    for task in [0, 1] {
        graph.tasks[task].milestone = Some(MilestoneId(1));
    }
    let runs = vec![
        run(&[1], 0, [100, 0, 0]),
        run(&[2], 0, [50, 0, 0]),
        run(&[3], 0, [20, 0, 0]),
    ];
    let numbers = numbers(runs, &TimeZone::UTC);
    let used = numbers.within(Period::All, date(1970, 1, 1));
    let shown = |by, within: Option<&Of>| {
        let rows = used_rows(&used, &graph, Measure::Tokens, by, within);
        rows.into_iter().map(|row| row.of).collect::<Vec<_>>()
    };
    let milestone = Of::Milestone(Some(MilestoneId(1)));
    let all = [tasks(&[1]), tasks(&[2]), tasks(&[3])];
    assert_eq!(shown(By::Tasks, None), all);
    let milestones = [milestone.clone(), Of::Milestone(None)];
    assert_eq!(shown(By::Milestones, None), milestones);
    assert_eq!(shown(By::Milestones, Some(&milestone)), all[..2]);
}
