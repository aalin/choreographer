//! The view of the tokens and dollars that were used, with its charts. `usage.rs` calculates what
//! they show.
//!
//! Charts are drawn with block characters. The widgets of ratatui have no stacked columns, and do
//! not say where a click hits a column. Each part has a filling of its own, so that the charts can
//! be read without colors.

mod context;

use super::style::{self, CURRENT};
use super::{Hint, cut, draw_keys, draw_scrollbar, model, wrap};
use crate::app::App;
use crate::app::scrollbars::Scrolled;
use crate::app::usage::Spot;
use crate::mouse::{Area, Target};
use crate::theme::{self, Color};
use crate::usage::{
    self, By, Column, KINDS, Measure, Of, Period, Row, Shape, Sum, Tile, Used, bar, exact, map,
    percents, short, total,
};
use choreographer_core::graph::listed;
use choreographer_core::usage::Purpose;
use jiff::Timestamp;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// New context, output and cached: the fillings, colors and names.
const FILLINGS: [&str; 3] = ["\u{2588}", "\u{2593}", "\u{2591}"];
const TOKENS: [Color; 3] = [theme::NEW_CONTEXT, theme::OUTPUT, theme::CACHED];
const NAMES: [&str; 3] = ["new context", "output", "cached"];
/// What dollars are, because they look like a bill.
const DOLLARS: &str = "List prices reported by Claude. With a subscription, this is not your bill.";
/// The same for the kinds of work.
const KIND_FILLINGS: [&str; 4] = ["\u{2588}", "\u{2593}", "\u{2592}", "\u{2591}"];
/// The ends of bars, in eighths of a cell.
const LYING: [&str; 7] = [
    "\u{258f}", "\u{258e}", "\u{258d}", "\u{258c}", "\u{258b}", "\u{258a}", "\u{2589}",
];
const STANDING: [&str; 7] = [
    "\u{2581}", "\u{2582}", "\u{2583}", "\u{2584}", "\u{2585}", "\u{2586}", "\u{2587}",
];
/// No column of the chart is wider.
const WIDE: u16 = 12;
/// The numbers of the axis, and its line.
const AXIS: u16 = 6;
/// The smallest rectangle of the map in which something can be read.
const LEAST_TILE: (u16, u16) = (9, 2);

/// Gives out the rows of an area from the top.
struct Rows {
    area: Rect,
}

impl Rows {
    fn next(&mut self, height: u16) -> Rect {
        let height = height.min(self.area.height);
        let row = Rect {
            height,
            ..self.area
        };
        self.area.y += height;
        self.area.height -= height;
        row
    }
}

pub fn draw_usage(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let pane = Style::new().bg(theme::PANE).fg(theme::TEXT);
    frame.buffer_mut().set_style(area, pane);
    app.hits.borrow_mut().add_area(area, Area::Usage);
    app.spent.tiles.borrow_mut().clear();
    app.spent.columns.set(0);
    // The first and last two columns stay free, also for the scrollbar.
    let inner = Rect {
        x: area.x + 2.min(area.width),
        width: area.width.saturating_sub(4),
        height: area.height.saturating_sub(1),
        ..area
    };
    let mut rows = Rows { area: inner };
    draw_title(frame, app, rows.next(1));
    let Some(numbers) = &app.spent.numbers else {
        let text = match &app.spent.problem {
            Some(problem) => format!("The numbers cannot be read: {problem}"),
            None => "Loading the numbers\u{2026}".into(),
        };
        rows.next(1);
        draw_text(frame, &text, rows.area);
        draw_keys(frame, app, area, area.width, &[("u", "close")]);
        return;
    };
    let used = app.used();
    if let (Some(of), Some(context)) = (&app.spent.details, &app.spent.context) {
        context::draw(frame, app, of, context, rows.area);
    } else if used.is_empty() {
        let text = match numbers.used.is_empty() {
            true => {
                "No agent has run yet. This shows what tokens were used for after the first run."
            }
            false => "No agent ran in this time.",
        };
        rows.next(1);
        draw_text(frame, text, rows.area);
    } else if let Some(of) = &app.spent.details {
        draw_details(frame, app, &used, of, rows.area);
    } else {
        draw_overview(frame, app, &used, rows);
    }
    draw_keys(frame, app, area, area.width, &hints(app));
}

fn draw_text(frame: &mut Frame<'_>, text: &str, area: Rect) {
    for (row, line) in area.rows().zip(wrap(text, area.width.into())) {
        frame.render_widget(Line::from(line.fg(theme::SECONDARY)), row);
    }
}

/// The keys of the view, the most important first.
pub fn hints(app: &App) -> Vec<Hint> {
    let spent = &app.spent;
    let unit = match spent.in_dollars {
        true => ("$", "tokens"),
        false => ("$", "dollars"),
    };
    if spent.details.is_some() {
        let task = app.used_task().map(|_| ("enter", "open task"));
        let mut hints: Vec<_> = task.into_iter().collect();
        match &spent.context {
            Some(context) if context.others() != (false, false) => {
                hints.push(("[ or ]", "other session"));
            }
            None if app.context_of().is_some() => hints.push(("f", "what fills the context")),
            _ => {}
        }
        hints.extend([("esc", "back"), ("u", "close")]);
        if spent.context.is_none() {
            hints.push(unit);
        }
        return hints;
    }
    let mut hints = vec![("enter", "show")];
    if spent.within.is_some() {
        hints.push(("esc", "back"));
    }
    hints.push(("u", "close"));
    if spent.columns.get() > 0 {
        hints.push(("[ or ]", "exact numbers"));
    }
    hints.push(match spent.by {
        By::Tasks => ("s", "milestones"),
        By::Milestones => ("s", "tasks"),
    });
    hints.push(match spent.shape {
        Shape::List => ("g", "map"),
        Shape::Map => ("g", "list"),
    });
    hints.push(unit);
    hints
}

