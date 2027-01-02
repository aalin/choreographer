//! The ideas that the user discusses before any task exists: all of them at the left, the
//! conversation about one in the middle, and its open questions, decisions and draft at the right.
//! With less room, a switch above the conversation leads to these, and at last there is only the
//! list or the conversation.

use super::{
    Hint, SELECTED, UNSENT, advice, chat, cut, draft, draw_background, draw_keys, draw_message,
    draw_scrollbar, draw_text, find::age, form_height, handed_over, message_form, paused, question,
    style, who, with_lead,
};
use crate::app::App;
use crate::app::choosing::{Asked, Kept};
use crate::app::handed_over::Handed;
use crate::app::ideas::{Idea, Reading};
use crate::app::scrollbars::Scrolled;
use crate::form::Purpose;
use crate::mouse::{Area, Target};
use crate::panes::GAP;
use crate::selection::{Region, decoration};
use crate::theme::{self, Color};
use choreographer_core::assignment::Question;
use choreographer_core::doing::short;
use choreographer_core::graph::Author;
use choreographer_core::idea::{Decision, IdeaId, IdeaState};
use choreographer_core::protocol::Speaker;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;

/// From this width on, the list and the conversation are side by side.
const WIDE: u16 = 100;
const LIST: Range<u16> = 28..40;
/// Below this height, each idea has a single line.
const TALL: u16 = 12;
/// From this width on, the questions, decisions and draft have a column of their own.
const THREE: u16 = 110;
const SETTLED: Range<u16> = 36..60;
/// In a narrower column, the options of a question cannot be read well.
const READABLE: u16 = 40;
/// The most lines for what the architect says about a question.
const ADVICE: usize = 4;

pub fn draw_ideas(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.ideas.is_narrow.set(area.width < WIDE);
    let list = match (app.ideas.shows_list(), app.ideas.shows_talk()) {
        (true, true) => (area.width / 4).clamp(LIST.start, LIST.end),
        (true, false) => area.width,
        (false, _) => 0,
    };
    let gap = if app.ideas.is_narrow.get() { 0 } else { GAP };
    let [list, rest] = Layout::horizontal([Constraint::Length(list), Constraint::Fill(1)])
        .spacing(gap)
        .areas(area);
    let choosing = app.choosing();
    let has_settled = app.ideas.has_settled() || choosing.is_some();
    let has_column = has_settled && area.width >= THREE;
    app.ideas.has_switch.set(has_settled && !has_column);
    let (talk, column) = if has_column {
        let width = (area.width / 3).clamp(SETTLED.start, SETTLED.end);
        let [talk, column] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(width)])
            .spacing(gap)
            .areas(rest);
        (talk, Some(column))
    } else {
        (rest, None)
    };
    if let Some(kept) = choosing {
        let has_room = column.is_some_and(|column| {
            let inner = inside(column);
            column.width >= READABLE && question::fits(app, kept, inner)
        });
        if !has_room {
            // It stays there, so that it does not jump from one question to the next.
            app.ideas.list_covers.set(true);
        }
    }
    let covers = app.ideas.list_covers.get();
    if app.ideas.shows_list() {
        draw_list(frame, app, list);
    }
    if !app.ideas.shows_talk() {
        return;
    }
    match choosing.filter(|_| covers) {
        Some(kept) => draw_answering(frame, app, kept, talk),
        None => draw_idea(frame, app, talk),
    }
    let Some(column) = column else {
        return;
    };
    match choosing.filter(|_| !covers) {
        Some(kept) => draw_answering(frame, app, kept, column),
        None => draw_column(frame, app, column),
    }
}

/// What [`draw_background`] leaves free in a pane.
fn inside(area: Rect) -> Rect {
    Rect::new(
        area.x + 1,
        area.y + 1,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    )
}

/// The list in which the user answers, with the box for a text below it.
fn draw_answering(frame: &mut Frame<'_>, app: &App, kept: &Kept, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Settled);
    let buttons: &[_] = if app.ideas.list_covers.get() {
        &[BACK]
    } else {
        &[]
    };
    let inner = draw_frame(frame, app, area, true, texts::ideas::ANSWERING, buttons);
    let form = app.form.as_ref();
    let form = form.filter(|form| matches!(form.purpose, Purpose::Answer { .. }));
    question::draw_answering(frame, app, kept, form, inner);
}

