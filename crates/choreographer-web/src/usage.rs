//! What the agents of a project used, for the graphs of the page. The core calculates the numbers
//! and has the words, so they are the same as in the TUI. A page reads this on request.

use crate::messages::{Amount, Measured, Spent, SpentColumn, SpentIn, SpentKind, SpentRow};
use choreographer_core::graph::{Graph, TaskId};
use choreographer_core::spent::words::{
    self, DOLLARS, amounts, at_least, counted, exact_amounts, shares, task_count,
};
use choreographer_core::spent::{
    By, KINDS, Measure, Numbers, Of, Period, Row, Sum, Used, columns, kinds, total, used_rows,
};
use choreographer_core::usage::Spending;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

/// There is no room for more on a phone.
const COLUMNS: usize = 24;
const ROWS: usize = 10;

/// The time in the zone with this name. The problem is for the user.
pub fn now_in(zone: &str, now: Timestamp) -> Result<Zoned, String> {
    let known = TimeZone::get(zone).ok().filter(|zone| !zone.is_unknown());
    let zone = known.ok_or_else(|| {
        format!("Your computer does not know the time zone of this device, \"{zone}\".")
    })?;
    Ok(now.to_zoned(zone))
}

pub fn spent(spending: Spending, graph: &Graph, now: &Zoned) -> Spent {
    let numbers = Numbers::new(spending, now.time_zone());
    let within = |period| {
        let used = numbers.within(period, now.date());
        let sum = total(&used);
        let measured = |measure| {
            let shown = Shown {
                numbers: &numbers,
                graph,
                period,
                measure,
            };
            shown.measured(&used, sum, now)
        };
        SpentIn {
            runs: (sum.runs > 0).then(|| counted(sum.runs, "run")),
            tokens: measured(Measure::Tokens),
            dollars: measured(Measure::Dollars),
        }
    };
    Spent {
        is_empty: numbers.used.is_empty(),
        today: within(Period::Today),
        week: within(Period::Week),
        all: within(Period::All),
        prices: DOLLARS.into(),
    }
}

/// What the numbers are about.
struct Shown<'a> {
    numbers: &'a Numbers,
    graph: &'a Graph,
    period: Period,
    measure: Measure,
}

impl Shown<'_> {
    fn measured(&self, used: &[&Used], sum: Sum, now: &Zoned) -> Measured {
        let measure = self.measure;
        let amounts = amounts(sum, measure).into_iter();
        let amounts = amounts.map(|(number, name)| Amount {
            amount: at_least(number, sum, measure),
            name: name.into(),
        });
        let columns = columns(used, self.period, now.date(), COLUMNS);
        let largest = columns.iter().map(|column| column.sum.size(measure)).max();
        let top = measure.axis(largest.unwrap_or(0));
        let columns = columns.into_iter().map(|column| SpentColumn {
            label: column.long,
            name: column.name,
            numbers: format!(
                "{}, {}",
                exact_amounts(column.sum, measure),
                counted(column.sum.runs, "run")
            ),
            parts: self.parts(column.sum),
            is_unknown: column.sum.size(measure) == 0 && column.sum.is_minimum(measure),
        });
        let sums = kinds(used);
        let kinds = KINDS.into_iter().zip(sums).zip(shares(sums, measure));
        let kinds = kinds.map(|((name, sum), share)| SpentKind {
            name: name.into(),
            share,
            size: sum.size(measure),
        });
        Measured {
            amounts: amounts.collect(),
            // A problem with the newest numbers is for the page to tell.
            notes: words::notes(sum, measure, self.period, Some(self.numbers), false),
            top,
            marks: [top, top / 2, 0].map(|size| measure.mark(size)),
            columns: columns.collect(),
            kinds: kinds.collect(),
            tasks: self.rows(used, By::Tasks),
            milestones: self.rows(used, By::Milestones),
        }
    }

    /// Cached tokens have no part. Neither has what dollars do not divide.
    fn parts(&self, sum: Sum) -> Vec<u64> {
        let [first, second, _] = sum.parts(self.measure);
        match self.measure {
            Measure::Dollars => vec![first],
            Measure::Tokens | Measure::WithCached => vec![first, second],
        }
    }

    fn rows(&self, used: &[&Used], by: By) -> Vec<SpentRow> {
        let rows = used_rows(used, self.graph, self.measure, by, None);
        // A single one needs no more room than the row that would stand for it.
        let shown = if rows.len() > ROWS + 1 {
            ROWS
        } else {
            rows.len()
        };
        let (shown, others) = rows.split_at(shown);
        let mut shown: Vec<_> = shown.iter().map(|row| self.row(row)).collect();
        if !others.is_empty() {
            let mut sum = Sum::default();
            others.iter().for_each(|row| sum.add(row.sum));
            shown.push(SpentRow {
                tasks: Vec::new(),
                title: format!("{} others", others.len()),
                count: String::new(),
                amount: self.amount(sum),
                parts: None,
            });
        }
        shown
    }

    fn row(&self, row: &Row) -> SpentRow {
        let (_, title) = words::names(&row.of, self.graph, Some(self.numbers));
        let tasks: Vec<TaskId> = match &row.of {
            Of::Tasks(tasks) => tasks.clone(),
            _ => Vec::new(),
        };
        SpentRow {
            tasks,
            title,
            count: task_count(row, self.graph),
            amount: self.amount(row.sum),
            parts: Some(self.parts(row.sum)),
        }
    }

    fn amount(&self, sum: Sum) -> String {
        at_least(sum.size(self.measure), sum, self.measure)
    }
}

#[cfg(test)]
mod tests;
