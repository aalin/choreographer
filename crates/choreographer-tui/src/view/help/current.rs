//! The keys that work at this moment, in a box above the place that they are about.
//!
//! They come from the hints of that place where it has some, so that both agree about when a key
//! works. The hints are short, and [`explain`] says the same in more words.

use super::super::{
    Hint, MORE, board, cut, decision, details_hints, draw_keys, draw_rows, draw_scrollbar, find,
    from_top, hold_hint, opening, style, usage, wrap,
};
use crate::app::choosing::{Asked, Kept};
use crate::app::help::Help;
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Connection, Kind, View};
use crate::mouse::Area;
use crate::panes::{Columns, Pane};
use crate::theme;
use crate::usage::Shape;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};

/// So many keys are listed for a place, so that the box fits into a low terminal.
const MOST: usize = 12;
/// The narrowest box that has room for all of its buttons.
const NARROWEST: u16 = 48;
/// The free columns on both sides, and the space between a key and its text.
const EDGES: u16 = 2;
const GAP: usize = 2;

const UP_DOWN: &str = "\u{2191} \u{2193}";
const LEFT_RIGHT: &str = "\u{2190} \u{2192}";
const SCROLL: &str = "\u{2191} \u{2193}, page up/down";

/// The keys of one place, the most important first.
#[derive(Debug, Default)]
struct Keys(Vec<Hint>);

impl Keys {
    /// The first meaning of a key counts, because the keys are added in the order in which the
    /// program looks at them.
    fn add(&mut self, key: &'static str, text: &'static str) {
        if !self.0.iter().any(|(known, _)| *known == key) {
            self.0.push((key, text));
        }
    }

    fn add_if(&mut self, works: bool, key: &'static str, text: &'static str) {
        if works {
            self.add(key, text);
        }
    }

    fn explain(&mut self, hints: Vec<Hint>) {
        for hint in hints {
            let (key, text) = explain(hint);
            self.add(key, text);
        }
    }

    /// The way back is the last one, and always there. Of the others, the least important are left
    /// out if there are too many.
    fn finish(mut self) -> Vec<Hint> {
        let back = self.0.iter().position(|(key, _)| *key == "esc");
        let back = back.map(|index| self.0.remove(index));
        self.0.truncate(MOST - usize::from(back.is_some()));
        self.0.extend(back);
        self.0
    }
}

/// The same in more words, and the key as the complete help writes it.
fn explain(hint: Hint) -> Hint {
    let (key, text) = hint;
    let text = match hint {
        ("a", "answer") => "answer the question yourself",
        ("c", "comment") => "comment on the line of a file",
        ("c", "cancel") => "cancel the work, after a question",
        (_, "prev/next file") => "go to the previous or next file",
        ("enter", "review") => "show the changes that wait for your review",
        ("enter", "details") => "show the selected task",
        ("enter", "open task") => "open the task",
        ("enter", "more or fewer") => "show more or fewer of these tasks",
        ("enter", "open image") => "open the image",
        ("x", "remove image") => "remove the image from the task, after a question",
        ("esc", "leave the list") => "leave the list of linked tasks and images",
        ("esc", "put aside") => "put it aside. It still waits, and o shows it again",
        ("esc", "back") => "go back",
        ("esc", "close") => "go back to the activity of the project",
        ("H", "hold") => "put the task on hold, so that it does not start",
        ("H", "release") => "release the task, so that it can start",
        ("H", "pause") => "pause the work on the task",
        ("H", "resume") => "resume the paused work on the task",
        ("w", _) => "write to the worker",
        ("U", _) => "dissolve the group of the task",
        ("M", _) => "choose the model for the task",
        ("F", "approach first") => "let the worker show its approach first",
        ("F", _) => "let the worker start without showing its approach",
        ("d", "hide finished") => "hide the finished tasks in the graph",
        ("d", "show finished") => "show the finished tasks in the graph, too",
        ("f", "show panes") => "show the tasks and the conversation beside the graph",
        ("f", "fill window") => "give the graph the whole window",
        ("+ or -", "zoom") => "zoom in or out",
        ("=", "show all") => "show the whole graph again",
        ("I", _) => "open the next image that is visible",
        ("e", "all images") => "show all images",
        ("e", "fewer images") => "show only the first row of images",
        ("e", "open all") => "open all long results and diffs",
        ("e", _) => "close all long results and diffs",
        ("[ or ]", "to linked task") => "go through the linked tasks and images",
        ("v", _) => "show the next view",
        // The board.
        ("enter", "open") => "show the card in the panes, where you can decide",
        ("b", _) => return ("b, esc", "close the board"),
        (_, "move") => return ("arrows", "move between the cards and columns"),
        (_, "change order") => {
            let key = "shift+\u{2191} \u{2193}";
            return (key, "change when the card starts, by one place");
        }
        // The usage.
        ("enter", "show") => "show what is behind the selected row",
        ("u", "close") => "close the usage",
        ("[ or ]", "exact numbers") => "choose a column of the chart to see its numbers",
        ("[ or ]", "other session") => "show the session before, or the next one",
        ("s", "milestones") => "show milestones instead of tasks",
        ("s", _) => "show tasks instead of milestones",
        ("g", "map") => "show a map instead of the list",
        ("g", "list") => "show the list instead of the map",
        ("$", "dollars") => "show dollars instead of tokens",
        ("$", _) => "show tokens instead of dollars",
        ("f", _) => "show what fills the context of the agent",
        // A directory that cannot be opened.
        ("r", "try again") => "try again to open the directory",
        ("r", "start the daemon") => "start the daemon again",
        _ => text,
    };
    (key, text)
}

