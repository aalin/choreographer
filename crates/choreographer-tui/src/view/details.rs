//! The middle pane: the selected task and its work, a proposal, the graph or the log.

use super::state::{self, Colored, State};
use super::{
    approach, cut, decision, draw_form, draw_growing, draw_notes, draw_rows, draw_selectable,
    elapsed, find::age, form_height, from_edge, from_top, graph, help, mark, mark_place, model,
    notes, output, plan, progress, question, question_lines, review, sentence, settled, so_far,
    steer, style, usage, with_bar, wrap, wrap_lines,
};
use crate::app::choosing::Asked;
use crate::app::{App, Selection, View};
use crate::mouse::Target;
use crate::rows::{Row, can_page, pack_tabs};
use crate::selection::{Region, decoration};
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState, Fit};
use choreographer_core::finding::Suggestion;
use choreographer_core::protocol::LogEntry;
use choreographer_core::queue::Queue;
use choreographer_core::search::Kind;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Below this height, the graph gets all the space.
const SPLIT: u16 = 12;

/// Returns how to see more, if not everything fits.
pub fn draw_details(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let form = app.form.as_ref();
    let form = form.filter(|_| app.writes_beside_details());
    let notes = notes(app);
    let whole = area.height;
    let area = if let Some(kept) = app.choosing() {
        question::draw_answering(frame, app, kept, form, area)
    } else {
        let height = form.map_or(notes.len() as u16, |form| {
            form_height(app, form, true, area)
        });
        let [area, bottom] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
        match form {
            Some(form) => draw_form(frame, app, form, true, bottom),
            None => draw_notes(frame, app, notes, bottom),
        }
        area
    };
    // The list has all of the question.
    if area.is_empty() || app.view() == View::Question && app.choosing().is_some() {
        return None;
    }
    let (tabs, back) = tabs(app, area.width);
    let rows = 1;
    // At least half of the pane, with its edges, is for the text.
    let text = (whole + 2).div_ceil(2);
    let most = area.height.saturating_sub(text + rows).max(3);
    let place = decision::place(app).filter(|_| app.choosing().is_none());
    let decision = place.as_ref().map(|place| {
        // From the edge of the pane to the scrollbar.
        decision::arrange(
            place,
            area.width + 2,
            most,
            area.height.saturating_sub(rows + 2),
        )
    });
    let height = decision.as_ref().map_or(0, decision::Arranged::height);
    let mut buttons = Vec::new();
    let (heading, is_cut) = match (&decision, &place) {
        _ if app.view() == View::Graph => {
            let back = back.as_ref().map_or(0, |(place, _, _)| place.width + 1);
            let has_title = place.as_ref().is_some_and(decision::Place::has_title);
            let line;
            let is_low = area.height.saturating_sub(height) < SPLIT;
            let width = area.width.saturating_sub(back);
            (line, buttons) = graph_heading(app, has_title, is_low, width);
            (line.into_iter().collect(), false)
        }
        (Some(decision), Some(place)) if place.has_title() => (Vec::new(), decision.is_cut),
        _ if app.choosing().is_some() => (Vec::new(), false),
        _ => {
            let back = back.as_ref().map_or(0, |(place, _, _)| place.width + 1);
            let (line, is_cut) = heading(app, area.width.saturating_sub(back).into());
            (vec![line], is_cut)
        }
    };
    // Without a title, the button needs the line for itself.
    let top = heading.len().max(usize::from(back.is_some()));
    let [decision_area, top, place, area] = Layout::vertical([
        Constraint::Length(height),
        Constraint::Length(top as u16),
        Constraint::Length(rows),
        Constraint::Fill(1),
    ])
    .areas(area);
    if let Some(decision) = decision {
        let wide = from_edge(decision_area);
        let wide = Rect::new(wide.x, wide.y, wide.width + 1, wide.height);
        let wide = wide.intersection(frame.area());
        decision::draw(frame, app, &decision, wide);
    }
    frame.render_widget(Paragraph::new(heading), top);
    draw_tabs(frame, app, buttons, top);
    draw_tabs(frame, app, back.into_iter().collect(), top);
    draw_tabs(frame, app, tabs, place);
    match app.view() {
        View::Log => draw_log(frame, app, area),
        View::Output => {
            let work = app.work()?;
            let area = progress::draw_above(frame, app, work, area);
            draw_output(frame, app, work, is_cut, area)
        }
        View::SoFar => {
            so_far::draw_so_far(frame, app, app.work()?, area);
            None
        }
        View::Progress => {
            let work = app.work()?;
            progress::draw_progress(frame, app, work, area)
        }
        View::Approach => approach::draw_approach(frame, app, app.work()?, area),
        View::Instructions => {
            let task = app.selected_task()?;
            let title = format!("{} {}", task.id.0, task.title);
            plan::draw_task(frame, app, task, is_cut.then_some(&*title), area)
        }
        View::Changes => {
            let proposal = app.shown_proposal()?;
            plan::draw_proposal(frame, app, proposal, area)
        }
        View::Question => {
            let question = app.shown_question()?;
            let asked = Asked::Planner(question.id);
            let lines = question_lines(app, asked, question, area.width as usize);
            let first = from_top(lines.len(), &app.details_scroll, area);
            draw_selectable(frame, app, Region::Details, &lines, first, area)
        }
        View::Review => match app.reviewing() {
            Some(reviewing) => {
                review::draw_review(frame, app, reviewing, area);
                None
            }
            None => {
                let text = "Reading the changes... If this takes long, press enter to try again.";
                let style = Style::new().fg(theme::SECONDARY);
                let lines = sentence::lines(app, &wrap(text, area.width as usize), style);
                sentence::add_buttons(app, &lines, area);
                draw_rows(frame, lines, area);
                None
            }
        },
        View::Graph => draw_graph(frame, app, area),
    }
}

