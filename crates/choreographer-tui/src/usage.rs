//! What tokens and dollars were spent on: periods, sums, the order of rows, and the axis of the chart. Nothing
//! here draws or knows a terminal. `usage/map.rs` finds the places in the map.

pub mod context;
pub mod map;

use crate::animation::{Animations, Movement};
use choreographer_core::graph::{Graph, MilestoneId, TaskId};
use choreographer_core::usage::{Cost, Purpose, RunTokens, Spending, TokenRun};
use context::Context;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use ratatui::layout::Rect;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

/// How long bars grow.
const GROWTH: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    Today,
    /// Today and the six days before.
    #[default]
    Week,
    All,
}

/// What the rows are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Tasks,
    Milestones,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    List,
    Map,
}

/// One cent, in millionths of a dollar.
const CENT: u64 = 10_000;

/// What charts, sums and the order of rows are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// New context and output.
    Tokens,
    WithCached,
    /// Millionths of a dollar.
    Dollars,
}

impl Measure {
    /// Whether an amount is so small that it looks like nothing.
    pub fn is_nothing(self, amount: u64) -> bool {
        match self {
            Self::Tokens | Self::WithCached => amount == 0,
            Self::Dollars => amount < CENT,
        }
    }

    /// An amount in a few characters, such as "326k" or "$1.20".
    pub fn short(self, amount: u64) -> String {
        const DOLLARS: u64 = 100 * CENT;
        match self {
            Self::Tokens | Self::WithCached => short(amount),
            // The cents say nothing any more, and there is little room.
            Self::Dollars if amount >= 100 * DOLLARS - CENT / 2 => {
                format!("${}", short((amount + DOLLARS / 2) / DOLLARS))
            }
            Self::Dollars => self.exact(amount),
        }
    }

    /// An amount with all its digits, such as "326,104" or "$1,204.50".
    pub fn exact(self, amount: u64) -> String {
        match (self, amount) {
            (Self::Tokens | Self::WithCached, _) => exact(amount),
            (Self::Dollars, 1..CENT) => "<$0.01".into(),
            (Self::Dollars, _) => {
                let cents = (amount + CENT / 2) / CENT;
                format!("${}.{:02}", exact(cents / 100), cents % 100)
            }
        }
    }

    /// The top of an axis for this amount. It and its half are round.
    pub fn axis(self, most: u64) -> u64 {
        match self {
            Self::Tokens | Self::WithCached => axis(most),
            // There is nothing between two cents.
            Self::Dollars => axis(most.max(2 * CENT)),
        }
    }

    /// A number of the axis in at most four characters, such as "$20" or "50\u{a2}".
    pub fn mark(self, amount: u64) -> String {
        match (self, amount / CENT) {
            (Self::Tokens | Self::WithCached, _) => short(amount),
            (Self::Dollars, 0) => "$0".into(),
            (Self::Dollars, cents @ 1..100) => format!("{cents}\u{a2}"),
            (Self::Dollars, cents) => format!("${}", short(cents / 100)),
        }
    }
}

/// What some runs used together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sum {
    /// New input, and what was written to the cache.
    pub new: u64,
    pub output: u64,
    pub cached: u64,
    /// Millionths of a dollar.
    pub micro_usd: u64,
    /// Runs without an agent, such as most merges, do not count.
    pub runs: usize,
    /// Runs that used more tokens than this, or nobody knows how many.
    pub unclear_tokens: usize,
    /// Ended runs whose cost is not known.
    pub unclear_costs: usize,
    /// Runs that go on. Their tokens and costs are known at the end.
    pub running: usize,
    pub steps: u64,
    /// Ended runs whose steps are not known.
    pub unclear_steps: usize,
}