/// The lines of the questions, the decisions and the draft, and what can be clicked in them.
#[derive(Default)]
pub struct Settled {
    /// The title of the pane has the first heading.
    is_titled: bool,
    pub lines: Vec<Line<'static>>,
    /// The line, its columns and what a click there does.
    pub targets: Vec<(usize, Range<u16>, Target)>,
    /// The lines of the current question.
    current: Range<usize>,
    pub draft: Range<usize>,
}

impl Settled {
    pub fn heading(&mut self, text: &str) {
        if !self.lines.is_empty() {
            self.lines.push(Line::default());
        } else if self.is_titled {
            return;
        }
        self.lines.push(style::section(text));
    }
}

/// The open questions, and below them the decisions, the draft and the tasks that came from it.
/// With `is_titled`, the title of the pane has the first heading.
fn settled(app: &App, idea: &Idea, width: u16, is_titled: bool) -> Settled {
    let mut all = Settled {
        is_titled,
        ..Settled::default()
    };
    let questions = idea.questions();
    let current = idea.current_question();
    // Only one of several questions has a mark.
    let indent = if questions.len() > 1 { width.min(2) } else { 0 };
    if !questions.is_empty() {
        all.heading(&format!("OPEN QUESTIONS {}", questions.len()));
    }
    for (index, question) in questions.iter().enumerate() {
        if index > 0 {
            all.lines.push(Line::default());
        }
        let start = all.lines.len();
        let is_current = current == Some(question.id);
        let mut lines = question_lines(app, idea, question, usize::from(width - indent));
        if questions.len() > 1 {
            let mark = if is_current { style::CURRENT } else { " " };
            let mark = format!("{mark} ").fg(theme::NEEDS_YOU).bold();
            lines = with_lead(lines, mark);
        }
        all.lines.extend(lines);
        let target = Target::IdeaQuestion(idea.summary.id, Some(question.id));
        let rows = start..all.lines.len();
        all.targets.extend(rows.map(|row| (row, 0..width, target)));
        if is_current {
            let asked = Asked::Idea(idea.summary.id, question.id);
            let architect = app.architect_button(Handed::Question(asked));
            let architect = architect.map(|text| ('J', "J", text));
            let buttons = [
                ('a', "a", texts::ideas::ANSWER_BUTTON),
                ('X', "X", texts::ideas::DISMISS_BUTTON),
            ];
            let empty = || Line::from(decoration(" ".repeat(indent.into())));
            let (mut line, mut x) = (empty(), indent);
            for (key, name, text) in buttons.into_iter().chain(architect) {
                let button = style::action(name, text);
                if x > indent && x + style::width(&button) > width {
                    all.lines.push(std::mem::replace(&mut line, empty()));
                    x = indent;
                }
                let end = x + style::width(&button);
                let target = Target::Key(KeyCode::Char(key).into());
                all.targets.push((all.lines.len(), x..end, target));
                line.spans.extend(button.into_iter().map(decoration));
                line.spans.push(decoration(" "));
                x = end + 1;
            }
            all.lines.push(line);
            all.current = start..all.lines.len();
        }
    }
    if !idea.decisions.is_empty() {
        all.heading(&format!("DECISIONS {}", idea.decisions.len()));
        for decision in &idea.decisions {
            all.lines
                .extend(decision_lines(app, idea, decision, width.into()));
        }
    }
    draft::add_draft(app, idea, width, &mut all);
    draft::add_tasks(app, idea, width, &mut all);
    all
}