/// The name of the place, and its keys.
fn place(app: &App) -> (String, Vec<Hint>) {
    if let Some(failed) = &app.opening.failed {
        let mut keys = Keys::default();
        let mut hints = opening::hints(app, failed);
        // These are below, or have a better text.
        hints.retain(|(key, _)| !["q", "T"].contains(key));
        keys.explain(hints);
        keys.add("T", "choose the colors of the screen");
        return ("This directory".into(), keys.finish());
    }
    let mut keys = Keys::default();
    if let Some(kept) = app.choosing() {
        answers(app, kept, &mut keys);
        return ("Answers".into(), keys.finish());
    }
    let is_stopped = app.connection == Connection::DaemonStopped;
    keys.add_if(is_stopped, "r", "start the daemon again");
    let name = if app.board.is_open() {
        on_board(app, &mut keys);
        "Board"
    } else if app.spent.is_open() {
        in_usage(app, &mut keys);
        match (&app.spent.context, &app.spent.details) {
            (Some(_), _) => "Context",
            (None, Some(_)) => "Runs",
            (None, None) => "Usage",
        }
    } else if app.ideas.is_open() {
        in_ideas(app, &mut keys);
        "Ideas"
    } else {
        let is_untrusted = !app.untrusted().is_empty();
        let allow = "allow the commands of the project, once you have seen them";
        keys.add_if(is_untrusted, "t", allow);
        match app.panes.focused() {
            Pane::Tasks => {
                in_tasks(app, &mut keys);
                "Tasks"
            }
            Pane::Details => {
                in_details(app, &mut keys);
                return (app.view().name(), keys.finish());
            }
            Pane::Planner => {
                in_conversation(app, &mut keys);
                "Planner"
            }
        }
    };
    (name.into(), keys.finish())
}

/// The keys that work almost everywhere.
fn everywhere(app: &App) -> Vec<Hint> {
    let mut keys = Keys::default();
    if app.opening.failed.is_none() {
        let waits = app.decisions().iter().any(|one| !one.is_open);
        keys.add_if(waits, "o", "go to what needs a decision");
        // An idea has its own place for messages.
        let writes = app.connection == Connection::Connected && !app.ideas.is_open();
        keys.add_if(writes, "m", "write to the planner");
        keys.add("/", "find a task or a text");
        let asks = app.new_permissions() > 0;
        keys.add_if(asks, "E", "see what connected agents ask for");
        let decided = !asks && app.new_decisions() > 0;
        keys.add_if(decided, "E", "see what connected agents decided");
    }
    let dims = match app.focus_mode.is_on() {
        true => "end the focus mode",
        false => "dim the panes without the focus",
    };
    keys.add_if(app.can_dim(), "Z", dims);
    keys.add("q", "leave. Running work goes on in the background");
    keys.0
}

