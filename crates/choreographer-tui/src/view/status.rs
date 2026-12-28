//! The top of the screen: the project with its limits, what needs the user, and what happens now.

use super::{cut, style, wrap};
use crate::activity::short;
use crate::app::{App, Connection, Kind, is_running};
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::rows::{Packed, Row, pack};
use crate::theme::{self, Color};
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::graph::{Progress, Readiness};
use choreographer_core::limits::{FIVE_HOUR, Limits, SEVEN_DAY, Window};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::TaskState;
use jiff::{Timestamp, Zoned};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Below this height, each row has a single line.
const TALL: u16 = 30;
/// The space for each running agent. It does not depend on the text, which changes all the time.
const AGENT_WIDTH: usize = 60;
/// Reports about limits come during turns. Later they say how old they are.
const OLD: i64 = 30 * 60;

struct Item {
    text: String,
    color: Color,
    target: Option<Target>,
    is_open: bool,
}

/// A name, and items next to it.
pub struct Labelled {
    label: String,
    items: Vec<Item>,
    packed: Packed,
    /// What to say if there are no items.
    empty: Vec<String>,
}

impl Labelled {
    pub fn height(&self) -> u16 {
        self.packed.lines.max(self.empty.len()) as u16
    }
}

pub struct Status {
    pub needs: Labelled,
    pub now: Labelled,
    notices: Vec<String>,
    /// With a line that says what to do.
    pub notice_height: u16,
}

impl Status {
    pub fn new(app: &App, screen: Rect) -> Self {
        let width = screen.width as usize;
        let lines = if screen.height >= TALL { 2 } else { 1 };
        let notices = wrap(&app.notice_text(), width.saturating_sub(2));
        let notice_height = match notices.len() as u16 {
            0 => 0,
            // Long lists must not push everything else away.
            count => (count + 1).min((screen.height / 2).max(2)),
        };
        Self {
            needs: needs(app, width, lines),
            now: now(app, width, lines),
            notices,
            notice_height,
        }
    }
}

fn needs(app: &App, width: usize, lines: usize) -> Labelled {
    let decisions = app.decisions().into_iter().map(|decision| {
        let (what, color) = match decision.kind {
            Kind::Proposal => ("\u{25c6} New plan", theme::NEEDS_YOU),
            Kind::Question => ("? Answer", theme::NEEDS_YOU),
            Kind::Review => ("\u{25c6} Review", theme::NEEDS_YOU),
            Kind::Failure => ("\u{2717} Failed", theme::FAILED),
        };
        Item {
            text: format!("{what}: {}", decision.title),
            color,
            target: Some(decision.target),
            is_open: decision.is_open,
        }
    });
    let mut items: Vec<_> = decisions.collect();
    // These are explained below the row. A click must not allow commands.
    let mut note = |text: &str| {
        let text = text.into();
        items.insert(
            0,
            Item {
                text,
                color: theme::NEEDS_YOU,
                target: None,
                is_open: false,
            },
        );
    };
    if app.project.as_ref().is_some_and(|p| p.problem.is_some()) {
        note("! Problem, see below");
    }
    if !app.untrusted().is_empty() {
        note("! Allow commands, see below");
    }
    let label = match items.len() {
        0 => " NEEDS YOU ".into(),
        count => format!(" NEEDS YOU {count} "),
    };
    // Buttons have a space on both sides, and the open one a mark.
    let widths = items
        .iter()
        .map(|item| Span::raw(&item.text).width() + 2 + usize::from(item.is_open));
    let widths: Vec<_> = widths.collect();
    let room = width.saturating_sub(label.len());
    let packed = pack(&widths, room, lines, &app.needs_pages);
    Labelled {
        label,
        items,
        packed,
        empty: vec![cut("Nothing right now.", room)],
    }
}