/// The question with the titles of its options. The list to answer it explains them.
fn question_lines(app: &App, idea: &Idea, question: &Question, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (number, part) in (1..).zip(&question.parts) {
        if question.parts.len() > 1 {
            let text = format!("Question {number} of {}", question.parts.len());
            lines.push(text.fg(theme::SECONDARY).into());
        }
        lines.extend(app.markdown.format(&part.question, width).to_vec());
        for option in &part.options {
            let text = app.markdown.format(&option.title, width.saturating_sub(2));
            let lead = "\u{25cb} ".fg(theme::NEEDS_YOU);
            lines.extend(with_lead(text.to_vec(), lead));
        }
    }
    lines.extend(advice::in_short(question, width));
    let state = question.handed_over.as_ref();
    if let Some((text, style)) = handed_over::status(app, state) {
        lines.push(Line::styled(cut(&text, width), style));
    }
    // The list to answer the question has all of it.
    let mut outcome = handed_over::outcome(&app.markdown, state, width);
    if outcome.len() > ADVICE {
        outcome.truncate(ADVICE);
        outcome.push(texts::ideas::MORE_IN_ANSWER.fg(theme::SECONDARY).into());
    }
    lines.extend(outcome);
    let asked = Asked::Idea(idea.summary.id, question.id);
    let mut drafts = app.drafts.iter();
    let has_text = drafts.any(
        |draft| matches!(draft.purpose, Purpose::Answer { asked: about, .. } if about == asked),
    );
    if has_text || app.has_choice_for(asked) {
        let text = cut(&format!("{UNSENT} {}", texts::ideas::UNSENT_ANSWER), width);
        lines.push(text.fg(theme::NEEDS_YOU).into());
    }
    lines
}

fn decision_lines(app: &App, idea: &Idea, decision: &Decision, width: usize) -> Vec<Line<'static>> {
    // What follows from the answer of a connected agent or the architect was not decided by the user.
    let mut messages = idea.talk.messages.iter();
    let answer = decision
        .question
        .and_then(|asked| messages.find(|message| message.closes == Some(asked)));
    let answer =
        answer.filter(|answer| matches!(answer.speaker, Speaker::Mcp | Speaker::Architect));
    let who = match (answer, decision.by) {
        (Some(answer), _) => {
            let who = who::connected(answer.settled_by.as_ref());
            format!("({})", who.unwrap_or("a connected agent".into()))
        }
        (None, Author::User) => "(you)".into(),
        (None, Author::Planner | Author::Mcp) => "(agent)".into(),
    };
    let room = width.saturating_sub(2);
    let lines = app.markdown.format(&decision.text, room).to_vec();
    let lines = with_tail(lines, who.fg(theme::SECONDARY), room);
    with_lead(lines, "\u{2713} ".fg(theme::DONE).bold())
}

/// Puts something behind a text, in a line of its own if there is no room.
pub fn with_tail(
    mut lines: Vec<Line<'static>>,
    tail: Span<'static>,
    width: usize,
) -> Vec<Line<'static>> {
    match lines.last_mut() {
        Some(last) if last.width() + 1 + tail.width() <= width => {
            last.spans.extend([" ".into(), tail]);
        }
        _ => lines.push(tail.into()),
    }
    lines
}

/// Draws the questions, the decisions and the draft with its button, and returns whether not all of
/// them are visible.
fn draw_settled(frame: &mut Frame<'_>, app: &App, idea: &Idea, all: Settled, area: Rect) -> bool {
    let area = draft::draw_button(frame, app, idea, area);
    let (height, count) = (usize::from(area.height), all.lines.len());
    let mut top = idea.settled_top.get();
    for (reveal, part) in [
        (&idea.reveal_question, &all.current),
        (&idea.reveal_draft, &all.draft),
    ] {
        if reveal.take() {
            let end = part.end.saturating_sub(height);
            top = top.max(end).min(part.start);
        }
    }
    let top = top.min(count.saturating_sub(height));
    idea.settled_top.set(top);
    let place = (Region::Details, Scrolled::Settled);
    draw_text(frame, app, place, &[(0, count)], top, area, |range| {
        all.lines[range].to_vec()
    });
    let mut hits = app.hits.borrow_mut();
    for (row, columns, target) in all.targets {
        if (top..top + height).contains(&row) {
            let y = area.y + (row - top) as u16;
            let width = columns.end - columns.start;
            let place = Rect::new(area.x + columns.start, y, width, 1);
            hits.add(place.intersection(area), target);
        }
    }
    count > height
}

