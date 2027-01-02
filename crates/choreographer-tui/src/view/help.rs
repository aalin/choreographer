//! How to use this: everything that there is to know, and the steps to start with.

pub mod current;

use super::state::{Colored, State};
use super::{
    MORE, draw_background, draw_keys, draw_rows, draw_scrollbar, draw_usage, from_top, sentence,
    style, wrap,
};
use crate::app::App;
use crate::app::scrollbars::Scrolled;
use crate::mouse::Area;
use crate::theme;
use choreographer_core::assignment::Pause;
use choreographer_core::graph::{Author, TaskId};
use choreographer_core::protocol::Speaker;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

const STEPS: [&str; 5] = [
    texts::help::STEP_1,
    texts::help::STEP_2,
    texts::help::STEP_3,
    texts::help::STEP_4,
    texts::help::STEP_5,
];

/// Shown before the keys, because it explains what is always visible.
const SCREEN: (&str, &[(&str, &str)]) = (
    texts::help_top::TITLE,
    &[
        (texts::help_top::LABEL_NEEDS_YOU, texts::help_top::NEEDS_YOU),
        (texts::help_top::LABEL_NOW, texts::help_top::NOW),
        (texts::help_top::LABEL_STEP, texts::help_top::STEP),
        (
            texts::help_top::LABEL_FREE_WORKER,
            texts::help_top::FREE_WORKER,
        ),
        (texts::help_top::LABEL_PROMOTE, texts::help_top::PROMOTE),
        (
            texts::help_top::LABEL_NO_AGENTS_MD,
            texts::help_top::NO_AGENTS_MD,
        ),
        (texts::help_top::LABEL_MORE, texts::help_top::MORE),
    ],
);

const DECISIONS: (&str, &[(&str, &str)]) = (
    texts::help_deciding::TITLE,
    &[
        (
            texts::help_deciding::LABEL_OPEN_ITEM,
            texts::help_deciding::OPEN_ITEM,
        ),
        (
            texts::help_deciding::LABEL_GREEN,
            texts::help_deciding::GREEN,
        ),
        ("a", texts::help_deciding::ACCEPT),
        ("r", texts::help_deciding::REQUEST_CHANGES),
        ("x", texts::help_deciding::REJECT),
        ("c", texts::help_deciding::CANCEL),
        ("y, n", texts::help_deciding::CONFIRM),
        ("o", texts::help_deciding::NEXT),
    ],
);

const ANSWERS: (&str, &[(&str, &str)]) = (
    texts::help_answers::TITLE,
    &[
        ("\u{2191} \u{2193}, 1-9", texts::help_answers::MOVE),
        ("space", texts::help_answers::SWITCH),
        ("enter", texts::help_answers::SEND),
        ("\u{2190} \u{2192}", texts::help_answers::OTHER_QUESTION),
        ("c", texts::keys_now::COMMENT_ON_ANSWER),
        ("page up/down", texts::help_answers::SCROLL),
        ("\u{2605}", texts::help_answers::RECOMMENDED),
        ("\u{2606}", texts::help_answers::ADVISED),
        ("esc", texts::keys_now::LEAVE_ANSWERS),
    ],
);

const USAGE: (&str, &[(&str, &str)]) = (
    texts::help_usage::TITLE,
    &[
        ("$1.20", texts::help_usage::AMOUNT),
        ("$1.20+", texts::help_usage::AT_LEAST),
    ],
);

const LIMITS: (&str, &[(&str, &str)]) = (
    texts::help_limits::TITLE,
    &[
        (
            texts::help_limits::LABEL_FIVE_HOURS,
            texts::help_limits::FIVE_HOURS,
        ),
        (
            texts::help_limits::LABEL_SEVEN_DAYS,
            texts::help_limits::SEVEN_DAYS,
        ),
        (texts::help_limits::LABEL_RESET, texts::help_limits::RESET),
        (texts::help_limits::LABEL_AGE, texts::help_limits::AGE),
    ],
);