impl Sum {
    fn of(run: &TokenRun) -> Self {
        let mut sum = Self {
            runs: 1,
            ..Self::default()
        };
        match &run.tokens {
            RunTokens::Running => sum.running = 1,
            RunTokens::Unknown => sum.unclear_tokens = 1,
            RunTokens::NoAgent => sum.runs = 0,
            RunTokens::Known {
                models,
                is_incomplete,
            } => {
                for one in models {
                    let tokens = one.tokens;
                    sum.new = sum.new.saturating_add(tokens.input);
                    sum.new = sum.new.saturating_add(tokens.cache_write);
                    sum.output = sum.output.saturating_add(tokens.output);
                    sum.cached = sum.cached.saturating_add(tokens.cache_read);
                }
                sum.unclear_tokens = usize::from(*is_incomplete);
            }
        }
        match run.cost {
            Cost::Reported { micro_usd } => sum.micro_usd = micro_usd,
            Cost::Unknown => sum.unclear_costs = 1,
            Cost::Running | Cost::NoAgent => {}
        }
        match run.steps {
            Some(steps) => sum.steps = steps,
            None if sum.runs > 0 && sum.running == 0 => sum.unclear_steps = 1,
            None => {}
        }
        sum
    }

    pub fn add(&mut self, other: Self) {
        self.new = self.new.saturating_add(other.new);
        self.output = self.output.saturating_add(other.output);
        self.cached = self.cached.saturating_add(other.cached);
        self.micro_usd = self.micro_usd.saturating_add(other.micro_usd);
        self.runs += other.runs;
        self.unclear_tokens += other.unclear_tokens;
        self.unclear_costs += other.unclear_costs;
        self.running += other.running;
        self.steps = self.steps.saturating_add(other.steps);
        self.unclear_steps += other.unclear_steps;
    }

    /// The parts of a bar. Claude does not say how a cost is divided.
    pub fn parts(self, measure: Measure) -> [u64; 3] {
        match measure {
            Measure::Tokens => [self.new, self.output, 0],
            Measure::WithCached => [self.new, self.output, self.cached],
            Measure::Dollars => [self.micro_usd, 0, 0],
        }
    }

    /// What charts and the order of rows are about.
    pub fn size(self, measure: Measure) -> u64 {
        self.parts(measure).into_iter().fold(0, u64::saturating_add)
    }

    /// How many ended runs used more than this. A cost can be known without the tokens, and the
    /// other way around.
    pub fn unclear(self, measure: Measure) -> usize {
        match measure {
            Measure::Tokens | Measure::WithCached => self.unclear_tokens,
            Measure::Dollars => self.unclear_costs,
        }
    }

    /// Whether the real numbers are higher.
    pub fn is_minimum(self, measure: Measure) -> bool {
        self.unclear(measure) + self.running > 0
    }

    pub fn has_minimum_steps(self) -> bool {
        self.unclear_steps + self.running > 0
    }
}

/// What tokens were spent on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Of {
    Planner,
    /// Several if one worker did them together.
    Tasks(Vec<TaskId>),
    /// Commits of the main branch, and attempts of which nobody knows the task any more.
    Other,
    /// All tasks of a milestone, or those without one.
    Milestone(Option<MilestoneId>),
    /// Groups whose tasks are in several milestones.
    Several,
}

impl Of {
    fn run(run: &TokenRun) -> Self {
        if matches!(run.purpose, Purpose::Planning | Purpose::Handover) {
            return Self::Planner;
        }
        let tasks: BTreeSet<_> = run.tasks.iter().copied().collect();
        match tasks.is_empty() {
            true => Self::Other,
            false => Self::Tasks(tasks.into_iter().collect()),
        }
    }

    /// The milestone in which the tasks are now. Everything else stays what it is.
    pub fn milestone(&self, graph: &Graph) -> Self {
        let Self::Tasks(tasks) = self else {
            return self.clone();
        };
        let milestone = |task: &TaskId| graph.task(*task).and_then(|task| task.milestone);
        let milestones: BTreeSet<_> = tasks.iter().map(milestone).collect();
        match milestones.len() {
            1 => Self::Milestone(milestones.into_iter().next().flatten()),
            _ => Self::Several,
        }
    }

    /// Whether it consists of rows of its own.
    pub fn has_tasks(&self) -> bool {
        matches!(self, Self::Milestone(_) | Self::Several)
    }
}

/// A run with everything that does not change any more.
#[derive(Debug)]
pub struct Used {
    pub of: Of,
    pub sum: Sum,
    pub run: TokenRun,
    date: Date,
    hour: i8,
}

/// The numbers of a project.
#[derive(Debug, Default)]
pub struct Numbers {
    pub used: Vec<Used>,
    /// Also of tasks that are not in the plan any more.
    pub titles: HashMap<TaskId, String>,
    /// How many older runs are missing.
    pub left_out: usize,
}

