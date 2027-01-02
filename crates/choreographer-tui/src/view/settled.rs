//! What connected agents decided: the button at the top that says that there is something new, and
//! the list in the window about them.

use super::{chat, cut, draw_keys, draw_rows, draw_scrollbar, find, style, who, wrap_lines};
use crate::app::App;
use crate::app::permissions::PermissionList;
use crate::app::scrollbars::Scrolled;
use crate::app::settled::{Decisions, Tab};
use crate::mouse::{Area, Target};
use crate::theme;
use choreographer_core::assignment::Assignment;
use choreographer_core::graph::listed;
use choreographer_core::question::title;
use choreographer_core::settled::{Settled, SettledBy, Subject, Work};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

const WIDTH: u16 = 118;
const HEIGHT: u16 = 38;
/// Below this width, there is only room for the list or for one entry.
const WIDE: u16 = 90;
/// Below this height, an entry of the list has two lines instead of three.
const HIGH: u16 = 24;
const UNREAD: &str = "\u{25cf}";

/// The buttons that open the list, the longest first. Empty if everything was read.
pub fn buttons(app: &App) -> Vec<Vec<Span<'static>>> {
    let texts = match app.new_decisions() {
        0 => return Vec::new(),
        1 => ["1 new decision".into(), "1 new".into()],
        count => [format!("{count} new decisions"), format!("{count} new")],
    };
    texts.map(|text| style::action("E", &text)).to_vec()
}

/// The tabs of the window, in the line with its title. Returns whether the button that marks all as
/// read has no room there.
pub fn draw_tabs(frame: &mut Frame<'_>, app: &App, list: &PermissionList, window: Rect) -> bool {
    let title = Rect::new(window.x + 1, window.y, window.width.saturating_sub(2), 1);
    let title = title.intersection(window);
    let count = |count| match count {
        0 => String::new(),
        count => format!(" {count} new"),
    };
    let tabs = [
        (Tab::Decisions, texts::decisions::TAB, app.new_decisions()),
        (
            Tab::Permissions,
            texts::permissions::TAB,
            app.new_permissions(),
        ),
    ];
    let tabs = tabs.map(|(tab, name, new)| {
        let is_open = tab == list.tab;
        let name = format!("{name}{}", count(new));
        (style::switch(None, &name, is_open), is_open)
    });
    let needed: u16 = tabs.iter().map(|(tab, _)| style::width(tab) + 1).sum();
    // The name of the window gives way to them.
    let name = style::focused_title(texts::decisions::WINDOW);
    let mut x = title.x;
    if name.width() as u16 + 1 + needed <= title.width {
        x += name.width() as u16 + 1;
    } else {
        let band = Style::new()
            .fg(theme::TITLE_FOCUSED)
            .bg(theme::TITLE_FOCUSED);
        frame.render_widget(
            Span::styled("\u{2501}".repeat(title.width.into()), band),
            title,
        );
    }
    let mut hits = app.hits.borrow_mut();
    for (tab, is_open) in tabs {
        let place = Rect::new(x, title.y, style::width(&tab), 1).intersection(title);
        x += style::width(&tab) + 1;
        if !is_open {
            hits.add(place, Target::Key(KeyCode::Tab.into()));
        }
        frame.render_widget(Line::from(tab), place);
    }
    let all = style::action("a", texts::decisions::MARK_ALL_AS_READ);
    let width = style::width(&all);
    let is_wanted = list.tab == Tab::Decisions && app.new_decisions() > 0;
    let has_room = x + width <= title.right();
    if is_wanted && has_room {
        let place = Rect::new(title.right() - width, title.y, width, 1);
        hits.add(place, Target::Key(KeyCode::Char('a').into()));
        frame.render_widget(Line::from(all), place);
    }
    is_wanted && !has_room
}