/// Draws a button if it fits, and returns where the next one starts.
fn draw_button(
    frame: &mut Frame<'_>,
    app: &App,
    (x, line): (u16, Rect),
    button: Vec<Span<'static>>,
    target: Target,
) -> u16 {
    let width = style::width(&button);
    if x + width > line.right() || line.is_empty() {
        return x;
    }
    let place = Rect::new(x, line.y, width, 1);
    frame.render_widget(Line::from(button), place);
    app.hits.borrow_mut().add(place, target);
    x + width + 1
}

/// A tab that shows its key as long as it is not the open one.
fn switch(key: &str, name: &str, is_current: bool) -> Vec<Span<'static>> {
    style::switch(Some(key).filter(|_| !is_current), name, is_current)
}

fn draw_title(frame: &mut Frame<'_>, app: &App, line: Rect) {
    let mut x = line.x;
    if line.width >= 60 {
        frame.render_widget("Usage".fg(theme::HEADING).bold(), line);
        x += 7;
    }
    if app.spent.context.is_some() {
        // The rest is about the runs.
        return;
    }
    for (key, name, period) in [
        ("d", "Today", Period::Today),
        ("w", "7 days", Period::Week),
        ("a", "All", Period::All),
    ] {
        let button = switch(key, name, app.spent.period == period);
        let target = Target::Usage(Spot::Period(period));
        x = draw_button(frame, app, (x, line), button, target);
    }
    let mut buttons = Vec::new();
    for (name, in_dollars) in [("Tokens", false), ("Dollars", true)] {
        let button = style::toggle("$", name, app.spent.in_dollars == in_dollars);
        buttons.push((button, Target::Usage(Spot::Dollars(in_dollars))));
    }
    // It has no meaning for dollars, and needs more room than is left in a narrow window.
    let name = match app.spent.with_cached {
        true => "Cached included",
        false => "Include cached",
    };
    let cached = style::toggle("c", name, app.spent.with_cached);
    let width = |buttons: &[(Vec<Span<'static>>, Target)]| -> u16 {
        let widths = buttons.iter().map(|(button, _)| style::width(button) + 1);
        widths.sum()
    };
    let room = (line.right() + 1).saturating_sub(x);
    if !app.spent.in_dollars && width(&buttons) + style::width(&cached) < room {
        buttons.insert(0, (cached, Target::Key(KeyCode::Char('c').into())));
    }
    x = x.max((line.right() + 1).saturating_sub(width(&buttons)));
    for (button, target) in buttons {
        x = draw_button(frame, app, (x, line), button, target);
    }
}

/// A number that can be too low, or is not known at all.
fn at_least(number: u64, sum: Sum, measure: Measure) -> String {
    match (measure.is_nothing(number), sum.is_minimum(measure)) {
        (true, true) if sum.unclear(measure) == 0 => "running".into(),
        (true, true) => "unknown".into(),
        (false, true) => format!("\u{2265} {}", measure.short(number)),
        (_, false) => measure.short(number),
    }
}

fn steps(sum: Sum) -> String {
    match (sum.steps, sum.has_minimum_steps()) {
        (0, true) => "?".into(),
        (steps, true) => format!("\u{2265} {}", exact(steps)),
        (steps, false) => exact(steps),
    }
}

fn counted(count: usize, what: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{} {what}{plural}", exact(count as u64))
}

fn counted_steps(sum: Sum) -> String {
    let plural = if (sum.steps, sum.has_minimum_steps()) == (1, false) {
        ""
    } else {
        "s"
    };
    format!("{} step{plural}", steps(sum))
}

/// The numbers with their names: the three kinds of tokens, or the cost.
fn amounts(sum: Sum, measure: Measure) -> Vec<(u64, &'static str)> {
    match measure {
        Measure::Dollars => vec![(sum.micro_usd, "at list prices")],
        Measure::Tokens | Measure::WithCached => [sum.new, sum.output, sum.cached]
            .into_iter()
            .zip(NAMES)
            .collect(),
    }
}

/// The color of a part of a bar.
fn color(part: usize, measure: Measure) -> Color {
    match measure {
        Measure::Dollars => theme::COST,
        Measure::Tokens | Measure::WithCached => TOKENS[part],
    }
}

/// The numbers with their fillings, which explain the charts, too.
fn draw_sum(frame: &mut Frame<'_>, sum: Sum, measure: Measure, line: Rect) {
    let mut spans = Vec::new();
    for (index, (number, name)) in amounts(sum, measure).into_iter().enumerate() {
        spans.extend([
            FILLINGS[index].fg(color(index, measure)),
            format!(" {}", at_least(number, sum, measure)).bold(),
            format!(" {name}   ").fg(theme::SECONDARY),
        ]);
    }
    let rest = [counted(sum.runs, "run"), counted_steps(sum)];
    for text in rest {
        let width: usize = spans.iter().map(Span::width).sum();
        if width + text.len() <= line.width.into() {
            spans.push(format!("{text}   ").fg(theme::SECONDARY));
        }
    }
    frame.render_widget(Line::from(spans), line);
}

/// What the numbers leave out, in at most two sentences.
fn notes(app: &App, sum: Sum) -> Vec<String> {
    let mut notes = Vec::new();
    let mut runs = Vec::new();
    let measure = app.spent.measure();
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
    let numbers = app.spent.numbers.as_ref();
    let left_out = numbers.map_or(0, |numbers| numbers.left_out);
    if left_out > 0 && app.spent.period == Period::All {
        let runs = counted(left_out, "older run");
        notes.push(format!(
            "{runs} are not included, because there are too many"
        ));
    }
    if app.spent.problem.is_some() {
        notes.push("The newest numbers cannot be read, so these are older".into());
    }
    notes
}

fn draw_notes(frame: &mut Frame<'_>, notes: Vec<String>, rows: &mut Rows) {
    for note in notes {
        let line = rows.next(1);
        let note = cut(&note, line.width.into());
        frame.render_widget(Line::from(note.fg(theme::WARNING)), line);
    }
}

/// Says what the dollars are, unless the window is so low that this would hide something else.
fn draw_dollars(frame: &mut Frame<'_>, app: &App, height: u16, rows: &mut Rows) {
    if app.spent.in_dollars && height >= 16 {
        let line = rows.next(1);
        let text = cut(DOLLARS, line.width.into());
        frame.render_widget(text.fg(theme::SECONDARY), line);
    }
}

fn draw_overview(frame: &mut Frame<'_>, app: &App, used: &[&Used], mut rows: Rows) {
    let height = rows.area.height;
    let sum = total(used);
    let grown = app.spent.grown(&app.animations);
    let space = u16::from(height >= 26);
    rows.next(space);
    draw_sum(frame, sum, app.spent.measure(), rows.next(1));
    draw_dollars(frame, app, height, &mut rows);
    draw_notes(frame, notes(app, sum), &mut rows);
    if height >= 14 {
        rows.next(space);
        // Its title and the names of the columns take two more.
        let columns = (height / 4).clamp(3, 12);
        draw_chart(frame, app, used, grown, rows.next(columns + 2));
    }
    if height >= 10 {
        rows.next(space);
        draw_kinds(frame, app, used, grown, rows.next(2));
    }
    rows.next(space);
    draw_switches(frame, app, rows.next(1));
    if let Some(within) = &app.spent.within {
        let (_, title) = names(app, within);
        let text = format!("{CURRENT} {title}");
        let line = rows.next(1);
        let text = cut(&text, line.width.into());
        frame.render_widget(Line::from(text.fg(theme::HEADING).bold()), line);
    }
    match app.spent.shape {
        Shape::List => draw_list(frame, app, &app.used_rows(used), grown, rows.area),
        Shape::Map => draw_map(frame, app, used, rows.area),
    }
}

fn draw_switches(frame: &mut Frame<'_>, app: &App, line: Rect) {
    let mut x = line.x;
    for (name, by) in [("Tasks", By::Tasks), ("Milestones", By::Milestones)] {
        let is_current = app.spent.by == by;
        let target = Target::Usage(Spot::By(by));
        x = draw_button(frame, app, (x, line), switch("s", name, is_current), target);
    }
    let shapes = [("List", Shape::List), ("Map", Shape::Map)];
    let buttons = shapes.map(|(name, shape)| {
        let button = switch("g", name, app.spent.shape == shape);
        (button, Target::Usage(Spot::Shape(shape)))
    });
    let width: u16 = buttons
        .iter()
        .map(|(button, _)| style::width(button) + 1)
        .sum();
    x = x.max((line.right() + 1).saturating_sub(width));
    for (button, target) in buttons {
        x = draw_button(frame, app, (x, line), button, target);
    }
}

/// The exact numbers of a column, as far as they fit.
fn column_numbers(column: &Column, measure: Measure, width: usize) -> String {
    let sum = column.sum;
    let numbers = amounts(sum, measure).into_iter().map(|(number, name)| {
        let number = match (measure.is_nothing(number), sum.is_minimum(measure)) {
            (true, true) => "unknown".into(),
            (false, true) => format!("\u{2265} {}", measure.exact(number)),
            (_, false) => measure.exact(number),
        };
        format!("{number} {name}")
    });
    let text = numbers.collect::<Vec<_>>().join(", ");
    let text = format!("{CURRENT} {}: {text}", column.name);
    let whole = format!("{text}, {}", counted(sum.runs, "run"));
    if Span::raw(&whole).width() <= width {
        return whole;
    }
    cut(&text, width)
}

fn draw_chart(frame: &mut Frame<'_>, app: &App, used: &[&Used], grown: f32, area: Rect) {
    if area.height < 4 || area.width < AXIS + 24 {
        return;
    }
    let measure = app.spent.measure();
    let plot = Rect {
        x: area.x + AXIS,
        y: area.y + 1,
        width: area.width - AXIS,
        height: area.height - 2,
    };
    let columns = usage::columns(
        used,
        app.spent.period,
        app.today(),
        usize::from(plot.width / 3),
    );
    let count = columns.len() as u16;
    app.spent.columns.set(columns.len());
    let chosen = app.spent.column.map(|column| column.min(columns.len() - 1));

    let title = match measure {
        Measure::WithCached => "Over time, with cached",
        Measure::Tokens | Measure::Dollars => "Over time",
    };
    let line = Rect { height: 1, ..area };
    let numbers = chosen.map(|index| {
        // Without the title, all numbers fit into a narrow window.
        let room = usize::from(line.width);
        let beside = column_numbers(&columns[index], measure, usize::MAX);
        let width = Span::raw(&beside).width();
        match width + title.len() + 3 <= room {
            true => format!("{title}   {beside}"),
            false => column_numbers(&columns[index], measure, room),
        }
    });
    let text = numbers.unwrap_or_else(|| title.into());
    frame.render_widget(Line::from(text.fg(theme::HEADING).bold()), line);

    let sizes = columns.iter().map(|column| column.sum.size(measure));
    let top = measure.axis(sizes.max().unwrap_or(0));
    draw_axis(frame, (measure, top), area, plot);

    let slot = (plot.width / count).clamp(1, WIDE);
    let gap = (slot / 4).max(1).min(slot - 1);
    let mut free = plot.x;
    for (index, column) in columns.iter().enumerate() {
        let x = plot.x + index as u16 * slot;
        let is_chosen = chosen == Some(index);
        // The name below belongs to the button.
        let place = Rect::new(x, plot.y, slot, plot.height + 1);
        app.hits
            .borrow_mut()
            .add(place, Target::Usage(Spot::Column(index)));
        if is_chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        draw_column(
            frame,
            column.sum,
            (measure, top, grown),
            Rect::new(x, plot.y, slot - gap, plot.height),
        );
        let name = if slot >= 7 {
            &column.long
        } else {
            &column.short
        };
        let name = match is_chosen {
            true => format!("\u{25b4}{name}"),
            false => name.clone(),
        };
        let width = Span::raw(&name).width() as u16;
        // A long name of a week takes the place of the next ones.
        if x >= free && x + width <= area.right() || is_chosen {
            let line = Rect::new(x, plot.bottom(), width, 1).intersection(area);
            let color = if is_chosen { theme::TEXT } else { theme::QUIET };
            let blank = " ".repeat(usize::from(free.saturating_sub(x)).min(name.len()));
            frame.render_widget(blank, line);
            frame.render_widget(name.fg(color), line);
            free = x + width + 1;
        }
    }
}

fn draw_axis(frame: &mut Frame<'_>, (measure, top): (Measure, u64), area: Rect, plot: Rect) {
    let middle = plot.y + plot.height / 2;
    for y in plot.y..=plot.bottom() {
        // The upper edge of a row is what its number is about.
        let number = match y {
            _ if y == plot.y => Some(top),
            _ if y == middle && plot.height.is_multiple_of(2) => Some(top / 2),
            _ if y == plot.bottom() => Some(0),
            _ => None,
        };
        let (number, sign) = match number {
            Some(number) => (measure.mark(number), "\u{2524}"),
            None => (String::new(), "\u{2502}"),
        };
        let line = Rect::new(area.x, y, AXIS, 1);
        let text = Line::from(vec![
            format!("{number:>4}").fg(theme::QUIET),
            sign.fg(theme::LINE),
        ]);
        frame.render_widget(text, line);
    }
}

fn draw_column(
    frame: &mut Frame<'_>,
    sum: Sum,
    (measure, top, grown): (Measure, u64, f32),
    area: Rect,
) {
    let cells = bar(sum.parts(measure), top, area.height.into(), grown);
    if cells.is_empty() && sum.is_minimum(measure) {
        // Nobody knows how high it is.
        let line = Rect::new(area.x, area.bottom() - 1, area.width, 1);
        frame.render_widget("?".fg(theme::WARNING), line);
    }
    for (index, (part, eighths)) in cells.into_iter().enumerate() {
        let line = Rect::new(area.x, area.bottom() - 1 - index as u16, area.width, 1);
        let symbol = filling(part, eighths, &STANDING);
        let color = color(part, measure);
        frame.render_widget(symbol.repeat(area.width.into()).fg(color), line);
    }
}

fn filling(part: usize, eighths: u8, ends: &[&'static str; 7]) -> &'static str {
    match eighths {
        0 | 8.. => FILLINGS[part],
        _ => ends[usize::from(eighths) - 1],
    }
}

/// A bar that lies, and always has `width` columns.
fn lying(sum: Sum, measure: Measure, scale: u64, width: usize, grown: f32) -> Vec<Span<'static>> {
    let cells = bar(sum.parts(measure), scale, width, grown);
    if cells.is_empty() && sum.is_minimum(measure) {
        return vec![format!("{:<width$}", "?").fg(theme::WARNING)];
    }
    let free = width - cells.len();
    let cells = cells.into_iter();
    let cells =
        cells.map(|(part, eighths)| filling(part, eighths, &LYING).fg(color(part, measure)));
    cells.chain([" ".repeat(free).into()]).collect()
}

fn draw_kinds(frame: &mut Frame<'_>, app: &App, used: &[&Used], grown: f32, area: Rect) {
    if area.height < 2 {
        return;
    }
    let measure = app.spent.measure();
    let sums = usage::kinds(used);
    let sizes = sums.map(|sum| sum.size(measure));
    let all = sizes.into_iter().fold(0, u64::saturating_add);
    let name = "By kind   ";
    let mut spans = vec![name.fg(theme::HEADING).bold()];
    let width = usize::from(area.width).saturating_sub(name.len());
    let visible = (width as f32 * grown).round() as usize;
    let mut before = 0;
    let mut end = 0;
    for (index, size) in sizes.into_iter().enumerate() {
        end += size;
        let until = match all {
            0 => 0,
            _ => (end as f64 / all as f64 * width as f64).round() as usize,
        };
        let until = until.min(visible).max(before);
        let part = KIND_FILLINGS[index].repeat(until - before);
        spans.push(part.fg(theme::KINDS[index]));
        before = until;
    }
    if all == 0 {
        spans.push("unknown".fg(theme::WARNING));
    }
    let line = Rect { height: 1, ..area };
    frame.render_widget(Line::from(spans), line);

    let mut spans = vec![" ".repeat(name.len()).into()];
    for (index, percent) in percents(sizes).into_iter().enumerate() {
        let share = match (sizes[index], percent) {
            (0, _) if sums[index].is_minimum(measure) => "unknown".into(),
            (1.., 0) => "<1%".into(),
            _ => format!("{percent}%"),
        };
        spans.extend([
            KIND_FILLINGS[index].fg(theme::KINDS[index]),
            format!(" {} ", KINDS[index]).fg(theme::SECONDARY),
            format!("{share}   ").into(),
        ]);
    }
    frame.render_widget(
        Line::from(spans),
        Rect {
            y: area.y + 1,
            ..line
        },
    );
}

/// The numbers of the tasks, such as "#5, #6", and a title.
fn names(app: &App, of: &Of) -> (String, String) {
    let title = match of {
        Of::Planner => "Planner".into(),
        Of::Other => "Other work, such as commits of the main branch".into(),
        Of::Several => "Groups with tasks of several milestones".into(),
        Of::Milestone(None) => "No milestone".into(),
        Of::Milestone(Some(id)) => {
            let mut milestones = app.plan.graph.milestones.iter();
            let milestone = milestones.find(|milestone| milestone.id == *id);
            milestone.map_or_else(String::new, |milestone| milestone.title.clone())
        }
        Of::Tasks(tasks) => {
            let numbers: Vec<_> = tasks.iter().map(|task| format!("#{}", task.0)).collect();
            let numbers_of = app.spent.numbers.as_ref();
            let titles = tasks.iter().filter_map(|task| {
                let now = app.plan.graph.task(*task).map(|task| &task.title);
                now.or_else(|| numbers_of?.titles.get(task))
            });
            let titles: Vec<_> = titles.map(String::as_str).collect();
            return (numbers.join(", "), titles.join("; "));
        }
    };
    (String::new(), title)
}

/// The numbers and the title in exactly `width` columns.
fn name(app: &App, of: &Of, width: usize, style: Style) -> Vec<Span<'static>> {
    let (numbers, title) = names(app, of);
    let mut spans = Vec::new();
    let mut left = width;
    if !numbers.is_empty() {
        let numbers = format!("{:<5} ", cut(&numbers, width.saturating_sub(1)));
        left = left.saturating_sub(Span::raw(&numbers).width());
        spans.push(numbers.fg(theme::NUMBER).bold());
    }
    let title = cut(&title, left);
    let free = left.saturating_sub(Span::raw(&title).width());
    spans.extend([Span::styled(title, style), " ".repeat(free).into()]);
    spans
}

fn draw_list(frame: &mut Frame<'_>, app: &App, rows: &[Row], grown: f32, area: Rect) {
    let (count, visible) = (rows.len(), usize::from(area.height));
    let selected = rows
        .iter()
        .position(|row| Some(&row.of) == app.spent.selected.as_ref());
    let mut first = app.spent.top.get().min(count.saturating_sub(visible));
    if app.spent.reveal.take()
        && let Some(selected) = selected
    {
        first = first
            .max((selected + 1).saturating_sub(visible))
            .min(selected);
    }
    app.spent.top.set(first);
    let measure = app.spent.measure();
    let sizes = rows.iter().map(|row| row.sum.size(measure));
    let scale = sizes.max().unwrap_or(0);

    let width = usize::from(area.width);
    let has_milestones = app.spent.by == By::Milestones && app.spent.within.is_none();
    // What is least important is left out first. The details have the steps, too.
    let has_runs = width >= 60;
    let has_tasks = has_milestones && width >= 74;
    let has_steps = width >= if has_milestones { 104 } else { 88 };
    let columns = [(has_runs, 11), (has_tasks, 14), (has_steps, 15)];
    let columns: usize = columns
        .iter()
        .map(|(has, width)| if *has { *width } else { 0 })
        .sum();
    // The mark, and the size with a space on both sides.
    let room = width.saturating_sub(columns + 2 + 10);
    let titles = room / 2;
    let bars = room - titles;
    for (index, (row, line)) in rows.iter().skip(first).zip(area.rows()).enumerate() {
        let index = first + index;
        let is_selected = selected == Some(index);
        let mut style = Style::new();
        if is_selected {
            let selected = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(line, selected);
            style = style.bold();
        }
        let mark = if is_selected { CURRENT } else { " " };
        let mut spans = vec![mark.fg(theme::ACCENT), " ".into()];
        spans.extend(name(app, &row.of, titles, style));
        spans.extend(lying(row.sum, measure, scale, bars, grown));
        let size = at_least(row.sum.size(measure), row.sum, measure);
        spans.push(format!(" {size:>8} ").bold());
        if has_runs {
            let runs = counted(row.sum.runs, "run");
            spans.push(format!("{runs:>10} ").fg(theme::SECONDARY));
        }
        if has_tasks {
            spans.push(format!("{:>13} ", task_count(app, row)).fg(theme::SECONDARY));
        }
        if has_steps {
            spans.push(format!("{:>15}", counted_steps(row.sum)).fg(theme::SECONDARY));
        }
        frame.render_widget(Line::from(spans), line);
        app.hits
            .borrow_mut()
            .add(line, Target::Usage(Spot::Row(index)));
    }
    let lines = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Usage, area, lines);
}