/// The answers that the middle pane offers now, which work from every pane.
fn decide(app: &App, keys: &mut Keys) {
    let Some(decision) = app.deciding() else {
        return;
    };
    let is_review = app.view() == View::Review;
    keys.add_if(is_review, "esc", "leave the review");
    for key in decision::answers(app) {
        let text = match (key, decision.kind) {
            ("enter", _) if app.view() == View::Graph => "show the task that needs you",
            ("enter", _) => "show the changes that wait for your review",
            ("c", _) => "cancel the work, after a question",
            ("a", Kind::Proposal) => "accept the proposal, after a question",
            ("x", Kind::Proposal) => "reject the proposal. You can say why",
            ("a", Kind::PlannerQuestion | Kind::Question) => "answer the question",
            ("x", Kind::PlannerQuestion) => "dismiss the question without an answer",
            ("a", Kind::Approach) => "approve the approach",
            ("r", Kind::Approach) => "comment on the approach",
            ("r", Kind::Failure) => "try the failed work again",
            ("a", Kind::Review) => "approve and merge the work, after a question",
            ("r", Kind::Review) => "request changes, with all your comments",
            ("x", Kind::Review) => "reject the work. You can say why",
            ("J", _) => match app.architect_hint() {
                Some(text) => text,
                None => continue,
            },
            _ => continue,
        };
        keys.add(key, text);
    }
}

fn hand_over(app: &App, keys: &mut Keys) {
    if let Some(text) = app.architect_hint() {
        keys.add("J", text);
    }
}

fn has_links(app: &App) -> bool {
    !app.links().is_empty()
}

const LINKS: Hint = ("L", "go to the next link that is visible here");

const STOP: Hint = ("K", "stop the architect, after a question");

fn in_tasks(app: &App, keys: &mut Keys) {
    let line = app.focused_line();
    if let Some((_, is_open)) = line {
        let text = match is_open {
            true => "hide the finished tasks",
            false => "show the finished tasks",
        };
        keys.add("enter, space", text);
    }
    let has_rows = app.listed().iter().any(|listed| !listed.rows.is_empty());
    keys.add_if(has_rows, UP_DOWN, "select a task");
    // The key belongs to the line of finished tasks as long as that is current.
    let mut others = Keys::default();
    decide(app, &mut others);
    others.explain(match app.shows_details() {
        true => details_hints(app),
        false => hold_hint(app),
    });
    others.add_if(app.selection.is_some(), "enter", "go to the selected task");
    if line.is_some() {
        others.0.retain(|(key, _)| *key != "enter");
    }
    others
        .0
        .into_iter()
        .for_each(|(key, text)| keys.add(key, text));
    keys.add_if(scrolls_details(app), "page up/down", "scroll the details");
    keys.add_if(app.has_graph(), "g", "show the graph of the tasks");
    keys.add("n", "add a task yourself");
    keys.add("tab", "go to the next pane");
    keys.add("b", "show all tasks as a board");
    let can_hide = app.panes.columns.get() != Columns::One;
    keys.add_if(can_hide, "<", "hide the tasks");
}

fn scrolls_details(app: &App) -> bool {
    app.shows_details() && app.hits.borrow().scrollbars.has_details()
}

fn in_details(app: &App, keys: &mut Keys) {
    let view = app.view();
    // Those of a selected row come first.
    if app.related_row().is_some() {
        keys.explain(details_hints(app));
    }
    decide(app, keys);
    let is_diff = matches!(view, View::Review | View::SoFar);
    let has_files = app.diff().is_some_and(|diff| !diff.entries().is_empty());
    if is_diff && app.diff().is_some() {
        keys.add(SCROLL, "move by line, or by page");
        if has_files {
            keys.add(LEFT_RIGHT, "go to the previous or next file");
            keys.add("f", "list the changed files, to jump to one");
        }
    }
    if view == View::Review
        && let Some(text) = app.wide_hint()
    {
        keys.add(
            "z",
            match text {
                "show panes" => "show the tasks and the conversation beside the review",
                _ => "give the review the whole width",
            },
        );
    }
    if view == View::Graph {
        keys.add("arrows", "select a task");
    } else if !is_diff && scrolls_details(app) {
        keys.add(SCROLL, "scroll");
    }
    let mut hints = details_hints(app);
    hints.retain(|(_, text)| has_files || *text != "prev/next file");
    keys.explain(hints);
    let way_back = app.way_back().is_some();
    keys.add_if(
        way_back,
        "backspace",
        "go back to the task from which you came",
    );
    match view {
        View::Graph => keys.add("g", "close the graph"),
        _ => keys.add_if(app.has_graph(), "g", "show the graph of the tasks"),
    }
    keys.add_if(view == View::Graph, "esc", "go back");
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add_if(view == View::Log, "n", "add a task yourself");
    keys.add("tab", "go to the next pane");
}

