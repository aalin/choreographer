//! The top of the screen: the project with its limits, what needs the user, and what happens now.

use super::{
    cut, decision, draw_scrollbar, elapsed, idle, model, progress, ready, sentence, settled, state,
    style, wrap,
};
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Connection, is_running, numbers_of};
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::rows::{Packed, Row, pack};
use crate::signs;
use crate::theme::{self, Color};
use choreographer_core::assignment::{Assignment, AssignmentState, role_of};
use choreographer_core::doing::short;
use choreographer_core::limits::{Level, Limits, Window};
use choreographer_core::needs::{self, Note};
use choreographer_core::project::ProjectState;
use choreographer_core::times::Time;
use choreographer_texts::tui as texts;
use jiff::{Timestamp, Zoned};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// From this height, there are two lines for decisions and two for agents.
const TALL: u16 = 30;
/// Below this height, the panes need the line for the note.
const LOW: u16 = 24;
/// The space for each running agent. It does not depend on the text, which changes all the time.
const AGENT_WIDTH: usize = 60;
/// The space for the time after a decision, such as " 23h 59m". The next button must not move when
/// the time gets longer.
const TIME_WIDTH: usize = 8;

struct Item {
    text: String,
    /// The model of an agent. It is left out if the text needs the space.
    model: Option<String>,
    color: Color,
    target: Option<Target>,
    is_open: bool,
    /// An agent works on it now.
    works: bool,
    /// It is left out first if there is little room.
    time: Option<Time>,
}

/// A name, and items next to it.
pub struct Labelled {
    /// The lines that it takes, also if some stay empty.
    pub height: u16,
    label: String,
    items: Vec<Item>,
    packed: Packed,
    /// What to say if there are no items.
    empty: Vec<String>,
    /// A line below the items: what it is about, and what it says.
    note: Option<(String, String)>,
}

/// The lines for decisions, for agents, and for the note below the agents. They depend only on the
/// height of the screen. If they followed what is in the rows, the panes would move while the user
/// reads or is about to click.
fn heights(screen: u16) -> [usize; 3] {
    match screen {
        TALL.. => [2, 2, 1],
        LOW.. => [1, 1, 1],
        _ => [1, 1, 0],
    }
}

pub struct Status {
    pub needs: Labelled,
    pub now: Labelled,
    notices: Vec<String>,
    notice_width: u16,
    /// With a line that says what to do.
    pub notice_height: u16,
}

impl Status {
    pub fn new(app: &App, screen: Rect) -> Self {
        let width = screen.width as usize;
        let [decisions, agents, note] = heights(screen.height);
        // Long lists must not push everything else away.
        let most = (screen.height / 2).max(2);
        let mut notice_width = screen.width.saturating_sub(2);
        let mut notices = wrap(&app.notice_text(), notice_width.into());
        if notices.len() >= most.into() {
            // The scrollbar needs a column.
            notice_width = notice_width.saturating_sub(1);
            notices = wrap(&app.notice_text(), notice_width.into());
        }
        let notice_height = match notices.len() as u16 {
            0 => 0,
            count => (count + 1).min(most),
        };
        Self {
            needs: needs(app, width, decisions),
            now: now(app, width, agents, note),
            notices,
            notice_width,
            notice_height,
        }
    }
}

fn needs(app: &App, width: usize, lines: usize) -> Labelled {
    // These are explained below the row, with a button. A click here must not allow commands.
    let notes = needs::notes(app.project.as_ref()).into_iter();
    let notes = notes.map(|note| Item {
        text: match note {
            Note::Commands => texts::status::ALLOW_COMMANDS.into(),
            Note::Mistake(_) => texts::status::MISTAKE_IN_SETTINGS.into(),
            Note::Problem(_) => texts::status::PROBLEM.into(),
        },
        model: None,
        color: theme::NEEDS_YOU,
        target: None,
        is_open: false,
        works: false,
        time: None,
    });
    let decisions = app.decisions().into_iter().map(|decision| {
        let (text, color) = decision::name(&decision);
        Item {
            text,
            model: None,
            color,
            target: Some(decision.target),
            is_open: decision.is_open,
            works: false,
            time: decision.since.map(Time::Since),
        }
    });
    let mut items: Vec<_> = notes.chain(decisions).collect();
    let label = match items.len() {
        0 => format!(" {} ", texts::status::NEEDS_YOU),
        count => format!(" {} {count} ", texts::status::NEEDS_YOU),
    };
    // Buttons have a space on both sides, and the open one a mark.
    let widths = items
        .iter()
        .map(|item| Span::raw(&item.text).width() + 2 + usize::from(item.is_open));
    let widths: Vec<_> = widths.collect();
    let room = width.saturating_sub(label.len());
    let times = items.iter().map(|item| item.time.map_or(0, |_| TIME_WIDTH));
    let with_times: Vec<_> = widths.iter().zip(times).map(|(a, b)| a + b).collect();
    let mut packed = pack(&with_times, room, lines, &app.needs_pages);
    let mut places = packed.items.iter();
    if packed.more.is_some() || places.any(|place| place.width < with_times[place.index]) {
        // The titles are more important.
        items.iter_mut().for_each(|item| item.time = None);
        packed = pack(&widths, room, lines, &app.needs_pages);
    }
    Labelled {
        height: lines as u16,
        label,
        items,
        packed,
        empty: vec![cut(texts::status::NOTHING_NEEDED, room)],
        note: None,
    }
}