/// All states of a task or other work, with what they mean.
fn states() -> Vec<(State, &'static str)> {
    let task = TaskId;
    vec![
        (State::NeedsAnswer, texts::help_states::NEEDS_ANSWER),
        (State::NeedsApproval, texts::help_states::NEEDS_APPROVAL),
        (State::NeedsReview, texts::help_states::NEEDS_REVIEW),
        (State::Failed, texts::help_states::FAILED),
        (State::Working, texts::help_states::WORKING),
        (
            State::PreparesApproach,
            texts::help_states::PREPARES_APPROACH,
        ),
        (
            State::ResolvesConflicts,
            texts::help_states::RESOLVES_CONFLICTS,
        ),
        (
            State::FixesChecksAfterMerge,
            texts::help_states::FIXES_CHECKS_AFTER_MERGE,
        ),
        (State::FixesCheck, texts::help_states::FIXES_CHECK),
        (State::AsksPlanner, texts::help_states::ASKS_PLANNER),
        (
            State::ArchitectDecides,
            texts::help_states::ARCHITECT_DECIDES,
        ),
        (State::AgentReviews, texts::help_states::AGENT_REVIEWS),
        (State::Merging, texts::help_states::MERGING),
        (State::OnHold("later".into()), texts::help_states::ON_HOLD),
        (
            State::WorkPaused(Box::new(Pause {
                by: Author::User,
                reason: None,
                since: None,
            })),
            texts::help_states::WORK_PAUSED,
        ),
        (State::WorkPausing, texts::help_states::WORK_PAUSING),
        (
            State::BehindHold(vec![task(2)]),
            texts::help_states::BEHIND_HOLD,
        ),
        (
            State::Blocked(vec![task(2), task(3)]),
            texts::help_states::BLOCKED,
        ),
        (State::HeldBack(task(4)), texts::help_states::HELD_BACK),
        (
            State::NeedsInstructions,
            texts::help_states::NEEDS_INSTRUCTIONS,
        ),
        (State::PlannerPrepares, texts::help_states::PLANNER_PREPARES),
        (State::WaitsForWorker, texts::help_states::WAITS_FOR_WORKER),
        (
            State::WaitsForReviewer,
            texts::help_states::WAITS_FOR_REVIEWER,
        ),
        (State::WaitsForMerge, texts::help_states::WAITS_FOR_MERGE),
        (State::Paused, texts::help_states::PAUSED),
        (State::CannotStart, texts::help_states::CANNOT_START),
        (
            State::LimitReached("Claude limit reached, continues at 00:20".into()),
            texts::help_states::LIMIT_REACHED,
        ),
        (State::Done, texts::help_states::DONE),
        (State::Cancelled, texts::help_states::CANCELLED),
    ]
}