fn now(app: &App, width: usize, lines: usize) -> Labelled {
    const LABEL: &str = " NOW ";
    let room = width.saturating_sub(LABEL.len());
    let is_connected = app.connection == Connection::Connected;
    let mut items = Vec::new();
    if is_connected {
        let running = app.assignments.iter().filter(|work| is_running(work));
        items.extend(running.map(|work| Item {
            text: format!("\u{25cf} {}", agent(app, work)),
            color: theme::TEXT,
            target: Some(Target::Show(app.selection_of(work.id))),
            is_open: false,
        }));
        if let Some(project) = app.project.as_ref().filter(|project| project.planning) {
            let line = app.planner_activity.as_deref();
            let does = line.map_or("thinks".into(), |line| short(line, &project.path));
            items.push(Item {
                text: format!("\u{25cf} Planner: {does}"),
                color: theme::PLANNER,
                target: Some(Target::Pane(Pane::Planner)),
                is_open: false,
            });
        }
    }
    let reason = if is_connected {
        idle(app)
    } else {
        "Unknown without the daemon.".into()
    };
    let mut empty = wrap(&reason, room);
    if empty.len() > lines {
        let rest = empty.split_off(lines - 1).concat();
        empty.push(cut(&rest, room));
    }
    Labelled {
        label: LABEL.into(),
        packed: pack(&vec![AGENT_WIDTH; items.len()], room, lines, &app.now_pages),
        empty: if items.is_empty() { empty } else { Vec::new() },
        items,
    }
}

/// Who works on something, and what they do at this moment.
fn agent(app: &App, work: &Assignment) -> String {
    let (role, default) = match work.state {
        AssignmentState::Reviewing => ("reviewer", "reads the changes"),
        AssignmentState::Approved => ("merge", "brings the work together"),
        _ => ("worker", "gets ready"),
    };
    let name = app.task_of(work.id);
    let name = name.map_or_else(|| cut(&work.title, 24), |task| format!("Task {}", task.0));
    let does = latest(app, work).unwrap_or_else(|| default.into());
    format!("{name} {role}: {does}")
}

/// What an agent did last, in a few words.
pub fn latest(app: &App, work: &Assignment) -> Option<String> {
    let line = app.latest.get(&work.id)?;
    Some(short(line, &app.project.as_ref()?.path))
}

/// Why nothing runs. What helps most comes first.
fn idle(app: &App) -> String {
    let Some(project) = &app.project else {
        return String::new();
    };
    let tasks = &app.plan.states;
    let mut open = tasks.iter().filter(|s| s.progress != Progress::Satisfied);
    let mut other = app.other_work().filter(|work| !work.state.is_finished());
    let has_work = open.next().is_some() || other.next().is_some();
    let can_start = |state: &AssignmentState| {
        use AssignmentState::{Approved, Queued, Reviewing};
        matches!(state, Queued | Reviewing | Approved)
    };
    let is_ready =
        |state: &TaskState| state.progress == Progress::Open && state.readiness == Readiness::Ready;
    let is_waiting =
        app.assignments.iter().any(|work| can_start(&work.state)) || tasks.iter().any(is_ready);
    let is_blocked = project.problem.is_some() || !project.untrusted.is_empty();
    let needs_user = is_blocked || !app.decisions().is_empty();
    let needs_instructions = |state: &TaskState| state.readiness == Readiness::NeedsSpecification;
    match () {
        () if matches!(project.state, ProjectState::Paused | ProjectState::Stopped) => {
            "Nothing runs: the project is paused. Press p to resume it."
        }
        () if is_blocked => "Nothing runs: everything waits for you.",
        () if is_waiting => "Nothing runs yet. The next work waits for a free worker.",
        () if needs_user => "Nothing runs: everything waits for you. Press o.",
        () if tasks.iter().any(needs_instructions) => {
            "Nothing runs: no task has instructions yet. The planner writes them."
        }
        () if has_work => "Nothing runs. Press m and ask the planner how to go on.",
        () if tasks.is_empty() => {
            "Nothing runs: there is no work yet. Press m and say what you want."
        }
        () => "Nothing runs: all tasks are done. Press m to plan more.",
    }
    .into()
}