fn now(app: &App, width: usize, lines: usize, note: usize) -> Labelled {
    let label = format!(" {} ", texts::status::NOW);
    let room = width.saturating_sub(label.len());
    let is_connected = app.connection == Connection::Connected;
    let mut items = Vec::new();
    if is_connected {
        let running = app.assignments.iter().filter(|work| is_running(work));
        items.extend(running.map(|work| Item {
            text: format!("\u{25cf} {}", agent(app, work)),
            model: model::of_running(work),
            color: theme::TEXT,
            target: Some(Target::Show(app.selection_of(work.id))),
            is_open: false,
            works: signs::works(app, work),
            time: Time::of_work(work),
        }));
        if let Some(project) = app.project.as_ref().filter(|project| project.planning) {
            let line = app.planner_activity.as_deref();
            let does = line.map_or("thinks".into(), |line| short(line, &project.path));
            items.push(Item {
                text: format!("\u{25cf} Planner: {does}"),
                model: model::of_planner(app),
                color: theme::PLANNER,
                target: Some(Target::Pane(Pane::Planner)),
                is_open: false,
                works: true,
                time: None,
            });
        }
        let asked = app.project.as_ref().and_then(|one| one.architect_since);
        if asked.is_some() || app.architect_decides() {
            let thinks = app.architect_thinks();
            let text = match (thinks, asked.is_some()) {
                (true, true) => "\u{25cf} Architect: thinks",
                (true, false) => "\u{25cf} Architect: decides",
                (false, true) => "\u{25cb} Architect: has not answered yet",
                (false, false) => "\u{25cb} Architect: has not decided yet",
            };
            items.push(Item {
                text: text.into(),
                model: None,
                color: theme::ARCHITECT,
                target: Some(Target::Pane(Pane::Planner)),
                is_open: false,
                works: thinks,
                time: None,
            });
        }
        let limits = app.project.iter().filter(|_| app.waits_for_limit());
        let limits = limits.flat_map(|project| &project.held_by_limits);
        items.extend(limits.map(|held| Item {
            text: held.text.clone(),
            model: None,
            color: theme::WAITING,
            target: Some(Target::Key(KeyCode::Char('R').into())),
            is_open: false,
            works: false,
            time: None,
        }));
    }
    let reason = if is_connected {
        idle::nothing_runs(app)
    } else {
        texts::status::NO_DAEMON.into()
    };
    let mut empty = wrap(&reason, room);
    let height = lines + note;
    if empty.len() > height {
        let rest = empty.split_off(height - 1).concat();
        empty.push(sentence::fit(&rest, room));
    }
    Labelled {
        height: height as u16,
        label,
        packed: pack(&vec![AGENT_WIDTH; items.len()], room, lines, &app.now_pages),
        empty: if items.is_empty() { empty } else { Vec::new() },
        // If nothing runs, the text above says why.
        note: idle::free_workers(app).filter(|_| note > 0 && !items.is_empty()),
        items,
    }
}

/// Who works on something, and what they do at this moment.
fn agent(app: &App, work: &Assignment) -> String {
    let default = match work.state {
        AssignmentState::Reviewing => "reads the changes",
        AssignmentState::Approved => "brings the work together",
        _ => "gets ready",
    };
    let name = match app.task_of(work.id) {
        _ if !work.group.is_empty() => format!("Tasks {}", numbers_of(work)),
        Some(task) => format!("Task {}", task.0),
        None => cut(&work.title, 24),
    };
    let state = state::of_work(app.known(), work);
    if state == state::State::WorkPausing {
        return format!("{name}: {}", state.words());
    }
    if state.is_adapting() {
        let does = progress::short(app, work).or_else(|| latest(app, work));
        let does = does.map_or(String::new(), |does| format!(": {does}"));
        return format!("{name} {}{does}", state.words());
    }
    // The step says more than the last tool. Only workers have steps, so there is no need to
    // spend space on the role.
    if let Some(step) = progress::short(app, work) {
        return format!("{name}: {step}");
    }
    let does = latest(app, work).unwrap_or_else(|| default.into());
    format!("{name} {}: {does}", role_of(work))
}