const KEYS: [(&str, &[(&str, &str)]); 14] = [
    (
        texts::help_everywhere::TITLE,
        &[
            ("?", texts::help_everywhere::HELP),
            ("o", texts::keys_now::DECIDE),
            ("b", texts::help_everywhere::BOARD),
            ("u", texts::help_everywhere::USAGE),
            ("i", texts::help_everywhere::IDEAS),
            ("/", texts::help_everywhere::FIND),
            ("P", texts::help_everywhere::PROMOTE),
            ("A, D", texts::help_everywhere::AGENTS_MD),
            ("L", texts::help_everywhere::LINKS),
            ("I", texts::help_everywhere::IMAGES),
            ("m", texts::keys_now::MESSAGE),
            ("n", texts::help_everywhere::NEW_TASK),
            ("H", texts::help_everywhere::HOLD),
            ("w", texts::help_everywhere::MESSAGE_TO_WORKER),
            ("M", texts::help_everywhere::MODEL),
            ("F", texts::help_everywhere::APPROACH_FIRST),
            ("U", texts::help_everywhere::DISSOLVE_GROUP),
            ("T", texts::help_everywhere::THEMES),
            ("E", texts::help_everywhere::PERMISSIONS),
            ("p", texts::help_everywhere::PAUSE),
            ("q", texts::help_everywhere::LEAVE),
            ("R", texts::help_everywhere::TRY_NOW),
            ("S", texts::help_everywhere::STOP),
            ("r", texts::help_everywhere::TRY_AGAIN),
            ("t", texts::help_everywhere::ALLOW_COMMANDS),
        ],
    ),
    (
        texts::help_text_boxes::TITLE,
        &[
            ("enter", texts::help_text_boxes::SEND),
            ("ctrl+j", texts::help_text_boxes::NEW_LINE),
            ("ctrl+g", texts::help_text_boxes::OWN_EDITOR),
            ("esc", texts::help_text_boxes::LEAVE),
            (
                texts::help_text_boxes::LABEL_UNSENT,
                texts::help_text_boxes::UNSENT,
            ),
            ("ctrl+u", texts::help_text_boxes::EMPTY),
            ("ctrl+z, ctrl+y", texts::help_text_boxes::UNDO),
            ("arrows", texts::help_text_boxes::MOVE),
            ("home, end", texts::help_text_boxes::LINE_ENDS),
            ("ctrl+w", texts::help_text_boxes::REMOVE_WORD),
            (
                texts::help_text_boxes::LABEL_DRAG_FILE,
                texts::help_text_boxes::DRAG_FILE,
            ),
            ("ctrl+v", texts::help_text_boxes::PASTE_IMAGE),
            (
                texts::help_text_boxes::LABEL_IMAGE,
                texts::help_text_boxes::IMAGE,
            ),
            ("page up/down", texts::help_text_boxes::SCROLL),
            (
                texts::help_text_boxes::LABEL_MOUSE,
                texts::help_text_boxes::MOUSE,
            ),
        ],
    ),
    (
        texts::help_ideas::TITLE,
        &[
            ("/plan", texts::help_ideas::PLAN_COMMAND),
            ("\u{2191} \u{2193}", texts::keys_now::CHOOSE_IDEA),
            ("enter, m", texts::help_ideas::WRITE),
            ("n", texts::keys_now::NEW_IDEA),
            ("x, r", texts::help_ideas::CLOSE),
            ("a, tab, X", texts::help_ideas::ANSWER),
            ("J", texts::help_ideas::HAND_OVER),
            ("d", texts::help_ideas::DECIDE_REST),
            (
                texts::help_ideas::LABEL_DECISION,
                texts::help_ideas::DECISION,
            ),
            ("A", texts::help_ideas::PLAN),
            ("K", texts::help_ideas::STOP_ARCHITECT),
            ("@architect", texts::help_ideas::ASK_ARCHITECT),
            ("L, enter", texts::help_ideas::TASKS),
            ("v", texts::help_ideas::SWITCH),
            ("page up/down", texts::help_ideas::SCROLL),
            (texts::key_hints::IDEAS_1_WAITS, texts::help_ideas::WAITING),
            ("esc, i", texts::help_ideas::BACK),
        ],
    ),
    (
        texts::help_board::TITLE,
        &[
            ("On hold", texts::help_board::ON_HOLD),
            ("Next", texts::help_board::NEXT),
            (texts::help_board::LABEL_ORDER, texts::help_board::ORDER),
            ("Working", texts::help_board::WORKING),
            ("Needs you", texts::help_board::NEEDS_YOU),
            ("Done", texts::help_board::DONE),
            ("arrows", texts::help_board::MOVE),
            ("enter", texts::help_board::OPEN),
            (
                texts::help_board::LABEL_DRAG_CARD,
                texts::help_board::DRAG_CARD,
            ),
            ("shift+\u{2191} \u{2193}", texts::help_board::MOVE_CARD),
            ("g", texts::help_board::GRAPH),
            ("1 2 3", texts::help_board::PANES),
            ("b, esc", texts::keys_now::CLOSE_BOARD),
        ],
    ),
    (
        texts::help_used::TITLE,
        &[
            (
                texts::help_used::LABEL_NEW_CONTEXT,
                texts::help_used::NEW_CONTEXT,
            ),
            (texts::help_used::LABEL_OUTPUT, texts::help_used::OUTPUT),
            (texts::help_used::LABEL_CACHED, texts::help_used::CACHED),
            (texts::help_used::LABEL_STEPS, texts::help_used::STEPS),
            ("\u{2265}", texts::help_used::AT_LEAST),
            ("arrows", texts::help_used::MOVE),
            ("d, w, a", texts::help_used::DAYS),
            ("$", texts::help_used::DOLLARS),
            ("s", texts::help_used::MILESTONES),
            ("g", texts::help_used::MAP),
            ("[ or ]", texts::help_used::CHART),
            ("enter", texts::help_used::OPEN),
            ("f", texts::help_used::CONTEXT),
            ("[ or ]", texts::help_used::OTHER_SESSION),
            ("~", texts::help_used::ESTIMATED),
            ("esc", texts::help_used::BACK),
            ("u", texts::help_used::CLOSE),
        ],
    ),
    (
        texts::help_panes::TITLE,
        &[
            ("1 2 3, tab", texts::help_panes::FOCUS),
            ("\u{2191} \u{2193}", texts::help_panes::SELECT),
            (
                texts::help_panes::LABEL_FINISHED,
                texts::help_panes::FINISHED,
            ),
            ("enter, space", texts::help_panes::OPEN),
            ("page up/down", texts::help_panes::SCROLL),
            ("< >", texts::help_panes::HIDE),
            ("Z", texts::help_panes::FOCUS_MODE),
            ("+ -", texts::help_panes::WIDTH),
            ("=", texts::help_panes::NORMAL_WIDTH),
        ],
    ),
    (
        texts::help_conversation::TITLE,
        &[
            ("enter", texts::help_conversation::WRITE),
            ("\u{258e}", texts::help_conversation::MESSAGE),
            ("@architect", texts::help_conversation::ASK_ARCHITECT),
            (
                texts::help_conversation::LABEL_SENDING,
                texts::help_conversation::SENDING,
            ),
            (
                texts::help_conversation::LABEL_SENT,
                texts::help_conversation::SENT,
            ),
            (
                texts::help_conversation::LABEL_READ,
                texts::help_conversation::READ,
            ),
            (
                texts::help_conversation::LABEL_NOT_SENT,
                texts::help_conversation::NOT_SENT,
            ),
            (
                "\u{2713} \u{2717} ? \u{2013} \u{b7}",
                texts::help_conversation::EVENTS,
            ),
            ("G", texts::help_conversation::NEWEST),
            ("K", texts::help_conversation::STOP_ARCHITECT),
            ("N", texts::help_conversation::START_FRESH),
        ],
    ),
    (
        texts::help_details::TITLE,
        &[
            ("v", texts::help_details::NEXT_VIEW),
            ("e", texts::help_details::OPEN_ALL),
            ("g", texts::help_details::GRAPH),
            ("d", texts::help_details::FINISHED),
            ("s", texts::help_details::PICTURE),
            ("f", texts::help_details::FILL_WINDOW),
            ("+ - =", texts::help_details::ZOOM),
            ("arrows", texts::help_details::SELECT),
            ("enter", texts::help_details::OPEN),
            ("[ or ]", texts::help_details::LINKS),
            ("backspace", texts::help_details::WAY_BACK),
            (
                texts::help_details::LABEL_IMAGES,
                texts::help_details::IMAGES,
            ),
            ("c", texts::help_details::CANCEL),
            ("x", texts::help_details::REJECT),
            (
                texts::help_details::LABEL_LONG_TITLE,
                texts::help_details::LONG_TITLE,
            ),
            ("esc", texts::help_details::BACK),
        ],
    ),
    (
        texts::help_proposal::TITLE,
        &[
            ("a, x", texts::help_proposal::DECIDE),
            ("J", texts::help_proposal::HAND_OVER),
            ("esc", texts::help_proposal::PUT_ASIDE),
        ],
    ),
    (
        texts::help_approach::TITLE,
        &[
            ("a", texts::help_approach::APPROVE),
            ("r", texts::help_approach::COMMENT),
            ("page up/down", texts::help_approach::SCROLL),
            ("c", texts::help_approach::CANCEL),
        ],
    ),
    (
        texts::help_so_far::TITLE,
        &[
            ("\u{2191} \u{2193}, [ or ]", texts::help_so_far::MOVE),
            ("f", texts::keys_now::FILES),
            ("\u{258c}", texts::help_so_far::NEW),
        ],
    ),
    (
        texts::help_review::TITLE,
        &[
            ("z", texts::help_review::WIDTH),
            ("\u{2191} \u{2193}", texts::help_review::MOVE),
            ("\u{2190} \u{2192}", texts::help_review::FILES),
            ("[ or ]", texts::help_review::FILES_EVERYWHERE),
            ("f", texts::help_review::OUTLINE),
            (texts::help_review::LABEL_IMAGES, texts::help_review::IMAGES),
            ("\u{2606}", texts::help_review::ADVISED),
            ("c", texts::help_review::COMMENT),
            ("r", texts::help_review::REQUEST_CHANGES),
            ("a", texts::help_review::APPROVE),
            ("x", texts::help_review::REJECT),
            ("esc", texts::help_review::LEAVE),
        ],
    ),
    (
        texts::help_copy::TITLE,
        &[
            (texts::help_copy::LABEL_BUTTON, texts::help_copy::BUTTON),
            ("C", texts::help_copy::NEWEST_CODE),
            (texts::help_copy::LABEL_DRAG, texts::help_copy::DRAG),
            (
                texts::help_copy::LABEL_DOUBLE_CLICK,
                texts::help_copy::DOUBLE_CLICK,
            ),
            ("esc, click", texts::help_copy::REMOVE_SELECTION),
            ("ctrl+c", texts::help_copy::TEXT_BOX),
            (
                texts::help_copy::LABEL_NOTHING_ARRIVES,
                texts::help_copy::NOTHING_ARRIVES,
            ),
        ],
    ),
    (
        texts::help_mouse::TITLE,
        &[
            (texts::help_mouse::LABEL_MOVE, texts::help_mouse::MOVE),
            (texts::help_mouse::LABEL_CLICK, texts::help_mouse::CLICK),
            (
                texts::help_mouse::LABEL_CLICK_AGAIN,
                texts::help_mouse::CLICK_AGAIN,
            ),
            (
                texts::help_mouse::LABEL_CLICK_LINES,
                texts::help_mouse::CLICK_LINES,
            ),
            (
                texts::help_mouse::LABEL_CLICK_ROW,
                texts::help_mouse::CLICK_ROW,
            ),
            (
                texts::help_mouse::LABEL_CLICK_LINK,
                texts::help_mouse::CLICK_LINK,
            ),
            (
                texts::help_mouse::LABEL_WITH_TERMINAL,
                texts::help_mouse::LINK_WITH_TERMINAL,
            ),
            (texts::help_mouse::LABEL_WHEEL, texts::help_mouse::WHEEL),
            (
                texts::help_mouse::LABEL_DRAG_BAR,
                texts::help_mouse::DRAG_BAR,
            ),
            ("\u{2191} \u{2193}", texts::help_mouse::LONG_LINE),
            (texts::help_mouse::LABEL_DRAG, texts::help_mouse::DRAG),
            (
                texts::help_mouse::LABEL_DRAG_BORDER,
                texts::help_mouse::DRAG_BORDER,
            ),
            ("\u{2039} \u{203a}", texts::help_mouse::HIDE_PANE),
            (
                texts::help_mouse::LABEL_WITH_TERMINAL,
                texts::help_mouse::SELECT_WITH_TERMINAL,
            ),
        ],
    ),
];

