use super::*;
use choreographer_core::graph::TaskId;
use choreographer_core::usage::{Cost, ModelTokens, Purpose, RunTokens, TokenRun, Tokens};

/// A run at a time, with its new context, output and cached tokens. Task 0 is the planner.
pub fn run(tasks: &[i64], started_at: i64, [new, output, cached]: [u64; 3]) -> TokenRun {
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

pub fn costing(run: TokenRun, micro_usd: u64) -> TokenRun {
    let cost = Cost::Reported { micro_usd };
    TokenRun { cost, ..run }
}

pub fn incomplete(mut run: TokenRun) -> TokenRun {
    if let RunTokens::Known { is_incomplete, .. } = &mut run.tokens {
        *is_incomplete = true;
    }
    run
}

pub fn unknown(run: TokenRun) -> TokenRun {
    TokenRun {
        tokens: RunTokens::Unknown,
        steps: None,
        ..run
    }
}

pub fn spending(runs: Vec<TokenRun>) -> Spending {
    Spending {
        runs,
        ..Spending::default()
    }
}

#[test]
fn a_bar_shows_its_parts_in_eighths_and_never_nothing() {
    assert_eq!(bar([50, 25, 0], 100, 4, 1.0), [(0, 8), (0, 8), (1, 8)]);
    assert_eq!(bar([10, 0, 0], 100, 4, 1.0), [(0, 3)]);
    assert_eq!(bar([1, 0, 0], 1_000_000, 4, 1.0), [(0, 1)]);
    assert_eq!(bar([50, 50, 0], 100, 4, 0.5), [(0, 8), (0, 8)], "it grows");
    assert_eq!(bar([0; 3], 100, 4, 1.0), []);
}