/// What the pane is about, in one line, and whether that is not all of it.
fn heading(app: &App, width: usize) -> (Line<'static>, bool) {
    let state = |state: Option<State>, title: String| {
        let label = state.as_ref().map_or(String::new(), State::text);
        let color = state.map_or(theme::TEXT, |state| state.color());
        let whole = format!("{label}  {title}");
        let is_cut = Span::raw(&whole).width() > width;
        let text = cut(&whole, width);
        // A very narrow pane can cut the state, too.
        let title = text.strip_prefix(&label).map(ToOwned::to_owned);
        let line = match title {
            Some(title) => Line::from(vec![Span::from(label).fg(color), title.bold()]),
            None => text.bold().into(),
        };
        (line, is_cut)
    };
    match app.selection {
        Some(Selection::Task(id)) => {
            let title = app.selected_task().map_or("", |task| &task.title);
            let mut states = app.plan.states.iter();
            let found = states.find(|state| state.task == id);
            // The plan has what the task depends on now, also while a proposal is shown.
            let found = found.zip(app.plan.graph.task(id));
            let queue = Queue::new(app.known());
            let found = found.map(|(state, task)| state::of_task(app.known(), &queue, task, state));
            state(found, format!("{} {title}", id.0))
        }
        Some(Selection::Work(_)) => {
            let work = app.work();
            let found = work.map(|work| state::of_work(app.known(), work));
            state(found, work.map_or("", |work| &work.title).into())
        }
        None => {
            const TITLE: &str = "Activity of the project";
            const HINT: &str = "  Select a task in the list to see its details.";
            let mut line = Line::from(cut(TITLE, width).bold());
            if !app.plan.graph.tasks.is_empty() && TITLE.len() + HINT.len() <= width {
                line.push_span(HINT.fg(theme::SECONDARY));
            }
            (line, false)
        }
    }
}

/// The line above the graph, if it is needed: the revision, unless something else is the title, and
/// the buttons of the graph. Without room for both, the revision is left out.
fn graph_heading(
    app: &App,
    has_title: bool,
    is_low: bool,
    width: u16,
) -> (Option<Line<'static>>, Vec<Tab>) {
    // In a low pane, the button for the window is not worth a line of its own. It has a key.
    let has_others = app.graph_finished().is_some() || app.picture_switch().is_some();
    if has_title && is_low && !has_others {
        return (None, Vec::new());
    }
    let title = format!("Plan, revision {}", app.plan.revision);
    let buttons = in_line(graph::buttons(app, width));
    let Some((last, _, _)) = buttons.last() else {
        let title = cut(&title, width.into()).bold();
        return ((!has_title).then(|| title.into()), buttons);
    };
    let start = Span::raw(&title).width() as u16 + 2;
    if has_title || start + last.right() > width {
        return (Some(Line::default()), buttons);
    }
    let buttons = buttons.into_iter().map(|(mut place, target, button)| {
        place.x += start;
        (place, target, button)
    });
    (Some(title.bold().into()), buttons.collect())
}