/// How many tasks of a milestone have used tokens.
fn task_count(app: &App, row: &Row) -> String {
    match row.of {
        Of::Milestone(Some(id)) => {
            let tasks = app.plan.graph.tasks.iter();
            let all = tasks.filter(|task| task.milestone == Some(id)).count();
            format!("{} of {}", row.tasks, counted(all, "task"))
        }
        Of::Milestone(None) | Of::Several => counted(row.tasks, "task"),
        _ => String::new(),
    }
}

/// The edge of a rectangle and what is behind its text. A task keeps its color in every period.
fn tile_colors(app: &App, of: &Of, within: Option<&Of>) -> (Color, Color) {
    let index = match within.unwrap_or(of) {
        Of::Planner => return (theme::PLANNER, theme::PLANNER_MESSAGE),
        Of::Other | Of::Several | Of::Milestone(None) => return (theme::QUIET, theme::RAISED),
        Of::Milestone(id) => {
            let mut milestones = app.plan.graph.milestones.iter();
            milestones.position(|one| Some(one.id) == *id).unwrap_or(0)
        }
        Of::Tasks(tasks) => tasks
            .first()
            .map_or(0, |task| task.0.unsigned_abs() as usize),
    };
    theme::TILES[index % theme::TILES.len()]
}

fn draw_map(frame: &mut Frame<'_>, app: &App, used: &[&Used], area: Rect) {
    let rows = app.used_rows(used);
    let measure = app.spent.measure();
    let positive = |rows: &[Row]| {
        let sizes = rows.iter().map(|row| row.sum.size(measure));
        sizes.collect::<Vec<_>>()
    };
    let sizes = positive(&rows);
    if area.height < 4 {
        draw_text(frame, "Make the terminal larger to see the map.", area);
        return;
    }
    // The last line says what has no place, if anything.
    let mut place = area;
    let mut places = map::layout(&sizes, place, LEAST_TILE);
    let shown = |places: &[map::Place]| places.iter().map(|one| one.count).sum::<usize>();
    if shown(&places) < rows.len() {
        place.height -= 1;
        places = map::layout(&sizes, place, LEAST_TILE);
        let missing = &rows[shown(&places)..];
        let mut sum = Sum::default();
        missing.iter().for_each(|row| sum.add(row.sum));
        let size = at_least(sum.size(measure), sum, measure);
        let text = format!(
            "Not on the map, too small or unknown: {} ({size})",
            missing.len()
        );
        let line = Rect::new(area.x, place.bottom(), area.width, 1);
        frame.render_widget(cut(&text, area.width.into()).fg(theme::SECONDARY), line);
    }
    for one in places {
        let here = &rows[one.first..one.first + one.count];
        match here {
            [row] if row.of.has_tasks() => draw_milestone(frame, app, used, row, one.area),
            _ => draw_tile(frame, app, here, app.spent.within.as_ref(), None, one.area),
        }
    }
}