impl Numbers {
    pub fn new(spending: Spending, zone: &TimeZone) -> Self {
        let used = spending.runs.into_iter().filter_map(|run| {
            let sum = Sum::of(&run);
            let start = Timestamp::from_millisecond(run.started_at).unwrap_or_default();
            let start = start.to_zoned(zone.clone());
            (sum.runs > 0).then(|| Used {
                of: Of::run(&run),
                sum,
                run,
                date: start.date(),
                hour: start.hour(),
            })
        });
        Self {
            used: used.collect(),
            titles: spending.titles.into_iter().collect(),
            left_out: spending.left_out,
        }
    }

    /// The runs that began in a period.
    pub fn within(&self, period: Period, today: Date) -> Vec<&Used> {
        let first = match period {
            Period::Today => today,
            Period::Week => today.saturating_sub(6.days()),
            Period::All => Date::MIN,
        };
        let used = self.used.iter();
        used.filter(|one| one.date >= first).collect()
    }
}

pub fn total(used: &[&Used]) -> Sum {
    let mut sum = Sum::default();
    used.iter().for_each(|one| sum.add(one.sum));
    sum
}

/// The kinds of work, in the order of [`kinds`].
pub const KINDS: [&str; 4] = ["Work", "Planning", "Reviews", "Other"];

pub fn kinds(used: &[&Used]) -> [Sum; 4] {
    let mut sums = [Sum::default(); 4];
    for one in used {
        let kind = match one.run.purpose {
            Purpose::Work => 0,
            Purpose::Planning | Purpose::Handover => 1,
            Purpose::Review => 2,
            Purpose::Check | Purpose::Merge => 3,
        };
        sums[kind].add(one.sum);
    }
    sums
}

/// Whole percents that are 100 together.
pub fn percents<const N: usize>(sizes: [u64; N]) -> [u64; N] {
    let total: u128 = sizes.iter().map(|size| u128::from(*size)).sum();
    if total == 0 {
        return [0; N];
    }
    let exact = sizes.map(|size| u128::from(size) * 100);
    let mut percents = exact.map(|size| (size / total) as u64);
    let mut order: [usize; N] = std::array::from_fn(|index| index);
    order.sort_by_key(|index| std::cmp::Reverse(exact[*index] % total));
    let missing = 100 - percents.iter().sum::<u64>();
    for index in order.into_iter().take(missing as usize) {
        percents[index] += 1;
    }
    percents
}

/// A column of the chart over time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// What is below it, and the same if there is more room.
    pub short: String,
    pub long: String,
    /// What it is about, such as "Thu 24 Dec".
    pub name: String,
    pub sum: Sum,
}

/// The columns of a period, also those without runs. There are at most `most`, but always the hours
/// of a day and the days of a week.
pub fn columns(used: &[&Used], period: Period, today: Date, most: usize) -> Vec<Column> {
    if period == Period::Today {
        let hours = (0..24).map(|hour| {
            let here = used.iter().filter(|one| one.hour == hour);
            Column {
                short: hour.to_string(),
                long: format!("{hour}:00"),
                name: format!("{hour}:00 to {}:00", hour + 1),
                sum: total(&here.copied().collect::<Vec<_>>()),
            }
        });
        return hours.collect();
    }
    let dates = || used.iter().map(|one| one.date);
    let last = dates().max().unwrap_or(today).max(today);
    let mut first = match period {
        Period::All => dates().min().unwrap_or(today),
        _ => today.saturating_sub(6.days()),
    };
    let days = |first: Date| (last - first).get_days() as usize + 1;
    let mut size = 1;
    if period == Period::All && days(first) > most.max(1) {
        first = first.saturating_sub(i64::from(first.weekday().to_monday_zero_offset()).days());
        // Usually one week, and more only after years.
        size = 7 * days(first).div_ceil(7).div_ceil(most.max(1));
    }
    let mut sums = vec![Sum::default(); days(first).div_ceil(size)];
    for one in used {
        sums[(one.date - first).get_days() as usize / size].add(one.sum);
    }
    let columns = sums.into_iter().enumerate().map(|(index, sum)| {
        let start = first.saturating_add(((index * size) as i64).days());
        let end = start.saturating_add((size as i64 - 1).days());
        let long = start.strftime("%-d %b").to_string();
        let year = if start.year() == today.year() {
            ""
        } else {
            " %Y"
        };
        Column {
            short: match size {
                1 => start.day().to_string(),
                _ => long.clone(),
            },
            long,
            name: match size {
                1 => start.strftime(&format!("%a %-d %b{year}")).to_string(),
                _ => {
                    let end = end.strftime(&format!("%-d %b{year}")).to_string();
                    format!("{} to {end}", start.strftime("%-d %b"))
                }
            },
            sum,
        }
    });
    columns.collect()
}