pub fn draw_status(frame: &mut Frame<'_>, app: &App, status: &Status, areas: [Rect; 3]) {
    let [needs, notices, now] = areas;
    let is_urgent = !status.needs.items.is_empty();
    let color = if is_urgent {
        for area in [needs, notices] {
            let background = Style::new().bg(theme::NEEDS_YOU_ROW);
            frame.buffer_mut().set_style(area, background);
        }
        theme::NEEDS_YOU
    } else {
        theme::SECONDARY
    };
    let label = Style::new().fg(color).bold();
    draw_row(frame, app, &status.needs, label, needs, Row::Needs);
    draw_notices(frame, app, &status.notices, notices);
    let label = Style::new().fg(theme::WORKING).bold();
    draw_row(frame, app, &status.now, label, now, Row::Now);
}

fn draw_row(frame: &mut Frame<'_>, app: &App, row: &Labelled, label: Style, area: Rect, kind: Row) {
    let start = (row.label.len() as u16).min(area.width);
    let inner = Rect {
        x: area.x + start,
        width: area.width - start,
        ..area
    };
    frame.render_widget(Line::styled(row.label.clone(), label), area);
    if row.items.is_empty() {
        let lines = row
            .empty
            .iter()
            .map(|line| line.clone().fg(theme::SECONDARY).into());
        frame.render_widget(Paragraph::new(lines.collect::<Vec<Line<'_>>>()), inner);
        return;
    }
    let mut draw = |line: usize, x: usize, button: Vec<Span<'static>>, target| {
        let place = Rect::new(
            inner.x + x as u16,
            inner.y + line as u16,
            style::width(&button),
            1,
        );
        let place = place.intersection(inner);
        if place.is_empty() {
            return;
        }
        if let Some(target) = target {
            app.hits.borrow_mut().add(place, target);
        }
        frame.render_widget(Line::from(button), place);
    };
    for place in &row.packed.items {
        let item = &row.items[place.index];
        let button = match (kind, item.target) {
            (Row::Now, _) => {
                let text = cut(&item.text, place.width);
                let (symbol, rest) = text.split_at(text.chars().next().map_or(0, char::len_utf8));
                let (name, does) = rest.split_at(rest.find(": ").map_or(rest.len(), |at| at + 1));
                vec![
                    symbol.to_owned().fg(theme::WORKING),
                    name.to_owned().fg(item.color).bold(),
                    does.to_owned().fg(theme::SECONDARY),
                ]
            }
            (Row::Needs, None) => vec![cut(&item.text, place.width).fg(item.color)],
            (Row::Needs, Some(_)) => {
                let room = place.width.saturating_sub(2 + usize::from(item.is_open));
                vec![style::decision(
                    &cut(&item.text, room),
                    item.color,
                    item.is_open,
                )]
            }
        };
        draw(place.line, place.x, button, item.target);
    }
    if let Some((count, x)) = row.packed.more {
        let button = style::switch(None, &format!("+{count} more"), false);
        draw(row.packed.lines - 1, x, button, Some(Target::More(kind)));
    }
}

/// Shows what is wrong with the project and which commands need consent. All of it can be read,
/// and the commands can only be allowed after that. Nothing here reacts to a click.
fn draw_notices(frame: &mut Frame<'_>, app: &App, lines: &[String], area: Rect) {
    if lines.is_empty() {
        return;
    }
    app.hits.borrow_mut().add_area(area, Area::Notice);
    let width = area.width.saturating_sub(2);
    let height = area.height.saturating_sub(1);
    let text = app.notice_text();
    let (visible, count) = (height as usize, lines.len());
    let first = app.notices.show(&text, width as usize, count, visible);
    let shown = lines.iter().skip(first).take(visible);
    let shown: Vec<Line<'_>> = shown
        .map(|line| line.clone().fg(theme::TEXT).into())
        .collect();
    let place = Rect::new(area.x + area.width.min(2), area.y, width, height);
    frame.render_widget(Paragraph::new(shown), place);

    let is_long = count > visible;
    let part = format!(
        "Lines {}-{} of {count}",
        first + 1,
        (first + visible).min(count)
    );
    let hint = match (app.notices.is_complete(&text), app.untrusted().is_empty()) {
        (true, true) if !is_long => return,
        (true, true) => format!("{part}. The wheel scrolls."),
        (true, false) if is_long => format!("Press t to allow these commands. {part}."),
        (true, false) => "Press t to allow these commands.".into(),
        (false, true) => format!("Press t to read on. {part}."),
        (false, false) => format!("Press t to read on before you can allow them. {part}."),
    };
    let place = Rect::new(place.x, area.y + height, width, area.height - height);
    let hint = cut(&hint, width as usize);
    frame.render_widget(Line::from(hint.fg(theme::NEEDS_YOU).bold()), place);
}

pub fn draw_header(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let background = Style::new().bg(theme::HEADER);
    frame.buffer_mut().set_style(area, background);
    let width = area.width as usize;
    let mut state = Vec::new();
    let mut workers = None;
    if let Some(project) = &app.project
        // The state is out of date without a connection.
        && app.connection == Connection::Connected
    {
        let (symbol, color) = match project.state {
            ProjectState::Active => ("\u{25cf}", theme::DONE),
            ProjectState::Draining => ("\u{25cf}", theme::WARNING),
            ProjectState::Paused => ("\u{25cb}", theme::WARNING),
            ProjectState::Idle | ProjectState::Stopped => ("\u{25cb}", theme::SECONDARY),
        };
        state.push(format!(" {symbol} {} ", project.state).fg(color));
        workers = Some(format!(
            " {} of {} workers ",
            project.runs, project.max_workers
        ));
    }
    match app.connection {
        Connection::Connected => {}
        Connection::Reconnecting => state.push(" connecting to the daemon... ".fg(theme::WARNING)),
        Connection::DaemonStopped => state.push(" the daemon was stopped ".fg(theme::FAILED)),
    }
    let columns = |spans: &[Span<'_>]| spans.iter().map(Span::width).sum::<usize>();
    let path = app.project.as_ref().map(|p| p.path.display().to_string());
    let path = path.unwrap_or_else(|| "choreographer".into());
    let path = path.replace(char::is_control, " ");
    let name = path.rsplit('/').next().unwrap_or_default().to_owned();
    let name_width = Span::raw(&name).width() + 2;
    let mut free = width.saturating_sub(columns(&state) + name_width);

    // The longest text that fits.
    let limits = limits(&app.limits, &Zoned::now()).into_iter();
    let mut limits = limits.filter(|line| line.width() < free);
    let limits = limits.next().unwrap_or_default();
    free = free.saturating_sub(limits.width());
    let workers = workers
        .filter(|text| text.len() <= free)
        .unwrap_or_default();
    free -= workers.len();
    let directory = path.strip_suffix(name.as_str()).unwrap_or_default();
    let is_short = Span::raw(directory).width() <= free;
    let directory = if is_short { directory } else { "" }.to_owned();

    let name = cut(&name, width.saturating_sub(2));
    let mut spans = vec![
        " ".into(),
        directory.fg(theme::SECONDARY),
        name.fg(theme::HEADING).bold(),
        " ".into(),
    ];
    spans.extend(state);
    spans.push(workers.fg(theme::SECONDARY));
    frame.render_widget(Line::from(spans), area);
    let size = (limits.width() as u16).min(area.width);
    let place = Rect::new(area.right() - size, area.y, size, area.height);
    frame.render_widget(limits, place);
}

/// What is left of the limits, from the longest text to the shortest. Empty if nothing is known.
fn limits(limits: &Limits, now: &Zoned) -> Vec<Line<'static>> {
    let known = [("5h", FIVE_HOUR), ("7d", SEVEN_DAY)];
    let known = known.iter().filter_map(|(name, key)| {
        let window = limits.0.get(*key)?;
        (window.used_percent.is_some() || window.resets_at.is_some()).then_some((*name, window))
    });
    let known: Vec<_> = known.collect();
    let Some(oldest) = known.iter().map(|(_, window)| window.reported_at).min() else {
        return Vec::new();
    };
    let seconds = now.timestamp().as_second();
    let age = seconds - oldest / 1000;
    let age = match age {
        ..OLD => String::new(),
        OLD..7200 => format!("{} min ago", age / 60),
        7200..172_800 => format!("{} h ago", age / 3600),
        _ => format!("{} days ago", age / 86_400),
    };
    let left = |window: &Window| {
        if window.has_reset(seconds) {
            // The next report brings the new number.
            return ("was reset".into(), theme::DONE);
        }
        match window.used_percent {
            _ if window.status.as_deref() == Some("rejected") => {
                ("limit reached".into(), theme::FAILED)
            }
            Some(used) => {
                let left = 100_u8.saturating_sub(used);
                (format!("{left}% left"), color_of_limit(left))
            }
            None => ("in use".to_owned(), theme::SECONDARY),
        }
    };
    let reset = |window: &Window| match window.resets_at {
        Some(at) if window.has_reset(seconds) => format!(" {}", time(at, now)),
        Some(at) => format!(", resets {}", time(at, now)),
        None => String::new(),
    };
    let line = |has_reset: bool, start: &str| {
        let mut spans = Vec::new();
        for (name, window) in &known {
            let (left, color) = left(window);
            spans.push(format!("{name}: ").fg(theme::SECONDARY));
            spans.push(left.fg(color).bold());
            if has_reset {
                spans.push(reset(window).fg(theme::SECONDARY));
            }
            spans.push("   ".into());
        }
        if age.is_empty() {
            spans.pop();
        } else {
            spans.push(format!("{start}{age}").fg(theme::SECONDARY));
        }
        spans.push(" ".into());
        Line::from(spans)
    };
    let mut short = line(false, "");
    for span in &mut short.spans {
        let text = span.content.replace(':', "").replace(" left", "");
        span.content = text.replace("   ", "  ").into();
    }
    vec![
        line(true, "reported "),
        line(false, "reported "),
        line(false, ""),
        short,
    ]
}

/// How much is left of a limit, in percent.
fn color_of_limit(left: u8) -> Color {
    match left {
        0..15 => theme::FAILED,
        15..40 => theme::WARNING,
        _ => theme::DONE,
    }
}

/// A time in seconds, as short as it is clear.
fn time(at: i64, now: &Zoned) -> String {
    let at = Timestamp::from_second(at).unwrap_or_default();
    let at = at.to_zoned(now.time_zone().clone());
    let days = (at.date() - now.date()).get_days().abs();
    let format = match days {
        0 => "%H:%M",
        1 => "%a %H:%M",
        2..=6 => "%a",
        // The same weekday would look like today.
        _ => "%b %d",
    };
    at.strftime(format).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::View;
    use crate::app::tests::{assignment, event, opened, planned_work, press, propose, working};
    use crate::view::tests::{button, cells, click_at, sized, used};
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::protocol::Event;
    use choreographer_core::usage::{Cost, RunKind, RunUsage};
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    const SIZES: [(u16, u16); 5] = [(200, 60), (120, 40), (80, 24), (60, 20), (50, 15)];

    /// The rows from the first column of `NEEDS YOU` to the panes.
    fn top(app: &App, size: (u16, u16)) -> Vec<String> {
        let shown = sized(app, size.0, size.1);
        let lines = shown.lines().map(|line| line.trim_matches('"').to_owned());
        let is_pane = |line: &String| line.starts_with(['\u{2500}', '\u{2501}']);
        lines.skip(1).take_while(|line| !is_pane(line)).collect()
    }

    #[test]
    fn nothing_waits_and_nothing_runs() {
        for size in SIZES {
            let app = opened(ProjectState::Active, &[]);
            let top = top(&app, size);
            assert!(
                top[0].starts_with(" NEEDS YOU Nothing right now."),
                "{top:?}"
            );
            assert!(
                top[1].starts_with(" NOW Nothing runs: there is no"),
                "{top:?}"
            );
            assert!(top.len() <= 3, "{top:?}");
        }
    }

    #[test]
    fn one_question_is_a_button() {
        for size in SIZES {
            let app = || planned_work(&[AssignmentState::NeedsInput]);
            let (first, last, row) = button(&app(), size, " ? Answer: NeedsInput ");
            for (column, opens) in [(first, true), (last, true), (last + 1, false)] {
                let mut app = app();
                sized(&app, size.0, size.1);
                click_at(&mut app, column, row);
                assert_eq!(app.form.is_some(), opens);
            }
            let top = top(&app(), size);
            assert!(top[0].starts_with(" NEEDS YOU 1  ?"), "{top:?}");
            assert!(top[1].contains("everything waits for you"), "{top:?}");
        }
    }

    #[test]
    fn all_of_many_decisions_can_be_reached() {
        use AssignmentState::{Failed, InReview, NeedsInput};
        let states = [
            NeedsInput, NeedsInput, InReview, InReview, InReview, Failed, Failed,
        ];
        for size in SIZES {
            let mut app = planned_work(&states);
            for work in &mut app.assignments {
                work.title = format!("{} with a title that is long", work.id.0);
            }
            let mut reached = std::collections::BTreeSet::new();
            for _ in 0..states.len() {
                let top = top(&app, size);
                assert!(top[0].starts_with(" NEEDS YOU 7 "), "{top:?}");
                assert!(size.1 >= TALL || top.len() == 2, "{top:?}");
                for id in 11..18 {
                    if top.iter().any(|line| line.contains(&format!(": {id} "))) {
                        reached.insert(id);
                    }
                }
                let Some(line) = top.iter().position(|line| line.contains(" more ")) else {
                    break;
                };
                let row = line as u16 + 1;
                let symbols = cells(&app, size.0, size.1);
                let plus = |cell: &ratatui::buffer::Cell| cell.symbol() == "+";
                let column = symbols[row as usize].iter().position(plus).unwrap();
                click_at(&mut app, column as u16, row);
                assert_eq!(app.selection, None, "it only shows others");
            }
            assert_eq!(reached.len(), states.len(), "at {size:?}: {reached:?}");
        }
    }

    #[test]
    fn a_decision_that_is_open_is_marked() {
        let mut app = planned_work(&[AssignmentState::Failed]);
        propose(&mut app, 7);
        button(&app, (120, 40), " \u{25b8}\u{25c6} New plan: It is needed ");
        press(&mut app, 'o');
        button(&app, (120, 40), " \u{25c6} New plan: It is needed ");
        button(&app, (120, 40), " \u{25b8}\u{2717} Failed: Failed ");
    }

    /// Workers, a reviewer, a merge and the planner, and work that only waits for them.
    fn busy() -> App {
        use AssignmentState::{Approved, InReview, Reviewing, Running};
        let mut app = planned_work(&[Running, Reviewing, Approved, Reviewing, InReview]);
        for (index, kind) in [
            (0, RunKind::Work),
            (1, RunKind::Review),
            (2, RunKind::Merge),
        ] {
            let cost = Cost::Running;
            app.assignments[index].runs = vec![RunUsage { kind, cost }];
        }
        app.project.as_mut().unwrap().planning = true;
        for (id, line) in [(11, "> Bash: cargo test"), (13, "$ ./check")] {
            let (assignment, line) = (AssignmentId(id), line.into());
            event(&mut app, Event::Activity { assignment, line });
        }
        let line = "> Read: /work/demo/src/orders.rs".into();
        event(&mut app, Event::PlannerActivity { line });
        app
    }

    #[test]
    fn everything_that_runs_is_shown() {
        let texts = [
            "\u{25cf} Task 1 worker: runs cargo test",
            "\u{25cf} Task 2 reviewer: reads the changes",
            "\u{25cf} Task 3 merge: runs ./check",
            "\u{25cf} Planner: reads src/orders.rs",
        ];
        let shown = top(&busy(), (200, 60)).join("\n");
        for text in texts {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        assert!(
            !shown.contains("Task 4") && !shown.contains("Task 5"),
            "{shown}"
        );
        for size in SIZES {
            let mut app = busy();
            let mut reached = std::collections::BTreeSet::new();
            for _ in 0..4 {
                let top = top(&app, size);
                let row = top
                    .iter()
                    .position(|line| line.starts_with(" NOW "))
                    .unwrap();
                assert!(top.len() <= 3, "{top:?}");
                let rows = top[row..].join(" ");
                for name in ["Task 1 w", "Task 2 r", "Task 3 m", "Planner:"] {
                    if rows.contains(name) {
                        reached.insert(name);
                    }
                }
                let cells = cells(&app, size.0, size.1);
                let rows = (row + 1..=top.len()).map(|row| (row, &cells[row]));
                let more = rows.into_iter().find_map(|(row, cells)| {
                    let column = cells.iter().position(|cell| cell.symbol() == "+")?;
                    Some((column as u16, row as u16))
                });
                let Some((column, row)) = more else { break };
                click_at(&mut app, column, row);
            }
            assert_eq!(reached.len(), 4, "at {size:?}: {reached:?}");
        }
    }

    #[test]
    fn a_click_on_an_agent_shows_its_task() {
        for size in SIZES {
            let mut app = busy();
            // From the conversation, which covers the details in a narrow terminal.
            press(&mut app, '3');
            let top = top(&app, size);
            let row = top
                .iter()
                .position(|line| line.starts_with(" NOW "))
                .unwrap();
            click_at(&mut app, 6, row as u16 + 1);
            assert_eq!(app.selected_id().map(|task| task.0), Some(1));
            assert!(app.panes.is_visible(Pane::Details));
            assert_eq!(app.view(), View::Output);
        }
        let mut app = busy();
        let rows = cells(&app, 200, 60);
        let line: Vec<_> = rows[2].iter().map(|cell| cell.symbol()).collect();
        let column = line.windows(4).position(|w| w == ["P", "l", "a", "n"]);
        click_at(&mut app, column.unwrap() as u16, 2);
        assert_eq!(app.panes.focused(), Pane::Planner);
    }

    #[test]
    fn the_most_useful_reason_comes_first() {
        use AssignmentState::{Done, InReview, Queued};
        let mut app = planned_work(&[InReview, Queued]);
        app.project.as_mut().unwrap().state = ProjectState::Paused;
        assert!(idle(&app).contains("paused"));
        app.project.as_mut().unwrap().state = ProjectState::Active;
        assert!(idle(&app).contains("free worker"));
        app.assignments.pop();
        app.plan.states[1].progress = Progress::Open;
        app.plan.states[1].readiness = Readiness::NeedsSpecification;
        assert!(idle(&app).contains("waits for you"));
        app.assignments[0] = assignment(11, Done);
        assert!(idle(&app).contains("no task has instructions"));
        for state in &mut app.plan.states {
            state.progress = Progress::Satisfied;
            state.readiness = Readiness::Taken;
        }
        assert!(idle(&app).contains("all tasks are done"));
        assert!(idle(&opened(ProjectState::Active, &[])).contains("no work yet"));
        assert!(idle(&opened(ProjectState::Active, &["setup: a"])).contains("waits for you"));
        app.connection = Connection::Reconnecting;
        assert!(sized(&app, 80, 24).contains("NOW Unknown"));
    }

    /// 14:00 on a Monday.
    fn monday() -> Zoned {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        date(2026, 12, 28).at(14, 0, 0, 0).to_zoned(zone).unwrap()
    }

    /// Limits that were reported some minutes ago and reset in some hours.
    fn known(minutes: i64, five_hour: i64, seven_day: i64) -> Limits {
        let now = monday().timestamp().as_second();
        let window = |used, hours| Window {
            used_percent: Some(used),
            resets_at: Some(now + hours * 3600),
            status: Some("allowed".into()),
            reported_at: (now - minutes * 60) * 1000,
        };
        let windows = [
            (FIVE_HOUR.to_owned(), window(39, five_hour)),
            (SEVEN_DAY.to_owned(), window(37, seven_day)),
        ];
        Limits(windows.into())
    }

    #[test]
    fn limits_say_what_is_left_and_when_they_reset() {
        let texts = |known: &Limits| -> Vec<String> {
            let lines = limits(known, &monday());
            lines.iter().map(ToString::to_string).collect()
        };
        assert_eq!(
            texts(&known(1, 2, 72)),
            [
                "5h: 61% left, resets 16:00   7d: 63% left, resets Thu ",
                "5h: 61% left   7d: 63% left ",
                "5h: 61% left   7d: 63% left ",
                "5h 61%  7d 63% ",
            ]
        );
        let far = &texts(&known(1, 12, 168))[0];
        assert!(
            far.contains("resets Tue 02:00") && far.contains("resets Jan 04"),
            "{far}"
        );
        // The old number of a window that has ended means nothing.
        let ended = &texts(&known(200, -1, 72));
        assert_eq!(
            ended[0],
            "5h: was reset 13:00   7d: 63% left, resets Thu   reported 3 h ago "
        );
        assert_eq!(ended[2], "5h: was reset   7d: 63% left   3 h ago ");
        assert!(texts(&known(45, 2, 72))[0].ends_with("reported 45 min ago "));
        assert!(texts(&known(9000, 2, 72))[0].ends_with("reported 6 days ago "));

        let mut partial = known(1, 2, 72);
        partial.0.remove(SEVEN_DAY);
        let window = partial.0.get_mut(FIVE_HOUR).unwrap();
        window.used_percent = None;
        assert_eq!(texts(&partial)[0], "5h: in use, resets 16:00 ");
        partial.0.get_mut(FIVE_HOUR).unwrap().status = Some("rejected".into());
        assert_eq!(texts(&partial)[0], "5h: limit reached, resets 16:00 ");
        assert!(texts(&Limits::default()).is_empty());
        partial.0.get_mut(FIVE_HOUR).unwrap().resets_at = Some(i64::MAX);
        texts(&partial);
    }

    #[test]
    fn with_known_limits_there_are_no_dollars() {
        for (width, height) in SIZES {
            let mut app = used();
            app.activity = vec!["some text".into()];
            for help in [false, true] {
                app.help = help;
                app.limits = Limits::default();
                assert!(sized(&app, width, 120).contains('$'));
                event(
                    &mut app,
                    Event::LimitsChanged {
                        limits: known(1, 2, 72),
                    },
                );
                for height in [height, 120] {
                    let shown = sized(&app, width, height);
                    assert!(!shown.contains('$'), "{shown}");
                    assert!(!shown.contains("sage:"), "{shown}");
                    let header = shown.lines().next().unwrap();
                    assert!(header.contains("5h"), "{shown}");
                    assert!(header.contains("demo"), "{shown}");
                    assert!(header.contains("\u{25cf} active"), "{shown}");
                }
            }
        }
    }

    #[test]
    fn other_agents_are_named_by_their_title() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        app.assignments[0].title = "Bring in new commits from the main branch".into();
        let shown = top(&app, (120, 40)).join("\n");
        assert!(
            shown.contains("\u{25cf} Bring in new commits fr"),
            "{shown}"
        );
    }
}