/// Draws a milestone with its tasks inside. Its first line opens it.
fn draw_milestone(frame: &mut Frame<'_>, app: &App, used: &[&Used], row: &Row, area: Rect) {
    let of = &row.of;
    let measure = app.spent.measure();
    let tasks = app.used_tasks(used, of);
    let sizes: Vec<_> = tasks.iter().map(|row| row.sum.size(measure)).collect();
    let inner = Rect {
        y: area.y + 1,
        height: area.height - 1,
        ..area
    };
    let places = map::layout(&sizes, inner, LEAST_TILE);
    if inner.height < LEAST_TILE.1 || places.is_empty() {
        draw_tile(frame, app, std::slice::from_ref(row), None, None, area);
        return;
    }
    let line = Rect { height: 1, ..area };
    let (edge, _) = tile_colors(app, of, None);
    let is_selected = app.spent.selected.as_ref() == Some(of);
    let mark = if is_selected { CURRENT } else { " " };
    let (_, title) = names(app, of);
    let size = at_least(row.sum.size(measure), row.sum, measure);
    let shown: usize = places.iter().map(|one| one.count).sum();
    let hidden = match tasks.len() - shown {
        0 => String::new(),
        hidden => format!(", {hidden} not shown"),
    };
    let text = format!("{mark}{title}  {size}{hidden}");
    let text = cut(&text, line.width.into());
    let mut style = Style::new().fg(edge_text(edge)).bg(theme::PANE).bold();
    if is_selected {
        style = style.bg(theme::SELECTED).fg(theme::TEXT).underlined();
    }
    frame.buffer_mut().set_style(line, style);
    frame.render_widget(Span::styled(text, style), line);
    add_tile(app, line, vec![of.clone()], None);
    for one in places {
        let here = &tasks[one.first..one.first + one.count];
        draw_tile(frame, app, here, Some(of), Some(of), one.area);
    }
}

