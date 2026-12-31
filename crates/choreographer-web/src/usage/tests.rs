use super::*;
use serde_json::{Value, json};

/// A run of a task at a time, with new context and output, or with unknown numbers. Its cached
/// tokens are always the same.
fn run(task: i64, at: &str, tokens: Option<(u64, u64)>) -> Value {
    let started_at = at.parse::<Timestamp>().unwrap().as_millisecond();
    let tokens = tokens.map_or(json!("unknown"), |(input, output)| {
        let tokens = json!({
            "input": input, "cache_write": 0, "cache_read": 5_000, "output": output,
        });
        json!({ "known": {
            "models": [{ "model": null, "tokens": tokens }], "is_incomplete": false,
        } })
    });
    json!({
        "purpose": "work", "tasks": [task], "started_at": started_at, "ended_at": started_at,
        "model": null, "tokens": tokens, "cost": { "reported": { "micro_usd": 1_500_000 } },
        "largest_context": null, "steps": 3,
    })
}

fn spending(runs: Vec<Value>) -> Spending {
    let titles: Vec<_> = (1..=20).map(|id| (id, format!("Task {id}"))).collect();
    serde_json::from_value(json!({ "runs": runs, "titles": titles, "left_out": 0 })).unwrap()
}

fn now(zone: &str) -> Result<Zoned, String> {
    now_in(zone, "2026-12-30T17:00:00Z".parse().unwrap())
}

#[test]
fn the_days_are_those_of_the_phone() {
    let runs = vec![
        // In Auckland, both are on the 31st, which is today there.
        run(1, "2026-12-30T12:00:00Z", Some((1000, 200))),
        run(2, "2026-12-30T16:30:00Z", None),
        run(1, "2026-12-30T10:00:00Z", Some((4000, 0))),
    ];
    let spent = spent(
        spending(runs),
        &Graph::default(),
        &now("Pacific/Auckland").unwrap(),
    );
    assert_eq!(spent.today.runs.as_deref(), Some("2 runs"));
    let tokens = &spent.today.tokens;
    let amounts = tokens.amounts.iter().map(|one| one.amount.as_str());
    let expected = ["\u{2265} 1k", "\u{2265} 200", "\u{2265} 5k"];
    assert_eq!(amounts.collect::<Vec<_>>(), expected);
    assert_eq!(tokens.columns.len(), 24);
    assert_eq!(tokens.columns[1].parts, [1000, 200], "it began at 1:00");
    let unknown = &tokens.columns[5];
    assert!(unknown.is_unknown && unknown.parts == [0, 0]);
    assert_eq!(spent.today.dollars.columns[5].parts, [1_500_000]);
    let last = |spent: &SpentIn| spent.tokens.columns.last().unwrap().name.clone();
    assert_eq!(last(&spent.week), "Thu 31 Dec");
    let week = &spent.week.tokens;
    assert_eq!(week.columns[5].parts, [4000, 0]);
    assert_eq!((week.top, &week.marks[1][..]), (4000, "2k"));

    for zone in ["Mars/Olympus", "", "Etc/Unknown"] {
        assert!(now(zone).unwrap_err().contains("time zone"), "{zone}");
    }
}

#[test]
fn the_last_row_stands_for_all_others() {
    let shown = |count: i64| {
        let runs = (1..=count).map(|task| {
            let tokens = (task > 1).then_some((1000 - task as u64, 0));
            run(task, "2026-12-30T12:00:00Z", tokens)
        });
        let now = now("UTC").unwrap();
        let spent = spent(spending(runs.collect()), &Graph::default(), &now);
        spent.all.tokens.tasks
    };
    let rows = shown(14);
    assert_eq!(rows.len(), ROWS + 1);
    assert_eq!((rows[0].tasks[0].0, &rows[0].title[..]), (2, "Task 2"));
    // The unknown one is among them.
    let last = rows.last().unwrap();
    assert_eq!(
        (&last.title[..], &last.amount[..]),
        ("4 others", "\u{2265} 3k")
    );
    assert_eq!(last.parts, None);
    let rows = shown(11);
    assert_eq!(rows.last().unwrap().title, "Task 1");
    assert_eq!(rows.last().unwrap().amount, "unknown");
}