type Tab = (Rect, Target, Vec<Span<'static>>);

/// The switches between the views and the button that leads back, where they are in their line. If
/// the line is too narrow for that button, it comes separately, for the line of the title.
fn tabs(app: &App, width: u16) -> (Vec<Tab>, Option<Tab>) {
    let current = app.view();
    let of = Some((app.selection, current));
    if app.tabs_of.replace(of) != of {
        app.tab_pages.restart();
    }
    let views = app.views();
    let open = views.iter().position(|view| *view == current).unwrap_or(0);
    let mut buttons: Vec<_> = views
        .into_iter()
        .map(|view| {
            let key = (view == View::Graph).then_some("g");
            let button = style::switch(key, &view.name(), view == current);
            Some((Target::View(view), button))
        })
        .collect();
    let widths: Vec<_> = buttons
        .iter()
        .flatten()
        .map(|(_, button)| usize::from(style::width(button)))
        .collect();
    let mut back = app.way_back().map(|task| {
        let button = style::action("backspace", &format!("Back to {}", task.0));
        (Target::Key(KeyCode::Backspace.into()), button)
    });
    let room = |back: &(Target, Vec<_>)| width.saturating_sub(style::width(&back.1) + 1);
    let beside = back
        .take_if(|back| can_page(&widths, open, room(back).into()))
        .map(|back| (room(&back), back));
    let room = beside.as_ref().map_or(width, |(room, _)| *room);
    let shown = pack_tabs(&widths, open, room.into(), &app.tab_pages);
    let hidden = widths.len() - shown.len();
    let mut line: Vec<_> = shown
        .iter()
        .filter_map(|tab| buttons[*tab].take())
        .collect();
    line.extend(beside.map(|(_, back)| back));
    if hidden > 0 {
        let button = style::button(&format!("+{hidden} more"));
        line.push((Target::More(Row::Tabs), button));
    }
    let back = back.map(|(target, button)| {
        let size = style::width(&button);
        let place = Rect::new(width.saturating_sub(size), 0, size, 1);
        (place, target, button)
    });
    (in_line(line), back)
}

/// Buttons one after the other.
fn in_line(buttons: Vec<(Target, Vec<Span<'static>>)>) -> Vec<Tab> {
    let mut x = 0;
    let tabs = buttons.into_iter().map(|(target, button)| {
        let place = Rect::new(x, 0, style::width(&button), 1);
        x += place.width + 1;
        (place, target, button)
    });
    tabs.collect()
}

fn draw_tabs(frame: &mut Frame<'_>, app: &App, tabs: Vec<Tab>, area: Rect) {
    for (place, target, button) in tabs {
        let place = place.offset(ratatui::layout::Offset {
            x: area.x.into(),
            y: area.y.into(),
        });
        let place = place.intersection(area);
        if !place.is_empty() {
            app.hits.borrow_mut().add(place, target);
            frame.render_widget(Line::from(button), place);
        }
    }
}

fn draw_log(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let area = help::draw_start(frame, app, area);
    let entries = app.log.iter();
    let entries = entries.map(|entry| {
        let mut lines = log_lines(entry, area.width as usize);
        let place = app.place.as_ref();
        let place = place.filter(|one| (one.kind, one.id) == (Kind::Log, entry.id));
        if let Some(place) = place {
            if place.arrive((app.clock)()) {
                app.details_follow.go_to(entry.id, 0);
            }
            if place.is_marked((app.clock)()) {
                lines.iter_mut().for_each(mark);
            }
        }
        (entry.id, lines)
    });
    draw_growing(frame, app, entries.collect(), &app.details_follow, area)
}

fn log_lines(entry: &LogEntry, width: usize) -> Vec<Line<'static>> {
    let time = Timestamp::from_millisecond(entry.at).unwrap_or_default();
    let time = time.to_zoned(TimeZone::system());
    let time = time.strftime("%b %d %H:%M ").to_string();
    let empty = " ".repeat(time.len());
    let width = width.saturating_sub(time.len());
    let mut start = time.fg(theme::QUIET);
    let text = wrap_lines(&entry.message, width, Style::new());
    let text = text.into_iter().map(|mut line| {
        let empty = decoration(empty.clone());
        line.spans.insert(0, std::mem::replace(&mut start, empty));
        line
    });
    text.collect()
}

/// What the worker decided because of its research, for the place above the summary. Empty if there is
/// nothing.
pub fn decision_lines(app: &App, assignment: &Assignment, width: usize) -> Vec<Line<'static>> {
    let Some(decision) = &assignment.decision else {
        return Vec::new();
    };
    let mut lines = vec![style::section(cut("Decision of the worker", width))];
    let text = app.markdown.format(decision, width.saturating_sub(2));
    lines.extend(with_bar(text.to_vec(), theme::HEADING));
    lines.push(Line::default());
    lines
}