fn in_conversation(app: &App, keys: &mut Keys) {
    keys.add("enter", "write to the planner");
    if app.hits.borrow().scrollbars.has(Scrolled::Conversation) {
        keys.add(SCROLL, "scroll the conversation");
        keys.add("G", "go to the first new message, or to the end");
    }
    decide(app, keys);
    keys.add_if(app.architect_asked().is_some(), STOP.0, STOP.1);
    let has_code = app.newest_code().is_some();
    keys.add_if(has_code, "C", "copy the newest code of the conversation");
    let can_start = app.can_start_fresh();
    keys.add_if(
        can_start,
        "N",
        "let the planner start fresh with short notes",
    );
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add("n", "add a task yourself");
    keys.add("i", "discuss an idea before it becomes tasks");
    keys.add("tab", "go to the next pane");
    let can_hide = app.panes.columns.get() == Columns::Three;
    keys.add_if(can_hide, ">", "hide the conversation");
}

fn answers(app: &App, kept: &Kept, keys: &mut Keys) {
    keys.add("esc", "leave the list. What you have chosen stays");
    if kept.over.is_some() {
        return;
    }
    let choice = &kept.choice;
    let is_approach = matches!(kept.asked, Asked::Approach(..));
    if let Some(topic) = choice.topic() {
        keys.add(UP_DOWN, "move to an answer");
        keys.add("1-9", "choose an answer by its number");
        keys.add_if(topic.multiple, "space", "switch an answer on or off");
    } else {
        keys.add("1-9", "go back to a question by its number");
    }
    keys.add(
        "enter",
        match (choice.sends(), choice.position()) {
            (true, _) if is_approach => "approve the approach with your answer",
            (true, _) => "send your answer",
            (false, Some(_)) => "go on to the next question",
            (false, None) => "go to the question that has no answer yet",
        },
    );
    let is_several = choice.topics().len() > 1;
    keys.add_if(
        is_several,
        LEFT_RIGHT,
        "go to the question before, or to the next",
    );
    let has_topic = choice.position().is_some();
    keys.add_if(has_topic, "c", "add a comment to your answer");
    hand_over(app, keys);
    let hits = app.hits.borrow();
    let bars = [Scrolled::Question, Scrolled::Options, Scrolled::Settled];
    let scrolls = hits.scrollbars.has_details() || bars.iter().any(|bar| hits.scrollbars.has(*bar));
    keys.add_if(scrolls, "page up/down", "scroll the question");
}

fn on_board(app: &App, keys: &mut Keys) {
    keys.explain(board::hints(app));
    keys.add_if(app.has_graph(), "g", "show the graph of the tasks");
    keys.add("n", "add a task yourself");
    keys.add("1 2 3", "go to the tasks, the details or the planner");
    keys.add("u", "show what tokens were used for");
}

fn in_usage(app: &App, keys: &mut Keys) {
    let spent = &app.spent;
    let is_details = spent.details.is_some();
    let has_rows = !app.used_rows(&app.used()).is_empty();
    if is_details {
        let hits = app.hits.borrow();
        keys.add_if(hits.scrollbars.has(Scrolled::UsedRuns), SCROLL, "scroll");
    } else if has_rows {
        match spent.shape {
            Shape::Map => keys.add("arrows", "choose a part of the map"),
            Shape::List => keys.add(UP_DOWN, "choose a row"),
        }
    }
    let mut hints = usage::hints(app);
    hints.retain(|hint| has_rows || *hint != ("enter", "show"));
    if !is_details && spent.within.is_none() {
        // There is nothing to go back to, so both keys do the same.
        hints.retain(|(key, _)| *key != "u");
        keys.add("u, esc", "close the usage");
    }
    keys.explain(hints);
    if spent.context.is_none() {
        keys.add("d, w, a", "show today, the last 7 days, or everything");
        // Costs are not divided into kinds of tokens.
        let has_cached = !spent.in_dollars;
        keys.add_if(has_cached, "c", "show or hide cached tokens in the charts");
    }
}