pub fn draw_help(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inner = draw_background(frame, area, true);
    let title = Rect::new(area.x + 1, area.y, area.width, area.height.min(1));
    frame.render_widget(
        Line::from(style::focused_title(texts::help::TITLE)),
        title.intersection(area),
    );
    app.hits.borrow_mut().add_area(area, Area::Help);
    let width = inner.width as usize;
    let mut lines: Vec<Line<'_>> = vec![style::section(texts::help::STEPS_TITLE)];
    for (index, step) in STEPS.iter().enumerate() {
        let text = wrap(&format!("{} {step}", index + 1), width.saturating_sub(2));
        lines.extend(text.into_iter().map(|line| Line::from(format!("  {line}"))));
    }
    let mut add = |heading: &str, keys: &[(&str, &str)]| {
        lines.push(Line::default());
        lines.push(style::section(heading));
        let longest = keys.iter().map(|(key, _)| key.chars().count()).max();
        let column = longest.unwrap_or_default().max(12) + 2;
        // A narrow screen needs its columns for the text.
        let column = if width < 80 { 14 } else { column };
        for (key, text) in keys {
            let mut name = key.to_string();
            if name.chars().count() >= column {
                lines.push(format!("  {name}").fg(theme::KEY).into());
                name.clear();
            }
            let mut key = format!("  {name:<column$}");
            let text = wrap(text, width.saturating_sub(key.chars().count()));
            for line in text {
                let empty = " ".repeat(key.chars().count());
                let key = std::mem::replace(&mut key, empty);
                lines.push(Line::from(vec![key.fg(theme::KEY), line.into()]));
            }
        }
    };
    add(SCREEN.0, SCREEN.1);
    add(DECISIONS.0, DECISIONS.1);
    add(ANSWERS.0, ANSWERS.1);
    // An amount would look like a bill to somebody with a subscription.
    let numbers = if app.limits.are_known() {
        LIMITS
    } else {
        USAGE
    };
    add(numbers.0, numbers.1);
    for (heading, keys) in KEYS {
        add(heading, keys);
    }
    lines.push(Line::default());
    lines.push(style::section(texts::help_states::TITLE));
    let symbols = texts::help_states::SYMBOLS;
    let symbols = wrap(symbols, width.saturating_sub(2)).into_iter();
    lines.extend(symbols.map(|line| Line::from(format!("  {line}"))));
    for (state, text) in states() {
        const COLUMN: usize = 32;
        let name = format!("  {:<COLUMN$}", state.text());
        let room = width.saturating_sub(COLUMN + 2);
        if room >= 20 {
            let mut name = name;
            for line in wrap(text, room) {
                let empty = " ".repeat(COLUMN + 2);
                let name = std::mem::replace(&mut name, empty);
                lines.push(Line::from(vec![name.fg(state.color()), line.into()]));
            }
        } else {
            lines.push(name.trim_end().to_owned().fg(state.color()).into());
            let text = wrap(text, width.saturating_sub(4)).into_iter();
            lines.extend(text.map(|line| Line::from(format!("    {line}"))));
        }
    }
    let first = from_top(lines.len(), &app.help_scroll, inner);
    let (count, visible) = (lines.len(), usize::from(inner.height));
    draw_rows(frame, lines.split_off(first), inner);
    let part = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Help, inner, part);
    let hint = (count > visible).then_some(MORE.0);
    let mut hints = vec![
        ("esc", texts::key_hints::CLOSE_HELP),
        ("T", texts::key_hints::THEMES),
        ("\u{2191}\u{2193}", texts::key_hints::SCROLL),
    ];
    hints.extend(hint.map(|_| MORE));
    let room = area.width.saturating_sub(draw_usage(frame, app, area));
    draw_keys(frame, app, area, room, &hints);
}