/// What an agent did last, in a few words.
pub fn latest(app: &App, work: &Assignment) -> Option<String> {
    let line = app.latest.get(&work.id)?;
    Some(short(line, &app.project.as_ref()?.path))
}

pub fn draw_status(frame: &mut Frame<'_>, app: &App, status: &Status, areas: [Rect; 3]) {
    let [needs, notices, now] = areas;
    let is_urgent = !status.needs.items.is_empty();
    // Also if nothing waits, so that it knows what is new later.
    let strength = app.pulse.strength(app);
    let label = if is_urgent {
        for area in [needs, notices] {
            let background = Style::new().bg(theme::NEEDS_YOU_ROW);
            frame.buffer_mut().set_style(area, background);
        }
        theme::needs_you(strength)
    } else {
        Style::new().fg(theme::SECONDARY)
    };
    let label = label.bold();
    draw_row(frame, app, &status.needs, label, needs, Row::Needs);
    draw_notices(frame, app, status, notices);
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
    let place = Rect {
        width: start,
        ..area
    };
    frame.render_widget(Line::styled(row.label.clone(), label), place);
    if row.items.is_empty() {
        let lines = sentence::lines(app, &row.empty, Style::new().fg(theme::SECONDARY));
        sentence::add_buttons(app, &lines, inner);
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    if let Some((what, why)) = &row.note {
        let y = inner.y + row.packed.lines as u16;
        let place = Rect::new(inner.x, y, inner.width, 1).intersection(inner);
        let room = usize::from(place.width).saturating_sub(what.len() + 1);
        let why = [sentence::fit(why, room)];
        let mut line = sentence::lines(app, &why, Style::new().fg(theme::SECONDARY));
        let what = [what.clone().fg(theme::WARNING).bold(), " ".into()];
        line[0].spans.splice(0..0, what);
        sentence::add_buttons(app, &line, place);
        if !place.is_empty() {
            frame.render_widget(Paragraph::new(line), place);
        }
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
            (Row::Now, Some(Target::Key(_))) => {
                let mut line = style::action("R", texts::status::TRY_NOW_BUTTON);
                let room = place.width.saturating_sub(style::width(&line).into());
                let text = cut(&format!("\u{25cb} {} ", item.text), room);
                line.insert(0, text.fg(item.color));
                line
            }
            (Row::Now, _) => {
                let text = cut(&item.text, place.width);
                let (symbol, rest) = text.split_at(text.chars().next().map_or(0, char::len_utf8));
                let (name, does) = rest.split_at(rest.find(": ").unwrap_or(rest.len()));
                let model = item.model.as_ref().map(|model| format!(", {model}"));
                let room = place.width.saturating_sub(Span::raw(&text).width());
                let model = model.filter(|model| Span::raw(model).width() <= room);
                let symbol = symbol.to_owned().fg(theme::WORKING);
                let mut button = vec![
                    match item.works {
                        true => signs::moving(symbol),
                        false => symbol,
                    },
                    name.to_owned().fg(item.color).bold(),
                    model.unwrap_or_default().fg(theme::SECONDARY),
                    does.to_owned().fg(theme::SECONDARY),
                ];
                if let Some(time) = item.time.map(|time| elapsed::span(app, time)) {
                    let used: usize = button.iter().map(Span::width).sum();
                    if used + 2 + time.width() <= place.width {
                        button.extend([", ".fg(theme::SECONDARY), time]);
                    }
                }
                button
            }
            (_, None) => vec![cut(&item.text, place.width).fg(item.color)],
            (_, Some(_)) => {
                let time = item.time.map_or(0, |_| TIME_WIDTH);
                let room = place.width - time;
                let room = room.saturating_sub(2 + usize::from(item.is_open));
                vec![style::decision(
                    &cut(&item.text, room),
                    item.color,
                    item.is_open,
                )]
            }
        };
        let time = item.time.filter(|_| kind == Row::Needs);
        let after = place.x + usize::from(style::width(&button)) + 1;
        draw(place.line, place.x, button, item.target);
        if let Some(time) = time {
            draw(place.line, after, vec![elapsed::span(app, time)], None);
        }
    }
    if let Some((count, x)) = row.packed.more {
        let button = style::button(&format!("+{count} more"));
        draw(row.packed.lines - 1, x, button, Some(Target::More(kind)));
    }
}