/// The top of an axis for this number. It and its half are round.
pub fn axis(most: u64) -> u64 {
    let mut unit = 1_u64;
    loop {
        for step in [2, 4, 6, 8, 10] {
            let top = unit.saturating_mul(step);
            if top >= most {
                return top;
            }
        }
        unit = unit.saturating_mul(10);
    }
}

/// How the cells of a bar are filled, from its start: the index of a part, and how many eighths of
/// the cell. `scale` fills all cells. `grown` is 1 when the bar has its size.
pub fn bar(parts: [u64; 3], scale: u64, cells: usize, grown: f32) -> Vec<(usize, u8)> {
    let size = parts.into_iter().fold(0, u64::saturating_add);
    if size == 0 || scale == 0 {
        return Vec::new();
    }
    let full = size as f64 / scale as f64 * cells as f64;
    // Something is never drawn as nothing.
    let eighths = (full * f64::from(grown) * 8.0).round().max(1.0) as usize;
    let eighths = eighths.min(cells * 8);
    let part = |cell: usize| {
        let mut here = (cell as f64 + 0.5) / full * size as f64;
        let part = parts.iter().position(|part| {
            here -= *part as f64;
            here < 0.0
        });
        // The middle of the last cell can be behind the end.
        part.or_else(|| parts.iter().rposition(|part| *part > 0))
            .unwrap_or(0)
    };
    let cells = (0..eighths.div_ceil(8)).map(|cell| {
        let filled = (eighths - cell * 8).min(8) as u8;
        (part(cell), filled)
    });
    cells.collect()
}

/// A row of the list, or a rectangle of the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub of: Of,
    pub sum: Sum,
    /// How many tasks used something.
    pub tasks: usize,
}

/// The sums of everything that `name` puts together, the largest first.
pub fn rows(used: &[&Used], measure: Measure, name: impl Fn(&Of) -> Of) -> Vec<Row> {
    let mut sums: HashMap<&Of, Sum> = HashMap::new();
    for one in used {
        sums.entry(&one.of).or_default().add(one.sum);
    }
    let mut rows: Vec<(Row, BTreeSet<TaskId>)> = Vec::new();
    let mut sums: Vec<_> = sums.into_iter().collect();
    sums.sort_by_key(|(of, _)| *of);
    for (of, sum) in sums {
        let tasks = match of {
            Of::Tasks(tasks) => tasks.as_slice(),
            _ => &[],
        };
        let of = name(of);
        match rows.iter_mut().find(|(row, _)| row.of == of) {
            Some((row, known)) => {
                row.sum.add(sum);
                known.extend(tasks);
            }
            None => rows.push((Row { of, sum, tasks: 0 }, tasks.iter().copied().collect())),
        }
    }
    let rows = rows.into_iter().map(|(row, tasks)| Row {
        tasks: tasks.len(),
        ..row
    });
    let mut rows: Vec<_> = rows.collect();
    rows.sort_by(|one, other| {
        let size = |row: &Row| row.sum.size(measure);
        size(other)
            .cmp(&size(one))
            .then_with(|| one.of.cmp(&other.of))
    });
    rows
}

/// A number in a few characters, such as "326k" or "1.6M".
pub fn short(number: u64) -> String {
    let mut value = number as f64;
    if number < 1000 {
        return number.to_string();
    }
    for unit in ["k", "M", "G", "T", "P"] {
        value /= 1000.0;
        if value < 9.95 {
            let text = format!("{value:.1}");
            return format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text));
        }
        if value < 999.5 {
            return format!("{value:.0}{unit}");
        }
    }
    format!("{value:.0}P")
}