fn draw_column(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Settled);
    let Some(idea) = app.ideas.chosen() else {
        return;
    };
    let title = match (idea.questions().len(), idea.decisions.len()) {
        (0, 0) if idea.has_draft() => format!("Draft {}", draft::tasks(idea.drafted.tasks())),
        (0, 0) => format!("In the plan {}", draft::tasks(idea.drafted.planned.len())),
        (0, count) => format!("Decisions {count}"),
        (count, _) => format!("Open questions {count}"),
    };
    let inner = draw_frame(frame, app, area, false, &title, &[]);
    let all = settled(app, idea, inner.width, true);
    let has_more = draw_settled(frame, app, idea, all, inner);
    if app.form.is_some() || app.choosing().is_some() {
        return;
    }
    let mut hints: Vec<Hint> = Vec::new();
    hints.extend(rest_hint(app));
    hints.extend(next_hint(idea));
    hints.extend(task_hint(idea));
    if has_more {
        hints.push(("[ or ]", texts::ideas::SCROLL_HINT));
    }
    draw_keys(frame, app, area, area.width, &hints);
}

/// How to end the discussion.
fn rest_hint(app: &App) -> Option<Hint> {
    let idea = app.ideas.chosen().filter(|idea| idea.is_open());
    idea.map(|_| ("d", texts::ideas::DECIDE_REST_HINT))
}

fn next_hint(idea: &Idea) -> Option<Hint> {
    (idea.questions().len() > 1).then_some(("tab", texts::ideas::NEXT_QUESTION_HINT))
}

/// How to go to the tasks that came from the idea.
fn task_hint(idea: &Idea) -> Option<Hint> {
    (!idea.drafted.planned.is_empty()).then_some(("L", texts::ideas::NEXT_TASK_HINT))
}

/// Leads from the conversation to the questions, the decisions and the draft, and back.
fn draw_switch(frame: &mut Frame<'_>, app: &App, idea: &Idea, area: Rect) {
    let is_settled = app.ideas.shows_settled();
    let drafted = if idea.has_draft() {
        idea.drafted.tasks()
    } else {
        0
    };
    let count = |name: &str, count: usize| (count > 0).then(|| format!("{name} {count}"));
    let counts = [
        count(texts::ideas::QUESTIONS_TAB, idea.questions().len()),
        count(texts::ideas::DECISIONS_TAB, idea.decisions.len()),
        count(texts::ideas::DRAFT_TAB, drafted),
        count(texts::ideas::IN_PLAN_TAB, idea.drafted.planned.len()),
    ];
    let counts: Vec<_> = counts.into_iter().flatten().collect();
    let mut x = area.x;
    for (name, is_current) in [
        (texts::ideas::CONVERSATION_TAB.to_owned(), !is_settled),
        (counts.join(" \u{b7} "), is_settled),
    ] {
        // The mark of the current one, or the key of the other one, and the spaces.
        let name = cut(&name, usize::from(area.right().saturating_sub(x + 4)));
        let key = (!is_current).then_some("v");
        let button = style::switch(key, &name, is_current);
        let place = Rect::new(x, area.y, style::width(&button), 1).intersection(area);
        if !is_current {
            let key = KeyCode::Char('v').into();
            app.hits.borrow_mut().add(place, Target::Key(key));
        }
        x += style::width(&button) + 1;
        frame.render_widget(Line::from(button), place);
    }
}

/// Draws a pane with its title and buttons at the right, and returns what is inside.
fn draw_frame(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    has_focus: bool,
    title: &str,
    buttons: &[(KeyCode, &str, &str)],
) -> Rect {
    let inner = draw_background(frame, area, has_focus);
    let line = Rect::new(inner.x, area.y, inner.width, area.height.min(1));
    let mut end = line.right();
    let mut hits = app.hits.borrow_mut();
    for (key, name, text) in buttons {
        let button = style::action(name, text);
        let width = style::width(&button);
        if line.x + width > end {
            continue;
        }
        let place = Rect::new(end - width, line.y, width, line.height);
        hits.add(place, Target::Key((*key).into()));
        frame.render_widget(Line::from(button), place);
        end = place.x.saturating_sub(1);
    }
    let room = usize::from(end.saturating_sub(line.x));
    let title = cut(title, room.saturating_sub(2));
    if !title.is_empty() {
        let title = match has_focus {
            true => style::focused_title(&title),
            false => format!(" {title} ").fg(theme::TEXT).bold(),
        };
        let place = Rect::new(line.x, line.y, title.width() as u16, line.height);
        frame.render_widget(title, place.intersection(line));
    }
    inner
}

