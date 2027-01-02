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
use choreographer_texts::tui as texts;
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
        ("a", texts::key_hints::ANSWER) => texts::keys_now::ANSWER_YOURSELF,
        ("c", texts::key_hints::COMMENT) => texts::keys_now::COMMENT_ON_LINE,
        ("c", texts::key_hints::CANCEL) => texts::keys_now::CANCEL,
        (_, texts::key_hints::OTHER_FILE) => texts::keys_now::OTHER_FILE,
        ("enter", texts::key_hints::REVIEW) => texts::keys_now::REVIEW,
        ("enter", texts::key_hints::DETAILS) => texts::keys_now::SHOW_TASK,
        ("enter", texts::key_hints::OPEN_TASK) => texts::keys_now::OPEN_TASK,
        ("enter", texts::key_hints::MORE_OR_FEWER) => texts::keys_now::MORE_OR_FEWER,
        ("enter", texts::key_hints::OPEN_IMAGE) => texts::keys_now::OPEN_IMAGE,
        ("x", texts::key_hints::REMOVE_IMAGE) => texts::keys_now::REMOVE_IMAGE,
        ("esc", texts::key_hints::LEAVE_LIST) => texts::keys_now::LEAVE_LIST,
        ("esc", texts::key_hints::PUT_ASIDE) => texts::keys_now::PUT_ASIDE,
        ("esc", texts::key_hints::BACK) => texts::keys_now::BACK,
        ("esc", texts::key_hints::CLOSE) => texts::keys_now::CLOSE,
        ("H", texts::key_hints::HOLD) => texts::keys_now::HOLD,
        ("H", texts::key_hints::RELEASE) => texts::keys_now::RELEASE,
        ("H", texts::key_hints::PAUSE) => texts::keys_now::PAUSE,
        ("H", texts::key_hints::RESUME) => texts::keys_now::RESUME,
        ("w", _) => texts::keys_now::MESSAGE_TO_WORKER,
        ("U", _) => texts::keys_now::DISSOLVE_GROUP,
        ("M", _) => texts::keys_now::MODEL,
        ("F", texts::key_hints::APPROACH_FIRST) => texts::keys_now::APPROACH_FIRST,
        ("F", _) => texts::keys_now::NO_APPROACH_FIRST,
        ("d", texts::key_hints::HIDE_FINISHED) => texts::keys_now::HIDE_FINISHED_IN_GRAPH,
        ("d", texts::key_hints::SHOW_FINISHED) => texts::keys_now::SHOW_FINISHED_IN_GRAPH,
        ("f", texts::key_hints::SHOW_PANES) => texts::keys_now::SHOW_PANES_BY_GRAPH,
        ("f", texts::key_hints::FILL_WINDOW) => texts::keys_now::FILL_WINDOW,
        ("+ or -", texts::key_hints::ZOOM) => texts::keys_now::ZOOM,
        ("=", texts::key_hints::SHOW_ALL) => texts::keys_now::SHOW_ALL,
        ("I", _) => texts::keys_now::NEXT_IMAGE,
        ("e", texts::key_hints::ALL_IMAGES) => texts::keys_now::ALL_IMAGES,
        ("e", texts::key_hints::FEWER_IMAGES) => texts::keys_now::FEWER_IMAGES,
        ("e", texts::key_hints::OPEN_ALL) => texts::keys_now::OPEN_ALL,
        ("e", _) => texts::keys_now::CLOSE_ALL,
        ("[ or ]", texts::key_hints::TO_LINKED_TASK) => texts::keys_now::TO_LINKED_TASK,
        ("v", _) => texts::keys_now::NEXT_VIEW,
        // The board.
        ("enter", texts::key_hints::OPEN) => texts::keys_now::SHOW_CARD,
        ("b", _) => return ("b, esc", texts::keys_now::CLOSE_BOARD),
        (_, texts::key_hints::MOVE) => return ("arrows", texts::keys_now::MOVE_ON_BOARD),
        (_, texts::board::CHANGE_ORDER_HINT) => {
            let key = "shift+\u{2191} \u{2193}";
            return (key, texts::keys_now::MOVE_CARD);
        }
        // The usage.
        ("enter", texts::key_hints::SHOW) => texts::keys_now::OPEN_USED,
        ("u", texts::key_hints::CLOSE) => texts::keys_now::CLOSE_USAGE,
        ("[ or ]", texts::usage::EXACT_NUMBERS_HINT) => texts::keys_now::EXACT_NUMBERS,
        ("[ or ]", texts::usage::OTHER_SESSION_HINT) => texts::keys_now::OTHER_SESSION,
        ("s", texts::usage::MILESTONES_HINT) => texts::keys_now::BY_MILESTONES,
        ("s", _) => texts::keys_now::BY_TASKS,
        ("g", texts::usage::MAP_HINT) => texts::keys_now::AS_MAP,
        ("g", texts::usage::LIST_HINT) => texts::keys_now::AS_LIST,
        ("$", texts::usage::DOLLARS_HINT) => texts::keys_now::IN_DOLLARS,
        ("$", _) => texts::keys_now::IN_TOKENS,
        ("f", _) => texts::keys_now::FILLS_CONTEXT,
        // A directory that cannot be opened.
        ("r", texts::opening::TRY_AGAIN) => texts::keys_now::TRY_AGAIN,
        ("r", texts::key_hints::START_DAEMON) => texts::keys_now::START_DAEMON,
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
        keys.add("T", texts::keys_now::THEMES);
        return (texts::keys_now::TITLE_DIRECTORY.into(), keys.finish());
    }
    let mut keys = Keys::default();
    if let Some(kept) = app.choosing() {
        answers(app, kept, &mut keys);
        return (texts::keys_now::TITLE_ANSWERS.into(), keys.finish());
    }
    let is_stopped = app.connection == Connection::DaemonStopped;
    keys.add_if(is_stopped, "r", texts::keys_now::START_DAEMON);
    let name = if app.board.is_open() {
        on_board(app, &mut keys);
        texts::keys_now::TITLE_BOARD
    } else if app.spent.is_open() {
        in_usage(app, &mut keys);
        match (&app.spent.context, &app.spent.details) {
            (Some(_), _) => texts::keys_now::TITLE_CONTEXT,
            (None, Some(_)) => texts::keys_now::TITLE_RUNS,
            (None, None) => texts::keys_now::TITLE_USAGE,
        }
    } else if app.ideas.is_open() {
        in_ideas(app, &mut keys);
        texts::keys_now::TITLE_IDEAS
    } else {
        let is_untrusted = !app.untrusted().is_empty();
        let allow = texts::keys_now::ALLOW_COMMANDS;
        keys.add_if(is_untrusted, "t", allow);
        match app.panes.focused() {
            Pane::Tasks => {
                in_tasks(app, &mut keys);
                texts::keys_now::TITLE_TASKS
            }
            Pane::Details => {
                in_details(app, &mut keys);
                return (app.view().name(), keys.finish());
            }
            Pane::Planner => {
                in_conversation(app, &mut keys);
                texts::keys_now::TITLE_PLANNER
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
        keys.add_if(waits, "o", texts::keys_now::DECIDE);
        // An idea has its own place for messages.
        let writes = app.connection == Connection::Connected && !app.ideas.is_open();
        keys.add_if(writes, "m", texts::keys_now::MESSAGE);
        keys.add("/", texts::keys_now::FIND);
        let asks = app.new_permissions() > 0;
        keys.add_if(asks, "E", texts::keys_now::PERMISSIONS);
        let decided = !asks && app.new_decisions() > 0;
        keys.add_if(decided, "E", texts::keys_now::DECISIONS);
    }
    let dims = match app.focus_mode.is_on() {
        true => texts::keys_now::END_FOCUS_MODE,
        false => texts::keys_now::FOCUS_MODE,
    };
    keys.add_if(app.can_dim(), "Z", dims);
    keys.add("q", texts::keys_now::LEAVE);
    keys.0
}

/// The answers that the middle pane offers now, which work from every pane.
fn decide(app: &App, keys: &mut Keys) {
    let Some(decision) = app.deciding() else {
        return;
    };
    let is_review = app.view() == View::Review;
    keys.add_if(is_review, "esc", texts::keys_now::LEAVE_REVIEW);
    for key in decision::answers(app) {
        let text = match (key, decision.kind) {
            ("enter", _) if app.view() == View::Graph => texts::keys_now::SHOW_NEEDING_TASK,
            ("enter", _) => texts::keys_now::REVIEW,
            ("c", _) => texts::keys_now::CANCEL,
            ("a", Kind::Proposal) => texts::keys_now::ACCEPT,
            ("x", Kind::Proposal) => texts::keys_now::REJECT,
            ("a", Kind::PlannerQuestion | Kind::Question) => texts::keys_now::ANSWER,
            ("x", Kind::PlannerQuestion) => texts::keys_now::DISMISS,
            ("a", Kind::Approach) => texts::keys_now::APPROVE_APPROACH,
            ("r", Kind::Approach) => texts::keys_now::COMMENT_ON_APPROACH,
            ("r", Kind::Failure) => texts::keys_now::RETRY,
            ("a", Kind::Review) => texts::keys_now::APPROVE,
            ("r", Kind::Review) => texts::keys_now::REQUEST_CHANGES,
            ("x", Kind::Review) => texts::keys_now::REJECT_WORK,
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

const LINKS: Hint = ("L", texts::keys_now::NEXT_LINK);

const STOP: Hint = ("K", texts::keys_now::STOP_ARCHITECT);

fn in_tasks(app: &App, keys: &mut Keys) {
    let line = app.focused_line();
    if let Some((_, is_open)) = line {
        let text = match is_open {
            true => texts::keys_now::HIDE_FINISHED,
            false => texts::keys_now::SHOW_FINISHED,
        };
        keys.add("enter, space", text);
    }
    let has_rows = app.listed().iter().any(|listed| !listed.rows.is_empty());
    keys.add_if(has_rows, UP_DOWN, texts::keys_now::SELECT_TASK);
    // The key belongs to the line of finished tasks as long as that is current.
    let mut others = Keys::default();
    decide(app, &mut others);
    others.explain(match app.shows_details() {
        true => details_hints(app),
        false => hold_hint(app),
    });
    others.add_if(
        app.selection.is_some(),
        "enter",
        texts::keys_now::GO_TO_TASK,
    );
    if line.is_some() {
        others.0.retain(|(key, _)| *key != "enter");
    }
    others
        .0
        .into_iter()
        .for_each(|(key, text)| keys.add(key, text));
    keys.add_if(
        scrolls_details(app),
        "page up/down",
        texts::keys_now::SCROLL_DETAILS,
    );
    keys.add_if(app.has_graph(), "g", texts::keys_now::SHOW_GRAPH);
    keys.add("n", texts::keys_now::NEW_TASK);
    keys.add("tab", texts::keys_now::NEXT_PANE);
    keys.add("b", texts::keys_now::BOARD);
    let can_hide = app.panes.columns.get() != Columns::One;
    keys.add_if(can_hide, "<", texts::keys_now::HIDE_TASKS);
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
        keys.add(SCROLL, texts::keys_now::MOVE_IN_CHANGES);
        if has_files {
            keys.add(LEFT_RIGHT, texts::keys_now::OTHER_FILE);
            keys.add("f", texts::keys_now::FILES);
        }
    }
    if view == View::Review
        && let Some(text) = app.wide_hint()
    {
        keys.add(
            "z",
            match text {
                texts::key_hints::SHOW_PANES => texts::keys_now::SHOW_PANES_BY_REVIEW,
                _ => texts::keys_now::FILL_WIDTH,
            },
        );
    }
    if view == View::Graph {
        keys.add("arrows", texts::keys_now::SELECT_TASK);
    } else if !is_diff && scrolls_details(app) {
        keys.add(SCROLL, texts::keys_now::SCROLL);
    }
    let mut hints = details_hints(app);
    hints.retain(|(_, text)| has_files || *text != texts::key_hints::OTHER_FILE);
    keys.explain(hints);
    let way_back = app.way_back().is_some();
    keys.add_if(way_back, "backspace", texts::keys_now::WAY_BACK);
    match view {
        View::Graph => keys.add("g", texts::keys_now::CLOSE_GRAPH),
        _ => keys.add_if(app.has_graph(), "g", texts::keys_now::SHOW_GRAPH),
    }
    keys.add_if(view == View::Graph, "esc", texts::keys_now::BACK);
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add_if(view == View::Log, "n", texts::keys_now::NEW_TASK);
    keys.add("tab", texts::keys_now::NEXT_PANE);
}

fn in_conversation(app: &App, keys: &mut Keys) {
    keys.add("enter", texts::keys_now::MESSAGE);
    if app.hits.borrow().scrollbars.has(Scrolled::Conversation) {
        keys.add(SCROLL, texts::keys_now::SCROLL_CONVERSATION);
        keys.add("G", texts::keys_now::NEWEST_MESSAGES);
    }
    decide(app, keys);
    keys.add_if(app.architect_asked().is_some(), STOP.0, STOP.1);
    let has_code = app.newest_code().is_some();
    keys.add_if(has_code, "C", texts::keys_now::COPY_CODE);
    let can_start = app.can_start_fresh();
    keys.add_if(can_start, "N", texts::keys_now::START_FRESH);
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add("n", texts::keys_now::NEW_TASK);
    keys.add("i", texts::keys_now::DISCUSS_IDEA);
    keys.add("tab", texts::keys_now::NEXT_PANE);
    let can_hide = app.panes.columns.get() == Columns::Three;
    keys.add_if(can_hide, ">", texts::keys_now::HIDE_CONVERSATION);
}

fn answers(app: &App, kept: &Kept, keys: &mut Keys) {
    keys.add("esc", texts::keys_now::LEAVE_ANSWERS);
    if kept.over.is_some() {
        return;
    }
    let choice = &kept.choice;
    let is_approach = matches!(kept.asked, Asked::Approach(..));
    if let Some(topic) = choice.topic() {
        keys.add(UP_DOWN, texts::keys_now::MOVE_TO_ANSWER);
        keys.add("1-9", texts::keys_now::CHOOSE_ANSWER);
        keys.add_if(topic.multiple, "space", texts::keys_now::SWITCH_ANSWER);
    } else {
        keys.add("1-9", texts::keys_now::BACK_TO_QUESTION);
    }
    keys.add(
        "enter",
        match (choice.sends(), choice.position()) {
            (true, _) if is_approach => texts::keys_now::APPROVE_WITH_ANSWER,
            (true, _) => texts::keys_now::SEND_ANSWER,
            (false, Some(_)) => texts::keys_now::NEXT_QUESTION_IN_LIST,
            (false, None) => texts::keys_now::OPEN_QUESTION,
        },
    );
    let is_several = choice.topics().len() > 1;
    keys.add_if(is_several, LEFT_RIGHT, texts::keys_now::OTHER_QUESTION);
    let has_topic = choice.position().is_some();
    keys.add_if(has_topic, "c", texts::keys_now::COMMENT_ON_ANSWER);
    hand_over(app, keys);
    let hits = app.hits.borrow();
    let bars = [Scrolled::Question, Scrolled::Options, Scrolled::Settled];
    let scrolls = hits.scrollbars.has_details() || bars.iter().any(|bar| hits.scrollbars.has(*bar));
    keys.add_if(scrolls, "page up/down", texts::keys_now::SCROLL_QUESTION);
}

fn on_board(app: &App, keys: &mut Keys) {
    keys.explain(board::hints(app));
    keys.add_if(app.has_graph(), "g", texts::keys_now::SHOW_GRAPH);
    keys.add("n", texts::keys_now::NEW_TASK);
    keys.add("1 2 3", texts::keys_now::PANES);
    keys.add("u", texts::keys_now::USAGE);
}

fn in_usage(app: &App, keys: &mut Keys) {
    let spent = &app.spent;
    let is_details = spent.details.is_some();
    let has_rows = !app.used_rows(&app.used()).is_empty();
    if is_details {
        let hits = app.hits.borrow();
        keys.add_if(
            hits.scrollbars.has(Scrolled::UsedRuns),
            SCROLL,
            texts::keys_now::SCROLL,
        );
    } else if has_rows {
        match spent.shape {
            Shape::Map => keys.add("arrows", texts::keys_now::CHOOSE_PART),
            Shape::List => keys.add(UP_DOWN, texts::keys_now::CHOOSE_ROW),
        }
    }
    let mut hints = usage::hints(app);
    hints.retain(|hint| has_rows || *hint != ("enter", texts::key_hints::SHOW));
    if !is_details && spent.within.is_none() {
        // There is nothing to go back to, so both keys do the same.
        hints.retain(|(key, _)| *key != "u");
        keys.add("u, esc", texts::keys_now::CLOSE_USAGE);
    }
    keys.explain(hints);
    if spent.context.is_none() {
        keys.add("d, w, a", texts::keys_now::DAYS);
        // Costs are not divided into kinds of tokens.
        let has_cached = !spent.in_dollars;
        keys.add_if(has_cached, "c", texts::keys_now::CACHED);
    }
}

fn in_ideas(app: &App, keys: &mut Keys) {
    let ideas = &app.ideas;
    let idea = ideas.chosen();
    let is_open = idea.is_some_and(|idea| idea.is_open());
    if !ideas.shows_talk() {
        keys.add("enter", texts::keys_now::OPEN_IDEA);
    } else if app.can_write() {
        let text = match idea {
            Some(_) => texts::keys_now::MESSAGE_TO_IDEA,
            None => texts::keys_now::DESCRIBE_IDEA,
        };
        keys.add("enter, m", text);
    }
    let asks = idea.is_some_and(|idea| is_open && idea.summary.open_questions > 0);
    keys.add_if(asks, "a", texts::keys_now::ANSWER_IN_IDEA);
    hand_over(app, keys);
    let can_be_planned = idea.is_some_and(|idea| is_open && idea.can_be_planned());
    keys.add_if(can_be_planned, "A", texts::keys_now::PLAN_IDEA);
    let asks_architect = ideas.shows_talk() && app.architect_asked().is_some();
    keys.add_if(asks_architect, STOP.0, STOP.1);
    keys.add_if(is_open, "d", texts::keys_now::DECIDE_REST);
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
        keys.add_if(has_ideas, UP_DOWN, texts::keys_now::CHOOSE_IDEA);
        keys.add_if(
            scrolls,
            "page up/down",
            texts::keys_now::SCROLL_CONVERSATION,
        );
    } else {
        keys.add_if(scrolls, SCROLL, texts::keys_now::SCROLL);
    }
    keys.add("n", texts::keys_now::NEW_IDEA);
    keys.add_if(is_open, "x", texts::keys_now::CLOSE_IDEA);
    let is_over = idea.is_some() && !is_open;
    keys.add_if(is_over, "r", texts::keys_now::OPEN_IDEA_AGAIN);
    let switch = texts::keys_now::SWITCH_IN_IDEA;
    keys.add_if(ideas.has_switch.get(), "v", switch);
    let has_more = idea.is_some_and(|idea| idea.questions().len() > 1);
    keys.add_if(has_more, "tab", texts::keys_now::NEXT_QUESTION);
    let can_dismiss = app.idea_question().is_some();
    keys.add_if(can_dismiss, "X", texts::keys_now::DISMISS);
    keys.add_if(has_settled, "[ or ]", texts::keys_now::SCROLL_SETTLED);
    keys.add_if(has_links(app), LINKS.0, LINKS.1);
    keys.add(
        "esc",
        match ideas.shows_list() {
            true => texts::keys_now::BACK_TO_PANES,
            false => texts::keys_now::BACK_TO_IDEAS,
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
        all.push(style::section(texts::help_everywhere::TITLE));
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
    let mut hints = vec![
        ("?", texts::key_hints::ALL_KEYS),
        ("esc", texts::key_hints::CLOSE_LIST),
    ];
    hints.extend((part[2] > part[1]).then_some(MORE));
    draw_keys(frame, app, area, area.width, &hints);
}

#[cfg(test)]
mod tests;