fn in_ideas(app: &App, keys: &mut Keys) {
    let ideas = &app.ideas;
    let idea = ideas.chosen();
    let is_open = idea.is_some_and(|idea| idea.is_open());
    if !ideas.shows_talk() {
        keys.add("enter", "open the conversation of the idea");
    } else if app.can_write() {
        let text = match idea {
            Some(_) => "write to the agent of the idea",
            None => "describe a new idea",
        };
        keys.add("enter, m", text);
    }
    let asks = idea.is_some_and(|idea| is_open && idea.summary.open_questions > 0);
    keys.add_if(asks, "a", "answer the open question");
    hand_over(app, keys);
    let can_be_planned = idea.is_some_and(|idea| is_open && idea.can_be_planned());
    keys.add_if(
        can_be_planned,
        "A",
        "put the draft into the plan, after a question",
    );
    let asks_architect = ideas.shows_talk() && app.architect_asked().is_some();
    keys.add_if(asks_architect, STOP.0, STOP.1);
    keys.add_if(
        is_open,
        "d",
        "let the agent decide the rest, after a question",
    );
    let hits = app.hits.borrow();
    let (talk, settled) = (Scrolled::Conversation, Scrolled::Settled);
    let has_settled = hits.scrollbars.has(settled);
    let scrolls = match ideas.shows_settled() {
        true => has_settled,
        false => ideas.shows_talk() && hits.scrollbars.has(talk),
    };
    if ideas.shows_list() {
        let [open, over] = ideas.ordered();
        let has_ideas = !open.is_empty() || !over.is_empty();
        keys.add_if(has_ideas, UP_DOWN, "choose an idea");
        keys.add_if(scrolls, "page up/down", "scroll the conversation");
    } else {
        keys.add_if(scrolls, SCROLL, "scroll");
    }
    keys.add("n", "begin a new idea");
    keys.add_if(
        is_open,
        "x",
        "close the idea without tasks, after a question",
    );
    let is_over = idea.is_some() && !is_open;
    keys.add_if(is_over, "r", "open the idea again");
    let switch = "switch between the conversation and the decisions";
    keys.add_if(ideas.has_switch.get(), "v", switch);
    let has_more = idea.is_some_and(|idea| idea.questions().len() > 1);
    keys.add_if(has_more, "tab", "go to the next question");
    let can_dismiss = app.idea_question().is_some();
    keys.add_if(can_dismiss, "X", "dismiss the question without an answer");
    keys.add_if(has_settled, "[ or ]", "scroll the questions and decisions");
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add(
        "esc",
        match ideas.shows_list() {
            true => "go back to the panes",
            false => "go back to the list of ideas",
        },
    );
}

fn lines(keys: &[Hint], column: usize, room: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (key, text) in keys {
        let mut key = format!(" {key:<column$}");
        for text in wrap(text, room.saturating_sub(column + 1).max(1)) {
            let empty = " ".repeat(column + 1);
            let key = std::mem::replace(&mut key, empty);
            lines.push(Line::from(vec![key.fg(theme::KEY), text.into()]));
        }
    }
    lines
}

/// Call it when everything below the box is drawn, because some keys depend on what is visible.
pub fn draw_current(frame: &mut Frame<'_>, app: &App) {
    if app.help != Help::Short {
        return;
    }
    app.hits.borrow_mut().add_links(frame.buffer_mut());
    let (name, keys) = place(app);
    let everywhere = everywhere(app);
    let all = || keys.iter().chain(&everywhere);
    let longest = |part: fn(&Hint) -> &'static str| {
        let widths = all().map(|hint| Span::raw(part(hint)).width());
        widths.max().unwrap_or(0)
    };
    let column = longest(|hint| hint.0) + GAP;
    let screen = frame.area();
    // One more column is free before each key.
    let wanted = (1 + column + longest(|hint| hint.1)) as u16 + EDGES;
    let box_width = wanted.max(NARROWEST).min(screen.width.saturating_sub(2));
    let room = usize::from(box_width.saturating_sub(EDGES));
    let mut lines = {
        let mut all = lines(&keys, column, room);
        all.push(Line::default());
        all.push(style::section("Everywhere"));
        all.extend(self::lines(&everywhere, column, room));
        all
    };
    // Its title and its buttons have a line each.
    let height = (lines.len() as u16 + 2).min(screen.height.saturating_sub(2));
    let area = Rect::new(
        (screen.width - box_width) / 2,
        (screen.height - height) / 2,
        box_width,
        height,
    );
    let title = cut(&format!("Keys: {name}"), room);
    let inner = find::draw_box(frame, app, &title, area, Area::Help);
    let first = from_top(lines.len(), &app.help_scroll, inner);
    let part = [first, usize::from(inner.height), lines.len()];
    draw_rows(frame, lines.split_off(first), inner);
    draw_scrollbar(frame, &app.hits, Scrolled::Help, inner, part);
    let mut hints = vec![("?", "All keys"), ("esc", "Close")];
    hints.extend((part[2] > part[1]).then_some(MORE));
    draw_keys(frame, app, area, area.width, &hints);
}

#[cfg(test)]
mod tests;