const BACK: (KeyCode, &str, &str) = (KeyCode::Char('i'), "i", texts::ideas::BACK_BUTTON);

/// What happens with an idea, in a few words, and its color.
fn state(app: &App, idea: &Idea) -> (String, Color) {
    let summary = &idea.summary;
    match summary.state {
        IdeaState::Planned => return ("\u{2713} planned".into(), theme::DONE),
        IdeaState::Closed => return ("\u{2013} closed".into(), theme::SECONDARY),
        IdeaState::Open => {}
    }
    if summary.is_working {
        if !idea.talk.writing.borrow().is_empty() {
            return ("\u{25cf} writes".into(), theme::PLANNER);
        }
        let now = idea.talk.now.as_ref();
        let line = now.and_then(|now| now.running.as_deref());
        let project = app.project.as_ref();
        let does = line.zip(project).map(|(line, one)| short(line, &one.path));
        let does = does.unwrap_or_else(|| "works".into());
        return (format!("\u{25cf} {does}"), theme::PLANNER);
    }
    if summary.architect_since.is_some() {
        return ("\u{25cf} asks architect".into(), theme::ARCHITECT);
    }
    if summary.problem.is_some() {
        return ("\u{2717} failed".into(), theme::FAILED);
    }
    if summary.needs_answer() {
        return ("? asks you".into(), theme::NEEDS_YOU);
    }
    if summary.questions_with_architect > 0 {
        return ("\u{25cf} architect decides".into(), theme::ARCHITECT);
    }
    if idea.is_new {
        return ("\u{25cf} new answer".into(), theme::ACCENT);
    }
    if idea.has_draft() {
        return ("\u{25cb} draft".into(), theme::ACCENT);
    }
    ("\u{25cb} open".into(), theme::SECONDARY)
}

/// A line of the list, and the idea that it belongs to.
type Row = (Option<Target>, Line<'static>);

fn unsent(app: &App, id: Option<IdeaId>) -> Span<'static> {
    match app.idea_draft(id) {
        Some(_) => format!(" {UNSENT}").fg(theme::NEEDS_YOU),
        None => "".into(),
    }
}

fn idea_rows(app: &App, idea: &Idea, width: usize, is_low: bool) -> Vec<Row> {
    let id = idea.summary.id;
    let is_chosen = app.ideas.chosen_id() == Some(id);
    let bar = || if is_chosen { SELECTED } else { " " }.fg(theme::ACCENT);
    let (text, color) = state(app, idea);
    let unsent = unsent(app, Some(id));
    let room = width.saturating_sub(1 + unsent.width());
    let title = idea.title();
    let name = |text: String| match (is_chosen, idea.is_open()) {
        (true, _) => text.fg(theme::TEXT).bold(),
        (false, true) => text.fg(theme::TEXT),
        (false, false) => text.fg(theme::SECONDARY),
    };
    let lines = if is_low {
        let symbol: String = text.chars().take(1).collect();
        let title = cut(&title, room.saturating_sub(2));
        vec![vec![
            bar(),
            symbol.fg(color),
            " ".into(),
            name(title),
            unsent,
        ]]
    } else {
        let age = age((app.clock)() - idea.summary.changed_at);
        let age = format!(" \u{b7} {age}");
        let text = cut(&text, room.saturating_sub(Span::raw(&age).width()));
        vec![
            vec![bar(), name(cut(&title, room)), unsent],
            vec![bar(), text.fg(color), age.fg(theme::QUIET)],
        ]
    };
    let lines = lines.into_iter().map(|spans| {
        let mut line = Line::from(spans);
        if is_chosen {
            line = line.style(Style::new().bg(theme::SELECTED));
        }
        (Some(Target::Idea(Some(id))), line)
    });
    lines.collect()
}