pub fn draw_list(frame: &mut Frame<'_>, app: &App, list: &PermissionList) {
    let screen = frame.area();
    let is_narrow = screen.width < WIDE;
    let is_low = screen.height < HIGH;
    // Its size does not depend on what is in it, so nothing moves when something arrives.
    let around = if is_narrow { 2 } else { 4 };
    let width = screen.width.saturating_sub(around).min(WIDTH);
    let height = screen.height.saturating_sub(if is_low { 2 } else { 4 });
    let height = height.min(HEIGHT);
    let x = screen.x + (screen.width.saturating_sub(width)) / 2;
    let y = screen.y + (screen.height.saturating_sub(height)) / 2;
    let area = Rect::new(x, y, width, height).intersection(screen);
    let inner = find::draw_box(
        frame,
        app,
        texts::decisions::WINDOW,
        area,
        Area::Permissions,
    );
    let lacks_button = draw_tabs(frame, app, list, area);
    let decisions = &list.decisions;
    decisions.is_narrow.set(is_narrow);
    let mut hints = vec![
        ("esc", texts::windows::CLOSE_HINT),
        ("\u{2191}\u{2193}", texts::windows::MOVE_HINT),
    ];
    if decisions.entries.is_empty() {
        let (text, color) = match &decisions.problem {
            Some(problem) => (
                format!("The decisions are not known: {problem}"),
                theme::FAILED,
            ),
            None if !decisions.is_known => (texts::decisions::READING.into(), theme::SECONDARY),
            None => (texts::decisions::EMPTY.into(), theme::SECONDARY),
        };
        let lines = wrap_lines(&text, inner.width.into(), Style::new().fg(color));
        draw_rows(frame, lines, inner);
        hints.truncate(1);
    } else if !is_narrow {
        let wanted = (inner.width * 2 / 5).clamp(34, 46);
        let [left, right] = Layout::horizontal([Constraint::Length(wanted), Constraint::Fill(1)])
            .spacing(3)
            .areas(inner);
        draw_entries(frame, app, decisions, is_low, left);
        draw_entry(frame, app, decisions, right);
        hints.push(super::MORE);
    } else if decisions.covers_list() {
        draw_entry(frame, app, decisions, inner);
        hints[0].1 = texts::decisions::BACK_TO_LIST_HINT;
        hints.insert(1, super::MORE);
    } else {
        draw_entries(frame, app, decisions, is_low, inner);
        hints.insert(0, ("enter", texts::windows::SHOW_HINT));
        if decisions.chosen().is_some_and(|entry| !entry.is_read) {
            hints.insert(1, ("r", texts::decisions::MARK_AS_READ_HINT));
        }
    }
    if lacks_button {
        // A narrow window has no room for the last ones.
        hints.insert(1, ("a", texts::decisions::MARK_ALL_AS_READ_HINT));
    }
    hints.push(("tab", texts::permissions::TAB_HINT));
    draw_keys(frame, app, area, area.width, &hints);
}