/// Edges are too dark for small text on some screens.
fn edge_text(edge: Color) -> Color {
    match edge {
        theme::PLANNER => theme::PLANNER,
        _ => theme::HEADING,
    }
}

/// Records what is drawn there, for the keys and the mouse.
fn add_tile(app: &App, area: Rect, of: Vec<Of>, within: Option<Of>) {
    let mut tiles = app.spent.tiles.borrow_mut();
    let target = Target::Usage(Spot::Tile(tiles.len()));
    app.hits.borrow_mut().add(area, target);
    tiles.push(Tile { area, of, within });
}

/// Draws one row as a rectangle, or several small ones together. `color` decides about the color,
/// and `within` is the milestone around it.
fn draw_tile(
    frame: &mut Frame<'_>,
    app: &App,
    rows: &[Row],
    color: Option<&Of>,
    within: Option<&Of>,
    area: Rect,
) {
    let Some(row) = rows.first().filter(|_| !area.is_empty()) else {
        return;
    };
    let is_single = rows.len() == 1;
    let (edge, behind) = match is_single {
        true => tile_colors(app, &row.of, color),
        false => (theme::QUIET, theme::RAISED),
    };
    let selected = app.spent.selected.as_ref();
    let is_selected = rows.iter().any(|row| Some(&row.of) == selected);
    let mut sum = Sum::default();
    rows.iter().for_each(|row| sum.add(row.sum));
    let (numbers, title) = match is_single {
        true => names(app, &row.of),
        false => (String::new(), format!("{} others", rows.len())),
    };

    let behind = if is_selected { theme::SELECTED } else { behind };
    let style = Style::new().bg(behind).fg(theme::TEXT);
    frame.buffer_mut().set_style(area, style);
    // The lines at the left and at the bottom separate it from others without colors, too. That
    // of the selected one is thick on all sides.
    let last = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let bottom = if is_selected { "\u{2584}" } else { "\u{2581}" };
    let line = if is_selected {
        theme::ACCENT
    } else {
        theme::PANE
    };
    frame.render_widget(bottom.repeat(area.width.into()).fg(line), last);
    for y in area.y..area.bottom() {
        let left = if is_selected { "\u{2588}" } else { "\u{258e}" };
        let color = if is_selected { theme::ACCENT } else { edge };
        frame.render_widget(left.fg(color), Rect::new(area.x, y, 1, 1));
        if is_selected {
            let right = Rect::new(area.right() - 1, y, 1, 1);
            frame.render_widget("\u{2590}".fg(color), right);
        }
    }

    let width = usize::from(area.width).saturating_sub(3);
    let mark = if is_selected { CURRENT } else { "" };
    let measure = app.spent.measure();
    let size = at_least(sum.size(measure), sum, measure);
    let mut lines: Vec<Line<'_>> = Vec::new();
    // In a low one, the size is beside the number.
    let is_low = area.height < 3;
    let head = format!("{mark}{numbers}");
    let both = format!("{head} {size}");
    if numbers.is_empty() {
        let room = if is_low {
            1
        } else {
            usize::from(area.height) - 2
        };
        let text = match is_low {
            true if mark.len() + title.len() + size.len() < width => {
                format!("{mark}{title} {size}")
            }
            _ => format!("{mark}{title}"),
        };
        let text = wrap(&text, width).into_iter().take(room);
        lines.extend(text.map(|line| Line::from(line.bold())));
        lines.extend((!is_low).then(|| Line::from(size)));
    } else if is_low {
        let fits = Span::raw(&both).width() <= width;
        let text = cut(if fits { &both } else { &head }, width);
        let left = width.saturating_sub(Span::raw(&text).width() + 1);
        let mut spans = vec![text.fg(theme::NUMBER).bold()];
        spans.extend((left > 4).then(|| format!(" {}", cut(&title, left)).into()));
        lines.push(spans.into());
    } else {
        lines.push(cut(&head, width).fg(theme::NUMBER).bold().into());
        let room = usize::from(area.height) - 2;
        let titles = wrap(&title, width);
        let is_cut = titles.len() > room - usize::from(room > 1);
        let count = titles.len().min(room.saturating_sub(1).max(1));
        for (index, line) in titles.into_iter().take(count).enumerate() {
            let line = match is_cut && index + 1 == count {
                true => cut(&format!("{line}\u{2026}"), width),
                false => line,
            };
            lines.push(line.into());
        }
        lines.push(size.into());
    }
    let inner = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        height: area.height - 1,
        ..area
    };
    for (line, place) in lines.into_iter().zip(inner.rows()) {
        frame.render_widget(line, place);
    }
    let of = rows.iter().map(|row| row.of.clone()).collect();
    add_tile(app, area, of, within.cloned());
}