fn draw_list(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Ideas);
    let is_single = !app.ideas.shows_talk();
    let has_focus = app.form.is_none() && app.choosing().is_none();
    let buttons: &[_] = if is_single { &[BACK] } else { &[] };
    let inner = draw_frame(frame, app, area, has_focus, texts::ideas::TITLE, buttons);
    let width = usize::from(inner.width);
    let is_low = inner.height < TALL;
    let mut rows: Vec<Row> = Vec::new();
    let mut chosen = 0..0;

    let mut button = style::action("n", texts::ideas::NEW_BUTTON);
    button.push(unsent(app, None));
    let is_chosen = app.ideas.chosen_id().is_none();
    let bar = if is_chosen { SELECTED } else { " " };
    button.insert(0, bar.fg(theme::ACCENT));
    if is_chosen {
        chosen = 0..1;
    }
    let new = Target::Key(KeyCode::Char('n').into());
    rows.push((Some(new), button.into()));
    let [open, others] = app.ideas.ordered();
    let has_others = !others.is_empty();
    for (index, idea) in open.iter().chain(&others).enumerate() {
        if !is_low {
            rows.push((None, Line::default()));
        }
        if index == open.len() && has_others {
            let heading = style::section_from_edge(texts::ideas::PLANNED_AND_CLOSED, width);
            rows.push((None, heading));
        }
        let start = rows.len();
        rows.extend(idea_rows(app, idea, width, is_low));
        if app.ideas.chosen_id() == Some(idea.summary.id) {
            chosen = start..rows.len();
        }
    }

    let height = usize::from(inner.height);
    let count = rows.len();
    let mut top = app.ideas.top.get();
    if app.ideas.reveal.take() {
        top = top.min(chosen.start).max(chosen.end.saturating_sub(height));
    }
    let top = top.min(count.saturating_sub(height));
    app.ideas.top.set(top);
    let shown = rows.into_iter().skip(top);
    for (place, (target, line)) in inner.rows().zip(shown) {
        let button = match target {
            // The first line has a button and not a row.
            Some(Target::Key(_)) => Rect {
                x: place.x + 1,
                width: (line.width() as u16).saturating_sub(1),
                ..place
            },
            _ => place,
        };
        if let Some(target) = target {
            let button = button.intersection(place);
            app.hits.borrow_mut().add(button, target);
        }
        frame.buffer_mut().set_style(place, line.style);
        frame.render_widget(line, place);
    }
    draw_scrollbar(
        frame,
        &app.hits,
        Scrolled::Ideas,
        inner,
        [top, height, count],
    );
    let mut hints: Vec<Hint> = vec![("\u{2191}\u{2193}", texts::ideas::CHOOSE_HINT)];
    if is_single {
        hints.push(("enter", texts::windows::OPEN_HINT));
        hints.extend(change_hint(app));
    }
    if has_focus {
        draw_keys(frame, app, area, area.width, &hints);
    }
}

/// How to close the idea, or how to go on with it.
fn change_hint(app: &App) -> Option<Hint> {
    let idea = app.ideas.chosen()?;
    Some(match idea.is_open() {
        true => ("x", texts::ideas::CLOSE_IDEA_HINT),
        false => ("r", texts::ideas::OPEN_AGAIN_HINT),
    })
}