fn draw_entries(frame: &mut Frame<'_>, app: &App, decisions: &Decisions, is_low: bool, area: Rect) {
    // The first line always stays free for what arrives, and the last one for what is loading.
    let [top, rows, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let height = if is_low { 2 } else { 3 };
    let visible = usize::from(rows.height / height).max(1);
    let first = decisions.first(visible);
    decisions.visible.set(visible);
    let shown = &decisions.entries[first..];
    if let Some(entry) = shown.first() {
        decisions.top.set(Some(entry.id));
        decisions.seen.set(decisions.seen.get().max(Some(entry.id)));
    }
    let newer = decisions.newer();
    if newer > 0 {
        let button = style::action("G", &format!("\u{2191} {newer} newer"));
        let place = Rect::new(top.x, top.y, style::width(&button), 1).intersection(top);
        let key = KeyCode::Char('G').into();
        app.hits.borrow_mut().add(place, Target::Key(key));
        frame.render_widget(Line::from(button), place);
    }
    for (index, entry) in shown.iter().take(visible).enumerate() {
        let y = rows.y + index as u16 * height;
        let place = Rect::new(rows.x, y, rows.width, height).intersection(rows);
        let is_chosen = first + index == decisions.row();
        if is_chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let lines = row(app, entry, is_chosen, place.width.into());
        for (line, place) in lines.into_iter().zip(place.rows()) {
            frame.render_widget(line, place);
        }
        app.hits.borrow_mut().add(place, Target::Decision(entry.id));
    }
    let lines = [first, visible, decisions.entries.len()];
    draw_scrollbar(frame, &app.hits, Scrolled::Decisions, rows, lines);
    let (text, color) = match &decisions.problem {
        Some(problem) => (
            format!("Older ones are not known: {problem}"),
            theme::FAILED,
        ),
        None if decisions.is_loading() => (texts::decisions::LOADING_OLDER.into(), theme::QUIET),
        None => return,
    };
    let text = cut(&text, bottom.width.into());
    frame.render_widget(Line::from(text.fg(color)), bottom);
}

/// An entry in the list. A low screen leaves out the last line.
fn row(app: &App, entry: &Settled, is_chosen: bool, width: usize) -> [Line<'static>; 3] {
    let time = day_and_time(app, entry.at, true);
    let mark = if is_chosen { style::CURRENT } else { " " };
    let dot = if entry.is_read { " " } else { UNREAD };
    let room = width.saturating_sub(5 + Span::raw(&time).width());
    let name = match &entry.by {
        SettledBy::Connected { name } if !name.is_empty() => name,
        _ => texts::decisions::UNNAMED_AGENT,
    };
    let name = cut(name, room);
    let free = " ".repeat(room.saturating_sub(Span::raw(&name).width()) + 1);
    let mut name = name.fg(theme::TEXT);
    let (mut about, mut asked) = (theme::TEXT, theme::SECONDARY);
    if entry.is_read {
        name = name.fg(theme::SECONDARY);
        (about, asked) = (theme::SECONDARY, theme::QUIET);
    } else {
        name = name.bold();
    }
    let room = width.saturating_sub(5);
    let mut subject = subject(entry).fg(about);
    subject.content = cut(&subject.content, room).into();
    if !entry.is_read {
        subject = subject.bold();
    }
    [
        Line::from(vec![
            mark.fg(theme::ACCENT),
            dot.fg(theme::ACCENT),
            " ".into(),
            name,
            free.into(),
            time.fg(theme::QUIET),
        ]),
        Line::from(vec!["   ".into(), subject]),
        Line::from(vec!["   ".into(), cut(&asked_for(entry), room).fg(asked)]),
    ]
}

/// The time, with the day if that is not today. The list has only room for one of them.
fn day_and_time(app: &App, at: i64, is_short: bool) -> String {
    let day = |at| chat::zoned(app, at).date();
    let (then, today) = (day(at), day((app.clock)()));
    let time = chat::time(app, at);
    let name = chat::day_name(then, today);
    match (then == today, is_short) {
        (true, true) => time,
        (false, true) => name,
        (_, false) => format!("{name}, {time}"),
    }
}

/// What the decision was about, in one line.
fn subject(entry: &Settled) -> String {
    let of_work = |work: &Work| match work.tasks.as_slice() {
        [] => work.title.clone(),
        [task] => format!("Task {}  {}", task.0, work.title),
        tasks => format!("Tasks {}", listed(tasks)),
    };
    match &entry.subject {
        Subject::WorkerQuestion { work, .. }
        | Subject::Approach { work, .. }
        | Subject::FinishedWork { work, .. } => of_work(work),
        Subject::PlannerQuestion { .. } => texts::decisions::OF_PLANNER.into(),
        Subject::IdeaQuestion { title, .. } => format!("Idea  {title}"),
    }
}

/// The question in one line, or what was decided about an approach or finished work.
fn asked_for(entry: &Settled) -> String {
    match &entry.subject {
        Subject::Approach {
            version,
            is_approved,
            ..
        } => decided(*is_approved, *version),
        Subject::FinishedWork { is_approved, .. } => decided_work(*is_approved).into(),
        _ => title(&entry.parts),
    }
}

fn decided(is_approved: bool, version: u32) -> String {
    match is_approved {
        true => format!("Approved the approach, version {version}"),
        false => format!("Asked for changes of the approach, version {version}"),
    }
}

fn decided_work(is_approved: bool) -> &'static str {
    match is_approved {
        true => texts::decisions::APPROVED_WORK,
        false => texts::decisions::ASKED_FOR_CHANGES,
    }
}