fn purpose(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Work => "Work",
        Purpose::Review => "Review",
        Purpose::Check => "Check",
        Purpose::Merge => "Merge",
        Purpose::Planning => "Planning",
        Purpose::Handover => "Handover",
    }
}

/// Such as "45s", "12m" or "1h 5m".
fn time_of(milliseconds: i64) -> String {
    let seconds = milliseconds.max(0) / 1000;
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => format!("{seconds}s"),
        (0, minutes) => format!("{minutes}m"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// Such as "29 Dec 14:05".
fn start_of(app: &App, milliseconds: i64) -> String {
    let start = Timestamp::from_millisecond(milliseconds).unwrap_or_default();
    let start = start.to_zoned(app.zone.clone());
    start.strftime("%-d %b %H:%M").to_string()
}

/// The runs of a task or of the planner, oldest first.
fn draw_details(frame: &mut Frame<'_>, app: &App, used: &[&Used], of: &Of, area: Rect) {
    let grown = app.spent.grown(&app.animations);
    let mut rows = Rows { area };
    let used: Vec<_> = used.iter().filter(|one| one.of == *of).collect();
    let runs: Vec<_> = used.iter().map(|one| **one).collect();
    let sum = total(&runs);
    let space = u16::from(area.height >= 16);
    rows.next(space);
    let line = rows.next(1);
    let button = style::action("f", "What fills the context");
    let width = style::width(&button);
    let mut titles = line;
    if app.context_of().is_some() && line.width >= width + 20 {
        titles.width -= width + 1;
        let target = Target::Key(KeyCode::Char('f').into());
        draw_button(frame, app, (titles.right() + 1, line), button, target);
    }
    let title = name(app, of, titles.width.into(), Style::new().bold());
    frame.render_widget(Line::from(title), titles);
    if let Of::Tasks(tasks) = of
        && tasks.len() > 1
    {
        let text = format!(
            "One worker did tasks {} together. Nobody knows how much each of them used.",
            listed(tasks)
        );
        let line = rows.next(1);
        let text = cut(&text, line.width.into());
        frame.render_widget(text.fg(theme::SECONDARY), line);
    }
    if runs.is_empty() {
        draw_text(frame, "Nothing in this time.", rows.area);
        return;
    }
    let measure = app.spent.measure();
    draw_sum(frame, sum, measure, rows.next(1));
    draw_dollars(frame, app, area.height, &mut rows);
    draw_notes(frame, notes(app, sum), &mut rows);
    rows.next(space);

    let width = usize::from(rows.area.width);
    // A cost is the only number, and can be longer.
    let (names, wide): (&[&str], usize) = match measure {
        Measure::Dollars => (&["Cost"], 9),
        Measure::Tokens | Measure::WithCached => (&["New", "Output", "Cached"], 7),
    };
    // Purpose, start, duration, steps, the numbers and the largest context.
    let fixed = 9 + 13 + 7 + 6 + names.len() * (wide + 1) + 8;
    let left = width.saturating_sub(fixed);
    let models = if left >= 9 { left.min(16) } else { 0 };
    let bars = (left - models).min(24);
    let bars = if bars >= 5 { bars } else { 0 };
    let mut head = format!("{:<9}", "For");
    if models > 0 {
        head += &format!("{:<models$}", "Model");
    }
    head += &format!("{:<13}{:>6} {:>5} ", "Started", "Time", "Steps");
    for name in names {
        head += &format!("{name:>wide$} ");
    }
    // The names are the same as everywhere, if there is room.
    head += if bars >= 8 {
        " Largest context"
    } else {
        "Context"
    };
    let line = rows.next(1);
    let head = cut(&head, width);
    frame.render_widget(Line::from(head.fg(theme::HEADING)), line);

    let area = rows.area;
    let (count, visible) = (runs.len(), usize::from(area.height));
    let first = app
        .spent
        .details_top
        .get()
        .min(count.saturating_sub(visible));
    app.spent.details_top.set(first);
    let contexts = runs.iter().filter_map(|one| one.run.largest_context);
    let largest = contexts.max().unwrap_or(0);
    for (one, line) in runs.iter().skip(first).zip(area.rows()) {
        let (run, sum) = (&one.run, one.sum);
        let mut spans = vec![format!("{:<9}", purpose(run.purpose)).bold()];
        if models > 0 {
            let name = run.model.as_deref().and_then(model::name);
            let name = cut(&name.unwrap_or_else(|| "?".into()), models - 1);
            spans.push(format!("{name:<models$}").fg(theme::SECONDARY));
        }
        let start = start_of(app, run.started_at);
        spans.push(format!("{start:<13}").fg(theme::SECONDARY));
        let time = match run.ended_at {
            Some(end) => time_of(end - run.started_at),
            None => "now".into(),
        };
        spans.push(format!("{time:>6} ").fg(theme::SECONDARY));
        spans.push(format!("{:>5} ", steps(sum)).into());
        for (index, (number, _)) in amounts(sum, measure).into_iter().enumerate() {
            let number = format!("{:>wide$} ", at_least(number, sum, measure));
            // Cached tokens cost little.
            spans.push(match index {
                2 => number.fg(theme::SECONDARY),
                _ => number.into(),
            });
        }
        let context = run.largest_context;
        spans.push(format!("{:>7} ", context.map_or("?".into(), short)).into());
        if let Some(context) = context.filter(|_| bars > 0) {
            let cells = bar([context, 0, 0], largest, bars, grown);
            let cells = cells.into_iter();
            spans.extend(
                cells.map(|(part, eighths)| filling(part, eighths, &LYING).fg(theme::ACCENT)),
            );
        }
        frame.render_widget(Line::from(spans), line);
    }
    let lines = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::UsedRuns, area, lines);
}

#[cfg(test)]
mod tests;