pub fn suggestions_heading(width: usize) -> Line<'static> {
    style::section(cut("Suggestions for the documentation", width))
}

/// What the worker suggests for a document: its title and its details.
pub fn suggestion(app: &App, suggestion: &Suggestion, width: usize) -> Vec<Line<'static>> {
    let width = width.saturating_sub(2);
    let mut lines = wrap_lines(&suggestion.title, width, Style::new().bold());
    lines.extend(app.markdown.format(&suggestion.details, width).to_vec());
    with_bar(lines, theme::HEADING)
}

/// What the worker did, and below it what came of it. Work without instructions has its whole title
/// here, if there is no room for it above.
fn draw_output(
    frame: &mut Frame<'_>,
    app: &App,
    assignment: &Assignment,
    is_cut: bool,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
    let secondary = Style::new().fg(theme::SECONDARY);
    let mut result = Vec::new();
    if is_cut && !app.views().contains(&View::Instructions) {
        result.extend(wrap_lines(&assignment.title, width, Style::new().bold()));
    }
    // The list shows it already.
    let question = assignment.question.as_ref();
    if let Some(question) = question.filter(|_| app.choosing().is_none()) {
        result.extend(question_lines(
            app,
            Asked::Worker(assignment.id, question.id),
            question,
            width,
        ));
    }
    result.extend(settled::decided_lines(app, assignment, width));
    let found = app.place.as_ref();
    if let Some((place, (at, text))) = found.and_then(|one| Some((one, one.text.as_ref()?))) {
        let what = match place.kind {
            Kind::Questions => "Earlier question",
            _ => "Earlier review",
        };
        let title = format!("{what}, {}", age((app.clock)() - at));
        result.push(style::section(cut(&title, width)));
        let lines = app.markdown.format(text, width.saturating_sub(2));
        result.extend(with_bar(lines.to_vec(), theme::HEADING));
        result.push(Line::default());
    }
    result.extend(decision_lines(app, assignment, width));
    if let Some(summary) = &assignment.summary {
        let color = state::of_work(app.known(), assignment).color();
        let lines = app.markdown.format(summary, width.saturating_sub(2));
        result.extend(with_bar(lines.to_vec(), color));
        for (index, one) in assignment.suggestions.iter().enumerate() {
            result.push(Line::default());
            if index == 0 {
                result.push(suggestions_heading(width));
            }
            result.extend(suggestion(app, one, width));
        }
    }
    if let Some(problem) = &assignment.problem {
        result.extend(wrap_lines(problem, width, Style::new().fg(theme::FAILED)));
    }
    let waits_for_user = assignment.state == AssignmentState::InReview;
    if let Fit::Misfit(misfit) = &*assignment.fit
        && !waits_for_user
    {
        let text = match misfit.is_alone() {
            true => format!("A check failed: {misfit}. Its worker fixes it."),
            false => format!("It does not fit the merged work: {misfit}. Its worker adapts it."),
        };
        result.extend(wrap_lines(&text, width, secondary));
    }
    let entries = app.output.log().entries();
    let messages = steer::arrange(&assignment.messages, entries);
    let has_before = !entries.is_empty() || !messages.earlier.is_empty();
    if !result.is_empty() && has_before {
        result.insert(0, Line::default());
    }
    if let Some(usage) = usage(app, assignment) {
        result.extend(wrap_lines(&format!("Usage: {usage}"), width, secondary));
    }
    let mut about = elapsed::lines(app, assignment, width);
    let model = model::of_work(assignment);
    about.extend(model.map_or(Vec::new(), |model| wrap_lines(&model, width, secondary)));
    if entries.is_empty() && result.is_empty() && assignment.messages.is_empty() {
        let mut hint = String::from(match assignment.state {
            AssignmentState::Queued => "There is no output yet, because no worker has started.",
            state if state.is_finished() => "There is no output.",
            _ => "There is no output yet. It appears here as soon as the agent does something.",
        });
        if app.views().contains(&View::Instructions) {
            hint += " Press v until you see the instructions.";
        }
        let mut hint = sentence::lines(app, &wrap(&hint, width), secondary);
        hint.extend(about);
        sentence::add_buttons(app, &hint, area);
        draw_rows(frame, hint, area);
        return None;
    }
    result.extend(about);
    let kinds = [Kind::Questions, Kind::Reviews, Kind::Summaries];
    let is_there = found.is_some_and(|place| match place.kind {
        Kind::Reviews => place.text.is_some(),
        Kind::Questions => {
            let question = assignment.question.as_ref();
            place.text.is_some() || question.is_some_and(|question| question.id.0 == place.id)
        }
        _ => true,
    });
    if is_there && let Some(line) = mark_place(app, &mut result, &kinds) {
        app.details_follow.go_to(i64::MAX, line);
    }
    // At the end, where the newest is always visible.
    for message in &messages.unread {
        if !result.is_empty() || has_before {
            result.push(Line::default());
        }
        result.extend(steer::message(app, message, width));
    }
    output::draw(frame, app, assignment, &messages, result, area)
}