/// A number with all its digits, such as "326,104".
pub fn exact(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The request for the numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Request {
    #[default]
    None,
    /// It is on its way, and has no number yet.
    Sent,
    Waits(u64),
}

/// A rectangle of the map as it was drawn. What is too small is in one together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub area: Rect,
    pub of: Vec<Of>,
    /// The milestone around it, if the map shows milestones.
    pub within: Option<Of>,
}

/// The view while it is open, and what the user chose in it, which stays when it is closed.
#[derive(Debug, Default)]
pub struct Spent {
    is_open: bool,
    pub numbers: Option<Numbers>,
    /// Why the numbers did not arrive.
    pub problem: Option<String>,
    request: Request,
    /// Something was used since the last request.
    is_old: bool,
    pub period: Period,
    pub by: By,
    pub shape: Shape,
    /// It has no meaning in dollars, but comes back with the tokens.
    pub with_cached: bool,
    pub in_dollars: bool,
    /// The milestone whose tasks are shown.
    pub within: Option<Of>,
    /// What the runs are shown of.
    pub details: Option<Of>,
    /// What fills the context of an agent, instead of the runs.
    pub context: Option<Context>,
    pub selected: Option<Of>,
    /// The chosen column of the chart.
    pub column: Option<usize>,
    /// The first visible row, and that of the details.
    pub top: Cell<usize>,
    pub details_top: Cell<usize>,
    /// The next drawing has to show the selected row.
    pub reveal: Cell<bool>,
    /// What the last drawing had.
    pub tiles: RefCell<Vec<Tile>>,
    pub columns: Cell<usize>,
    has_changed: Cell<bool>,
    growth: Cell<Option<Movement>>,
}

impl Spent {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self) {
        self.is_open = true;
        self.is_old = true;
        self.problem = None;
        self.within = None;
        self.details = None;
        self.context = None;
        self.column = None;
        self.top.set(0);
        self.grow();
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.context = None;
    }

    pub fn measure(&self) -> Measure {
        match (self.in_dollars, self.with_cached) {
            (true, _) => Measure::Dollars,
            (false, true) => Measure::WithCached,
            (false, false) => Measure::Tokens,
        }
    }

    /// The bars grow from nothing with the next drawing.
    pub fn grow(&self) {
        self.has_changed.set(true);
    }

    /// The part of their size that all bars have in this frame.
    pub fn grown(&self, animations: &Animations) -> f32 {
        let has_changed = self.has_changed.take();
        let Some(now) = animations.now() else {
            self.growth.set(None);
            return 1.0;
        };
        if has_changed {
            self.growth.set(Some(Movement::new(0.0, 1.0, now, GROWTH)));
        }
        let growth = self.growth.get().filter(|growth| !growth.is_over(now));
        self.growth.set(growth);
        growth.map_or(1.0, |growth| {
            growth.request(animations);
            growth.at(now)
        })
    }

    /// Something ended, so there are new numbers.
    pub fn changed(&mut self) {
        self.is_old = true;
        if let Some(context) = &mut self.context {
            context.changed();
        }
    }

    /// Whether to ask for the numbers now. There is only one request at a time.
    pub fn asks(&mut self) -> bool {
        let asks = self.is_open && self.is_old && self.request == Request::None;
        if asks {
            self.request = Request::Sent;
            self.is_old = false;
        }
        asks
    }

    /// The request got this number, or could not be sent.
    pub fn requested(&mut self, request: Option<u64>) {
        self.request = request.map_or(Request::None, Request::Waits);
    }

    /// The daemon went away, and the answer with it.
    pub fn disconnected(&mut self) {
        self.request = Request::None;
        self.is_old = true;
        if let Some(context) = &mut self.context {
            context.disconnected();
        }
    }

    /// The first visible line of what the details show.
    pub fn details_line(&self) -> &Cell<usize> {
        match &self.context {
            Some(context) => &context.top,
            None => &self.details_top,
        }
    }

    /// Whether this answers the request for the numbers.
    pub fn answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        if self.request != Request::Waits(request) {
            return false;
        }
        self.request = Request::None;
        self.problem = problem.map(str::to_owned);
        true
    }

    pub fn arrived(&mut self, spending: Spending, zone: &TimeZone) {
        if self.numbers.is_none() {
            self.grow();
        }
        self.numbers = Some(Numbers::new(spending, zone));
    }
}

#[cfg(test)]
pub mod tests;