fn draw_idea(frame: &mut Frame<'_>, app: &App, area: Rect) {
    app.hits.borrow_mut().add_area(area, Area::Idea);
    let idea = app.ideas.chosen();
    let title = idea.map_or(texts::ideas::NEW_TITLE, |idea| &idea.summary.title);
    let mut buttons = vec![BACK];
    if !app.ideas.shows_list() {
        buttons.push((KeyCode::Esc, "esc", texts::ideas::LIST_BUTTON));
    }
    let is_answering = app.choosing().is_some();
    let has_focus = !is_answering && (app.form.is_some() || !app.ideas.shows_list());
    let inner = draw_frame(frame, app, area, has_focus, title, &buttons);
    let above = paused::height_above(app, inner.width);
    let height = match message_form(app) {
        _ if !app.can_write() => 1,
        Some((form, has_focus)) => form_height(app, form, has_focus, inner) + above,
        _ if inner.height < 8 + above => 1,
        _ => 3 + above,
    };
    let switch = idea.filter(|_| app.ideas.has_switch.get());
    let gap = u16::from(switch.is_some() && inner.height >= TALL);
    let [top, _, text, bottom] = Layout::vertical([
        Constraint::Length(u16::from(switch.is_some())),
        Constraint::Length(gap),
        Constraint::Fill(1),
        Constraint::Length(height),
    ])
    .areas(inner);
    if let Some(idea) = switch {
        draw_switch(frame, app, idea, top);
    }
    match idea.filter(|_| !app.can_write()) {
        Some(idea) => draw_over(frame, app, idea, bottom),
        None => draw_message(frame, app, bottom),
    }
    let mut has_more = false;
    if let Some(idea) = idea.filter(|_| app.ideas.shows_settled()) {
        let all = settled(app, idea, text.width, false);
        has_more = draw_settled(frame, app, idea, all, text);
    } else if let Some(hint) = missing(app, idea) {
        chat::draw_hint(frame, app, &hint, text);
    } else {
        has_more = chat::draw_talk(frame, app, text).is_some();
    }
    if app.form.is_some() || is_answering {
        return;
    }
    let mut hints: Vec<Hint> = Vec::new();
    if let Some(verb) = app.linked_verb() {
        hints.extend([
            ("enter", verb),
            ("L", texts::ideas::NEXT_LINK_HINT),
            ("esc", texts::ideas::LEAVE_LINKS_HINT),
        ]);
    } else {
        // Without it, the button to go on is in the place of the box.
        if app.can_write() {
            hints.push(("enter", texts::ideas::WRITE_HINT));
            hints.extend(change_hint(app));
        }
        // The column has them, if there is one.
        if app.ideas.has_switch.get() || !app.ideas.has_settled() {
            let settled = idea.filter(|_| app.ideas.shows_settled());
            // The button is there together with the draft.
            if settled.is_none() && idea.is_some_and(Idea::can_be_planned) {
                hints.push(("A", texts::ideas::ACCEPT_HINT));
            }
            hints.extend(rest_hint(app));
            hints.extend(settled.and_then(next_hint));
            hints.extend(settled.and_then(task_hint));
        }
        if has_more {
            hints.push(super::MORE);
        }
    }
    draw_keys(frame, app, area, area.width, &hints);
}

/// Why there are no messages, if there are none.
fn missing(app: &App, idea: Option<&Idea>) -> Option<String> {
    let talk = app.talk();
    if !talk.messages.is_empty() || !talk.sent.is_empty() {
        return None;
    }
    Some(match idea.map(|idea| &idea.reading) {
        None => texts::ideas::EMPTY_NEW.into(),
        Some(Reading::Failed(problem)) => format!(
            "The conversation cannot be read: {problem}. Choose the idea again to try once more."
        ),
        Some(Reading::Done) => texts::ideas::EMPTY.into(),
        Some(_) => texts::ideas::LOADING.into(),
    })
}

/// Says that the idea takes no messages, and how to go on with it.
fn draw_over(frame: &mut Frame<'_>, app: &App, idea: &Idea, area: Rect) {
    let raised = Style::new().bg(theme::RAISED);
    frame.buffer_mut().set_style(area, raised);
    let text = match idea.summary.state {
        IdeaState::Planned => texts::ideas::IS_PLANNED,
        _ => texts::ideas::IS_CLOSED,
    };
    let button = style::action("r", texts::ideas::OPEN_AGAIN_BUTTON);
    let width = style::width(&button);
    let button_place = Rect::new(area.x, area.y, width, area.height).intersection(area);
    let key = KeyCode::Char('r').into();
    app.hits.borrow_mut().add(button_place, Target::Key(key));
    frame.render_widget(Line::from(button), button_place);
    let left = (width + 1).min(area.width);
    let rest = Rect::new(area.x + left, area.y, area.width - left, area.height);
    let text = cut(text, rest.width.into());
    frame.render_widget(text.fg(theme::SECONDARY), rest);
}