fn draw_entry(frame: &mut Frame<'_>, app: &App, decisions: &Decisions, area: Rect) {
    let Some(entry) = decisions.chosen() else {
        return;
    };
    app.hits.borrow_mut().add_area(area, Area::Decision);
    let is_roomy = area.height >= 14;
    let free = u16::from(is_roomy);
    let [top, _, text, _, bottom] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(free),
        Constraint::Fill(1),
        Constraint::Length(free),
        Constraint::Length(1),
    ])
    .areas(area);
    let width = usize::from(area.width);
    let mut end = day_and_time(app, entry.at, false);
    if !entry.is_read {
        end += &format!("  {UNREAD} new");
    }
    let room = width.saturating_sub(Span::raw(&end).width() + 2);
    let name = who::connected(Some(&entry.by)).unwrap_or_default();
    let name = cut(&name, room);
    let head = [
        Line::from(vec![
            name.clone().fg(theme::AGENT).bold(),
            " ".repeat(room.saturating_sub(Span::raw(&name).width()) + 2)
                .into(),
            end.fg(theme::SECONDARY),
        ]),
        Line::from(cut(&subject(entry), width).fg(theme::TEXT).bold()),
    ];
    for (line, place) in head.into_iter().zip(top.rows()) {
        frame.render_widget(line, place);
    }
    let lines = entry_lines(app, entry, width);
    let visible = usize::from(text.height);
    let first = super::from_top(lines.len(), &decisions.scroll, text);
    let count = lines.len();
    let shown = lines.into_iter().skip(first).take(visible).collect();
    draw_rows(frame, shown, text);
    draw_scrollbar(
        frame,
        &app.hits,
        Scrolled::Decision,
        text,
        [first, visible, count],
    );
    let place = match &entry.subject {
        Subject::WorkerQuestion { .. }
        | Subject::Approach { .. }
        | Subject::FinishedWork { .. } => texts::decisions::GO_TO_TASK,
        Subject::IdeaQuestion { .. } => texts::decisions::GO_TO_IDEA,
        Subject::PlannerQuestion { .. } => texts::decisions::GO_TO_QUESTION,
    };
    let mut buttons = vec![(KeyCode::Enter, style::action("enter", place))];
    if !entry.is_read {
        let mark = style::action("r", texts::decisions::MARK_AS_READ);
        buttons.push((KeyCode::Char('r'), mark));
    }
    let mut x = bottom.x;
    for (key, button) in buttons {
        let place = Rect::new(x, bottom.y, style::width(&button), 1).intersection(bottom);
        x += style::width(&button) + 1;
        app.hits.borrow_mut().add(place, Target::Key(key.into()));
        frame.render_widget(Line::from(button), place);
    }
}

/// Everything that was asked and decided.
fn entry_lines(app: &App, entry: &Settled, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut add = |name: &str, text: &str| {
        if text.is_empty() {
            return;
        }
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(style::section(name.to_owned()));
        lines.extend(app.markdown.format(text, width).to_vec());
    };
    if let Subject::Approach {
        version,
        is_approved,
        comment,
        ..
    } = &entry.subject
    {
        add(texts::decisions::DECISION, &decided(*is_approved, *version));
        add(texts::decisions::COMMENT, comment);
    }
    if let Subject::FinishedWork {
        is_approved,
        changes,
        ..
    } = &entry.subject
    {
        add(texts::decisions::DECISION, decided_work(*is_approved));
        add(texts::decisions::CHANGES, changes);
    }
    let [question, answer] = match entry.parts.len() {
        0 | 1 => [texts::decisions::QUESTION, texts::decisions::ANSWER],
        _ => [texts::decisions::QUESTIONS, texts::decisions::ANSWERS],
    };
    add(question, &entry.question());
    add(answer, &entry.answer());
    add(texts::decisions::REASON, &entry.reason);
    lines
}

/// What connected agents and the architect decided about this work, for its output: the questions of
/// its worker that they answered, and then the reviews.
pub fn decided_lines(app: &App, work: &Assignment, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut add = |who: Option<String>, at: i64, texts: &[(&'static str, &str)]| {
        let head = format!(
            "{}  {}",
            who.unwrap_or_default(),
            day_and_time(app, at, false)
        );
        let width = width.saturating_sub(2);
        let mut block = wrap_lines(&head, width, Style::new().fg(theme::AGENT).bold());
        for (name, text) in texts.iter().filter(|(_, text)| !text.is_empty()) {
            block.push(name.fg(theme::SECONDARY).into());
            block.extend(app.markdown.format(text, width).to_vec());
        }
        lines.extend(super::with_bar(block, theme::AGENT));
        lines.push(Line::default());
    };
    for answered in &work.answered {
        let texts = [
            (texts::decisions::QUESTION, &*answered.question),
            (texts::decisions::ANSWER, &answered.answer),
            (texts::decisions::REASON, &answered.reason),
        ];
        add(who::answered(Some(&answered.by)), answered.at, &texts);
    }
    for one in &work.work_decisions {
        let texts = [
            (texts::decisions::CHANGES, &*one.changes),
            (texts::decisions::REASON, &one.reason),
        ];
        add(who::reviewed(&one.by, one.is_approved), one.at, &texts);
    }
    lines
}
