//! The words for what was spent, and for what is not known about it.

use super::{Measure, Numbers, Of, Period, Row, Sum, UsageKind, Used, exact, percents};
use crate::graph::Graph;

/// New context, output and cached.
pub const NAMES: [&str; 3] = ["new context", "output", "cached"];
/// What dollars are, because they look like a bill.
pub const DOLLARS: &str =
    "List prices reported by Claude. With a subscription, this is not your bill.";

/// A number that can be too low, or is not known at all.
pub fn at_least(number: u64, sum: Sum, measure: Measure) -> String {
    match (measure.is_nothing(number), sum.is_minimum(measure)) {
        (true, true) if sum.unclear(measure) == 0 => "running".into(),
        (true, true) => "unknown".into(),
        (false, true) => format!("\u{2265} {}", measure.short(number)),
        (_, false) => measure.short(number),
    }
}

/// The numbers with their names: the three kinds of tokens, or the cost.
pub fn amounts(sum: Sum, measure: Measure) -> Vec<(u64, &'static str)> {
    match measure {
        Measure::Dollars => vec![(sum.micro_usd, "at list prices")],
        Measure::Tokens | Measure::WithCached => [sum.new, sum.output, sum.cached]
            .into_iter()
            .zip(NAMES)
            .collect(),
    }
}

/// The same with all digits, such as "326,104 new context, 20,000 output, 0 cached".
pub fn exact_amounts(sum: Sum, measure: Measure) -> String {
    let numbers = amounts(sum, measure).into_iter().map(|(number, name)| {
        let number = match (measure.is_nothing(number), sum.is_minimum(measure)) {
            (true, true) => "unknown".into(),
            (false, true) => format!("\u{2265} {}", measure.exact(number)),
            (_, false) => measure.exact(number),
        };
        format!("{number} {name}")
    });
    numbers.collect::<Vec<_>>().join(", ")
}

/// The kinds that used something, with their sizes and shares.
pub fn kinds(used: &[&Used], measure: Measure) -> Vec<(UsageKind, u64, String)> {
    let sums = super::kinds(used);
    let all = UsageKind::ALL
        .into_iter()
        .zip(sums)
        .zip(shares(sums, measure));
    let kinds = all.map(|((kind, sum), share)| (kind, sum, share));
    kinds
        .filter(|(_, sum, _)| sum.size(measure) > 0 || sum.is_minimum(measure))
        .map(|(kind, sum, share)| (kind, sum.size(measure), share))
        .collect()
}

/// What part of all each of these has, such as "40%".
fn shares<const N: usize>(sums: [Sum; N], measure: Measure) -> [String; N] {
    let sizes = sums.map(|sum| sum.size(measure));
    let percents = percents(sizes);
    std::array::from_fn(|index| match (sizes[index], percents[index]) {
        (0, _) if sums[index].is_minimum(measure) => "unknown".into(),
        (1.., 0) => "<1%".into(),
        (_, percent) => format!("{percent}%"),
    })
}

pub fn steps(sum: Sum) -> String {
    match (sum.steps, sum.has_minimum_steps()) {
        (0, true) => "?".into(),
        (steps, true) => format!("\u{2265} {}", exact(steps)),
        (steps, false) => exact(steps),
    }
}

pub fn counted(count: usize, what: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{} {what}{plural}", exact(count as u64))
}

pub fn counted_steps(sum: Sum) -> String {
    let plural = if (sum.steps, sum.has_minimum_steps()) == (1, false) {
        ""
    } else {
        "s"
    };
    format!("{} step{plural}", steps(sum))
}

/// What the numbers leave out, in at most two sentences.
pub fn notes(
    sum: Sum,
    measure: Measure,
    period: Period,
    numbers: Option<&Numbers>,
    is_old: bool,
) -> Vec<String> {
    let mut notes = Vec::new();
    let mut runs = Vec::new();
    let unclear = sum.unclear(measure);
    if unclear > 0 {
        let verb = if unclear == 1 { "has" } else { "have" };
        let runs_of = counted(unclear, "run");
        let what = match measure {
            Measure::Dollars => "no known cost",
            Measure::Tokens | Measure::WithCached => "incomplete or unknown numbers",
        };
        runs.push(format!("{runs_of} {verb} {what}"));
    }
    if sum.running > 0 {
        let verb = if sum.running == 1 { "goes" } else { "go" };
        runs.push(format!("{} {verb} on", counted(sum.running, "run")));
    }
    if sum.unclear_steps > 0 {
        let runs_of = counted(sum.unclear_steps, "run");
        runs.push(format!("the steps of {runs_of} are unknown"));
    }
    if !runs.is_empty() {
        notes.push(format!("\u{2265} at least: {}", runs.join(", ")));
    }
    let left_out = numbers.map_or(0, |numbers| numbers.left_out);
    if left_out > 0 && period == Period::All {
        let runs = counted(left_out, "older run");
        notes.push(format!(
            "{runs} are not included, because there are too many"
        ));
    }
    if is_old {
        notes.push("The newest numbers cannot be loaded, so these are older".into());
    }
    notes
}

/// The numbers of the tasks, such as "#5, #6", and a title.
pub fn names(of: &Of, graph: &Graph, numbers: Option<&Numbers>) -> (String, String) {
    let title = match of {
        Of::Planner => "Planner".into(),
        Of::Architect => "Architect".into(),
        Of::Other => "Other work, such as commits of the main branch".into(),
        Of::Several => "Groups with tasks of several milestones".into(),
        Of::Milestone(None) => "No milestone".into(),
        Of::Milestone(Some(id)) => {
            let mut milestones = graph.milestones.iter();
            let milestone = milestones.find(|milestone| milestone.id == *id);
            milestone.map_or_else(String::new, |milestone| milestone.title.clone())
        }
        Of::Tasks(tasks) => {
            let ids: Vec<_> = tasks.iter().map(|task| format!("#{}", task.0)).collect();
            let titles = tasks.iter().filter_map(|task| {
                let now = graph.task(*task).map(|task| &task.title);
                now.or_else(|| numbers?.titles.get(task))
            });
            let titles: Vec<_> = titles.map(String::as_str).collect();
            return (ids.join(", "), titles.join("; "));
        }
    };
    (String::new(), title)
}

/// How many tasks of a milestone have used tokens.
pub fn task_count(row: &Row, graph: &Graph) -> String {
    match row.of {
        Of::Milestone(Some(id)) => {
            let tasks = graph.tasks.iter();
            let all = tasks.filter(|task| task.milestone == Some(id)).count();
            format!("{} of {}", row.tasks, counted(all, "task"))
        }
        Of::Milestone(None) | Of::Several => counted(row.tasks, "task"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests;