/// Shows the graph, and the selected task below it.
fn draw_graph(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let task = app.selected_task().filter(|_| area.height >= SPLIT);
    let Some(task) = task else {
        return graph::draw_graph(frame, app, area);
    };
    let [top, line, bottom] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Percentage(40),
    ])
    .areas(area);
    let whole = format!("{} {}", task.id.0, task.title);
    let title = cut(&whole, area.width as usize);
    let is_cut = title != whole;
    let edge = from_edge(line);
    let title = style::section_from_edge(&title, edge.width.into());
    draw_rows(frame, vec![title], edge);
    let more = plan::draw_task(frame, app, task, is_cut.then_some(&*whole), bottom);
    graph::draw_graph(frame, app, top).or(more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::approach::tests::approach;
    use crate::app::tests::{planned_work, press};
    use crate::view::tests::{click_at, place_of, show_tab, sized};
    use choreographer_core::graph::TaskId;

    const SIZES: [(u16, u16); 5] = [(200, 60), (120, 40), (80, 24), (60, 24), (60, 15)];

    /// Task 1 has a short title and few tabs, and task 2 a very long title and many tabs.
    fn sample() -> App {
        let mut app = planned_work(&[AssignmentState::Done; 2]);
        app.plan.graph.tasks[1].title = "A very long title ".repeat(20);
        let work = &mut app.assignments[1];
        work.progress.steps = vec!["Read".into(), "Write".into()];
        work.progress.done = 2;
        work.approach = Some(Box::new(approach(1, &[])));
        app.panes.focus(crate::panes::Pane::Details);
        app
    }

    fn select(app: &mut App, task: i64) {
        app.selection = Some(Selection::Task(TaskId(task)));
    }

    #[test]
    fn the_text_always_starts_in_the_same_row() {
        for size in SIZES {
            let mut app = sample();
            let row = |app: &App, text: &str| {
                let shown = sized(app, size.0, size.1);
                let row = shown.lines().position(|line| line.contains(text));
                row.unwrap_or_else(|| panic!("no {text} in\n{shown}"))
            };
            // Without a selection, the pane shows the log.
            app.selection = None;
            let log = row(&app, "Added /work/demo");
            select(&mut app, 1);
            let short = row(&app, "There is no output.");
            select(&mut app, 2);
            let long = row(&app, "There is no output.");
            assert_eq!([log, short], [long; 2], "{size:?}");
        }
    }

    #[test]
    fn every_tab_can_be_clicked_and_the_open_one_is_visible() {
        for size in SIZES {
            let mut app = sample();
            select(&mut app, 2);
            assert_eq!(app.views().len(), 5);
            for from in app.views() {
                for to in app.views() {
                    while app.view() != from {
                        press(&mut app, 'v');
                    }
                    assert!(place_of(&app, size, Target::View(from)).is_some());
                    show_tab(&mut app, size, to);
                    assert_eq!(app.view(), from, "a click on the button changes nothing");
                    let (x, y) = place_of(&app, size, Target::View(to)).unwrap();
                    click_at(&mut app, x, y);
                    assert_eq!(app.view(), to);
                    assert!(place_of(&app, size, Target::View(to)).is_some());
                }
            }
        }
    }
}