/// Shows what is wrong with the project and which commands need consent. All of it can be read,
/// and the commands can only be allowed after that.
fn draw_notices(frame: &mut Frame<'_>, app: &App, status: &Status, area: Rect) {
    let lines = &status.notices;
    if lines.is_empty() {
        return;
    }
    app.hits.borrow_mut().add_area(area, Area::Notice);
    let width = status.notice_width;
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
    let part = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Notices, place, part);

    let is_long = count > visible;
    let part = format!(
        "Lines {}-{} of {count}",
        first + 1,
        (first + visible).min(count)
    );
    let (button, about) = match (app.notices.is_complete(&text), app.untrusted().is_empty()) {
        (true, true) if !is_long => return,
        (true, false) if is_long => (texts::status::ALLOW_BUTTON, part),
        (true, false) => (texts::status::ALLOW_BUTTON, String::new()),
        (_, true) => (texts::status::READ_ON_BUTTON, part),
        (false, false) => (
            texts::status::READ_ON_BUTTON,
            format!("{} {part}", texts::status::READ_BEFORE_ALLOWING),
        ),
    };
    let place = Rect::new(place.x, area.y + height, width, area.height - height);
    let mut line = style::action("t", button);
    let size = style::width(&line);
    // A click that was meant for reading on must not allow anything.
    let reacts = Rect {
        width: size,
        ..place
    }
    .intersection(place);
    let mut hits = app.hits.borrow_mut();
    hits.add_decision(reacts, Target::Trust, &format!("{button} {text}"));
    let about = cut(&about, usize::from(width.saturating_sub(size + 1)));
    line.extend([" ".into(), about.fg(theme::NEEDS_YOU).bold()]);
    frame.render_widget(Line::from(line), place);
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
            " {}/{} workers ",
            project.runs, project.max_workers
        ));
    }
    match app.connection {
        Connection::Connected => {}
        Connection::Reconnecting => {
            state.push(format!(" {} ", texts::status::CONNECTING).fg(theme::WARNING))
        }
        Connection::DaemonStopped => {
            state.push(format!(" {} ", texts::status::DAEMON_STOPPED).fg(theme::FAILED))
        }
    }
    let columns = |spans: &[Span<'_>]| spans.iter().map(Span::width).sum::<usize>();
    let path = app.project.as_ref().map(|p| p.path.display().to_string());
    let path = path.unwrap_or_else(|| "choreographer".into());
    let path = path.replace(char::is_control, " ");
    let name = path.rsplit('/').next().unwrap_or_default().to_owned();
    let name_width = Span::raw(&name).width() + 2;
    let mut free = width.saturating_sub(columns(&state) + name_width);

    // Without a project, there is nothing to find.
    let can_find = app.opening.failed.is_none();
    // The key of find comes before the button for promoting, and is kept for the case that the
    // long text does not fit.
    let key = vec![style::key("/").bg(theme::BUTTON)];
    let key_width = match can_find && columns(&key) <= free {
        true => columns(&key),
        false => 0,
    };
    free -= key_width;

    // The longest text that fits.
    let limits = limits(&app.limits, &Zoned::now());
    // It gives way to everything but the directory, the workers and long texts about the limits.
    // The shortest name is kept even if the limits are left out.
    let shortest = limits.last().map_or(0, |line| line.width() + 1);
    let ready = app
        .ready_for_main()
        .filter(|_| app.connection == Connection::Connected);
    let [longer, middle, promote] = ready.map(ready::buttons).unwrap_or_default();
    let ready = [longer, middle]
        .into_iter()
        .find(|button| columns(button) + 1 + shortest <= free)
        .or(Some(promote).filter(|button| columns(button) <= free))
        .unwrap_or_default();
    let ready_width = columns(&ready);
    free = free.saturating_sub(ready_width + usize::from(ready_width > 0));

    // The long text of find takes the place of its key if the limits still have room.
    let long = style::action("/", texts::status::FIND_BUTTON);
    let room = free + key_width;
    let fits_long = can_find
        && columns(&long) <= room
        && (limits.is_empty() || limits.iter().any(|l| l.width() < room - columns(&long)));
    let find = match (fits_long, key_width > 0) {
        (true, _) => long,
        (false, true) => key,
        (false, false) => Vec::new(),
    };
    let find_width = columns(&find);
    free = room.saturating_sub(find_width);
    // The user looks at this when they want to, so it gives way, too.
    let is_connected = app.connection == Connection::Connected;
    let buttons = settled::buttons(app).into_iter().filter(|_| is_connected);
    let mut buttons = buttons.filter(|button| columns(button) + 2 + shortest <= free);
    let decisions = buttons.next().unwrap_or_default();
    let decisions_width = columns(&decisions);
    free -= decisions_width + 2 * usize::from(decisions_width > 0);
    let mut limits = limits.into_iter().filter(|line| line.width() < free);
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
    if ready_width > 0 {
        let start = area.x + columns(&spans) as u16;
        let place = Rect::new(start, area.y, ready_width as u16, area.height);
        let key = KeyCode::Char('P').into();
        app.hits.borrow_mut().add(place, Target::Key(key));
        spans.extend(ready);
    }
    if decisions_width > 0 {
        spans.push(" ".into());
        let start = area.x + columns(&spans) as u16;
        let place = Rect::new(start, area.y, decisions_width as u16, area.height);
        app.hits.borrow_mut().add(place, Target::Decisions);
        spans.extend(decisions);
    }
    frame.render_widget(Line::from(spans), area);
    let end = area.right() - find_width as u16;
    if find_width > 0 {
        let place = Rect::new(end, area.y, find_width as u16, area.height);
        let key = KeyCode::Char('/').into();
        app.hits.borrow_mut().add(place, Target::Key(key));
        frame.render_widget(Line::from(find), place);
    }
    let size = (limits.width() as u16).min(area.width);
    let place = Rect::new(end - size, area.y, size, area.height);
    frame.render_widget(limits, place);
}