/// Shows the first steps until there is work, and returns the area that is left.
pub fn draw_start(frame: &mut Frame<'_>, app: &App, area: Rect) -> Rect {
    if !app.assignments.is_empty() {
        return area;
    }
    let has_asked = app.chat.messages.iter().any(|m| m.speaker == Speaker::User);
    let has_plan = !app.plan.graph.tasks.is_empty();
    let step = match () {
        () if has_plan => 2,
        () if has_asked || !app.plan.proposals.is_empty() => 1,
        () => 0,
    };
    let mut lines = vec![style::section(texts::help::START_TITLE)];
    for (index, text) in STEPS.iter().enumerate() {
        let (mark, color) = match index.cmp(&step) {
            std::cmp::Ordering::Less => ("\u{2713}", Style::new().fg(theme::DONE)),
            std::cmp::Ordering::Equal => ("\u{25b8}", Style::new().bold()),
            std::cmp::Ordering::Greater => (" ", Style::new().fg(theme::SECONDARY)),
        };
        let mut start = format!("{mark} {} ", index + 1);
        let text = wrap(text, (area.width as usize).saturating_sub(4));
        for mut line in sentence::lines(app, &text, color) {
            let start = std::mem::replace(&mut start, "    ".into());
            line.spans.insert(0, Span::styled(start, color));
            lines.push(line);
        }
    }
    lines.push(Line::default());
    let height = lines.len() as u16;
    // The newest activity must stay visible.
    if area.height < height + 2 {
        return area;
    }
    let [top, rest] =
        Layout::vertical([Constraint::Length(height), Constraint::Fill(1)]).areas(area);
    sentence::add_buttons(app, &lines, top);
    draw_rows(frame, lines, top);
    rest
}