/// What is left of the limits, from the longest text to the shortest. Empty if nothing is known.
fn limits(limits: &Limits, now: &Zoned) -> Vec<Line<'static>> {
    let known: Vec<_> = limits.known().collect();
    if known.is_empty() {
        return Vec::new();
    }
    let seconds = now.timestamp().as_second();
    let age = limits.old_age(seconds).unwrap_or_default();
    let reset = |window: &Window| match window.resets_at {
        Some(at) if window.has_reset(seconds) => format!(" {}", time(at, now)),
        Some(at) => format!(", resets {}", time(at, now)),
        None => String::new(),
    };
    let line = |has_reset: bool, start: &str| {
        let mut spans = Vec::new();
        for (name, window) in &known {
            let left = window.left(seconds);
            spans.push(format!("{name}: ").fg(theme::SECONDARY));
            spans.push(left.words().fg(color_of(left.level())).bold());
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

fn color_of(level: Level) -> Color {
    match level {
        Level::Good => theme::DONE,
        Level::Low => theme::WARNING,
        Level::Critical => theme::FAILED,
        Level::Unknown => theme::SECONDARY,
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
    use crate::app::help::Help;
    use crate::app::tests::{
        activity, assignment, event, opened, planned_work, press, propose, working,
    };
    use crate::view::tests::{button, cells, click_at, sized, used};
    use choreographer_core::limits::{FIVE_HOUR, SEVEN_DAY};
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

    /// How many rows there are from `NEEDS YOU` to the panes, and where `NOW` begins.
    fn places((_, height): (u16, u16)) -> (usize, usize) {
        match height {
            30.. => (5, 2),
            24.. => (3, 1),
            _ => (2, 1),
        }
    }

    #[test]
    fn the_panes_stay_where_they_are() {
        use AssignmentState::{Failed, InReview, NeedsInput};
        let many = [NeedsInput, InReview, InReview, InReview, Failed, Failed];
        let apps = [
            opened(ProjectState::Active, &[]),
            planned_work(&[NeedsInput]),
            planned_work(&many),
            busy(),
        ];
        for size in SIZES {
            let (count, now) = places(size);
            for app in &apps {
                let top = top(app, size);
                assert_eq!(top.len(), count, "{top:?}");
                assert!(top[now].starts_with(" NOW "), "{top:?}");
            }
            // The row is one block, also where it is empty.
            let cells = cells(&apps[1], size.0, size.1);
            for row in &cells[1..=now] {
                assert_eq!(row.last().unwrap().bg, theme::NEEDS_YOU_ROW);
            }
        }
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
                top[places(size).1].starts_with(" NOW Nothing runs: there is "),
                "{top:?}"
            );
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
            let now = &top[places(size).1];
            assert!(now.contains("everything waits for "), "{top:?}");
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
                assert_eq!(top.len(), places(size).0, "{top:?}");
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
            app.assignments[index].runs = vec![RunUsage {
                kind,
                cost,
                model: None,
                started_at: None,
                ended_at: None,
            }];
        }
        app.project.as_mut().unwrap().planning = true;
        for (id, line) in [(11, "> Bash: cargo test"), (13, "$ ./check")] {
            event(&mut app, activity(id, line));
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
                assert_eq!(top.len(), places(size).0, "{top:?}");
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
    fn a_running_agent_shows_its_model_if_there_is_room() {
        let mut app = busy();
        let without = SIZES.map(|size| top(&app, size));
        app.project.as_mut().unwrap().planner_model = Some("claude-fable-5-2".into());
        for (index, name) in [(0, "claude-opus-5-6"), (1, "claude-sonnet-5-6-20261015")] {
            app.assignments[index].runs[0].model = Some(name.into());
        }
        let texts = [
            "\u{25cf} Task 1 worker, Opus 5.6: runs cargo test ",
            "\u{25cf} Task 2 reviewer, Sonnet 5.6: reads the changes ",
            "\u{25cf} Task 3 merge: runs ./check ",
            "\u{25cf} Planner, Fable 5.2: reads src/orders.rs ",
        ];
        for size in [(200, 60), (120, 40)] {
            let shown = top(&app, size).join("\n");
            for text in texts {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        }
        // Nothing else gives way to it.
        for (size, without) in SIZES.into_iter().zip(without).skip(2) {
            assert_eq!(top(&app, size), without);
        }
        let line = format!("> Bash: cargo test {}", "x".repeat(60));
        event(&mut app, activity(11, &line));
        let shown = top(&app, (200, 60)).join("\n");
        assert!(
            shown.contains("Task 1 worker: runs cargo test xx"),
            "{shown}"
        );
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
        let line: Vec<_> = rows[3].iter().map(|cell| cell.symbol()).collect();
        let column = line.windows(4).position(|w| w == ["P", "l", "a", "n"]);
        click_at(&mut app, column.unwrap() as u16, 3);
        assert_eq!(app.panes.focused(), Pane::Planner);
    }

    /// 14:00 on a Monday.
    fn monday() -> Zoned {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        date(2026, 12, 28).at(14, 0, 0, 0).to_zoned(zone).unwrap()
    }

    /// Limits that were reported some minutes ago and reset in some hours.
    fn known(minutes: i64, five_hour: i64, seven_day: i64) -> Limits {
        known_at(&monday(), minutes, five_hour, seven_day)
    }

    /// Like `known`, counted from `at` instead of Monday.
    fn known_at(at: &Zoned, minutes: i64, five_hour: i64, seven_day: i64) -> Limits {
        let now = at.timestamp().as_second();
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
            app.output.show(["some text"]);
            for help in [Help::Closed, Help::Complete] {
                app.help = help;
                app.limits = Limits::default();
                assert!(sized(&app, width, 120).contains('$'));
                event(
                    &mut app,
                    Event::LimitsChanged {
                        limits: known_at(&Zoned::now(), 1, 2, 72),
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

    #[test]
    fn promote_stays_when_the_limits_give_way_and_a_click_opens_the_list() {
        use choreographer_core::project::ReadyForMain;
        let mut app = opened(ProjectState::Active, &[]);
        let ready = ReadyForMain {
            main: Some("main".into()),
            commit: "abc".into(),
            commits: 3,
            work: Vec::new(),
        };
        app.project.as_mut().unwrap().ready_for_main = Some(Box::new(ready));
        app.limits = known_at(&Zoned::now(), 1, 2, 72);
        let size = (40, 40);
        let shown = sized(&app, size.0, size.1);
        let first = shown.lines().next().unwrap();
        assert!(first.contains(" P Promote "), "{first}");
        assert!(!first.contains("5h"), "{first}");
        let row = &cells(&app, size.0, size.1)[0];
        let symbols: Vec<_> = row.iter().map(|cell| cell.symbol()).collect();
        let word: Vec<_> = "Promote".chars().map(|c| c.to_string()).collect();
        let start = symbols.windows(word.len()).position(|w| w == word);
        let column = start.expect("Promote is in the first line") - 2;
        click_at(&mut app, column as u16, 0);
        assert!(app.ready.is_some());
    }
}
