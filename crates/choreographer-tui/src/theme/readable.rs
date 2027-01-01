//! Which texts are on which backgrounds, and how a palette becomes readable on all of them.

use super::*;

/// The contrast that a text needs, see the Web Content Accessibility Guidelines.
pub const ENOUGH: f64 = 4.5;
/// The contrast that a shape of a chart needs, from the same guidelines.
pub const VISIBLE: f64 = 3.0;
/// How much a color changes at once.
const STEP: f32 = 0.02;

/// The contrast of two 24-bit colors, from 1 to 21.
pub fn contrast(one: Color, other: Color) -> f64 {
    let number = |color| number(color).unwrap_or_else(|| panic!("{color:?} is no 24-bit color"));
    themes::contrast(number(one), number(other))
}

/// The texts and their backgrounds, as names.
pub fn pairs() -> Vec<(Color, Color)> {
    let states = [WORKING, NEEDS_YOU, DONE, FAILED, WAITING, WARNING];
    let mut pairs = Vec::new();
    let mut add = |backgrounds: &[Color], texts: &[Color]| {
        let all = backgrounds
            .iter()
            .flat_map(|b| texts.iter().map(|t| (*t, *b)));
        pairs.extend(all);
    };
    let panes = [BACKGROUND, HEADER, PANE, PANE_FOCUSED];
    add(&panes, &states);
    add(
        &panes,
        &[
            TEXT, SECONDARY, QUIET, HEADING, KEY, USER, PLANNER, AGENT, ARCHITECT, LOCATION,
        ],
    );
    add(&[SELECTED, CARD, CURSOR], &states);
    add(&[SELECTED, CARD], &[TEXT, SECONDARY]);
    add(&[SELECTED], &[KEY, ACCENT]);
    add(&[RAISED], &states);
    // The cards of the board, and the rows of the list of tasks.
    add(&panes, &[NUMBER]);
    add(&[RAISED, SELECTED], &[NUMBER]);
    add(&[LIFTED], &[TEXT, NUMBER]);
    add(&[RAISED], &[TEXT, SECONDARY, HEADING, KEY]);
    add(&[SELECTED_TEXT], &[TEXT]);
    add(&[SELECTION], &[INVERSE]);
    add(&[ON_HOLD_BAND], &[ON_HOLD]);
    add(&[PLACE_BAND], &[PLACE]);
    add(&TILES.map(|(_, behind)| behind), &[TEXT, NUMBER, HEADING]);
    add(&[NEXT_BAND], &[NEXT]);
    add(&[WORKING_BAND], &[WORKING]);
    add(&[NEEDS_YOU_BAND], &[NEEDS_YOU]);
    add(&[DONE_BAND], &[DONE]);
    add(&[MILESTONE_BAND], &[TEXT]);
    add(&[CURSOR], &[TEXT, SECONDARY, HEADING, LOCATION]);
    add(&[TITLE, TITLE_FOCUSED], &[TEXT]);
    add(&[SECTION], &[TEXT, HEADING]);
    add(
        &[INPUT],
        &[TEXT, SECONDARY, HEADING, KEY, NEEDS_YOU, WORKING, FAILED],
    );
    add(&[NEEDS_YOU_ROW], &[TEXT, NEEDS_YOU]);
    add(&[WARNING_ROW], &[TEXT]);
    add(
        &[NEEDS_YOU_ROW, FAILED_ROW, DONE_ROW],
        &[TEXT, SECONDARY, FAILED, WARNING],
    );
    add(&[NEEDS_YOU_BUTTON, FAILED_BUTTON], &[TEXT]);
    let formatted = [SECONDARY, HEADING, LINK, CODE];
    let bubbles = [
        USER_MESSAGE,
        PLANNER_MESSAGE,
        AGENT_MESSAGE,
        ARCHITECT_MESSAGE,
    ];
    add(&panes, &formatted);
    add(&bubbles, &formatted);
    add(&[USER_MESSAGE], &[TEXT, USER]);
    add(&[PLANNER_MESSAGE], &[TEXT, PLANNER, WARNING]);
    add(&[AGENT_MESSAGE], &[TEXT, AGENT]);
    add(&[ARCHITECT_MESSAGE], &[TEXT, ARCHITECT]);
    add(&[ADDED_LINE], &[TEXT, SECONDARY, ADDED]);
    add(&[REMOVED_LINE], &[TEXT, SECONDARY, REMOVED]);
    let code = [
        TEXT,
        SYNTAX_KEYWORD,
        SYNTAX_LITERAL,
        SYNTAX_COMMENT,
        SYNTAX_TYPE,
        SYNTAX_NAME,
    ];
    add(&panes, &code);
    add(&bubbles, &code);
    add(&[RAISED, CURSOR, CURSOR_WORD, SELECTED], &code);
    add(&[RAISED, SELECTED], &[HEADING, LINK, CODE, DONE, KEY]);
    // Who recommends an option.
    add(&[RAISED, SELECTED], &[PLANNER, WORKING, AGENT]);
    // The state of an idea in the list.
    add(&[SELECTED], &[ARCHITECT]);
    add(&[ADDED_LINE, REMOVED_LINE], &code);
    add(&[ADDED_WORD, REMOVED_WORD], &code);
    add(&[BUTTON, TAB], &[TEXT, KEY]);
    add(
        &[ACCENT, ARCHITECT, NEEDS_YOU, FAILED, DONE, WARNING],
        &[INVERSE],
    );
    pairs
}

/// The shapes of the charts and what is behind them, as names.
pub fn shapes() -> Vec<(Color, Color)> {
    let amounts = [NEW_CONTEXT, OUTPUT, CACHED, COST];
    let edges = TILES.map(|(edge, _)| edge);
    let all = amounts.into_iter().chain(KINDS).chain(edges);
    all.map(|shape| (shape, PANE)).collect()
}

/// Moves each text or shape that is too weak towards `strong`, which is black or white, until it is readable
/// on all of its backgrounds. The text on a strong color stays, and that color moves instead.
pub fn improve(colors: &mut [Color], strong: Color) {
    let index = |name| match name {
        Color::Indexed(number) => usize::from(number),
        _ => unreachable!("{name:?} is no name"),
    };
    let texts = pairs().into_iter().map(|pair| (pair, ENOUGH));
    let shapes = shapes().into_iter().map(|pair| (pair, VISIBLE));
    for ((text, background), enough) in texts.chain(shapes) {
        let (text, background) = (index(text), index(background));
        let moving = match text == index(INVERSE) {
            true => background,
            false => text,
        };
        let mut part = 0.0;
        let start = colors[moving];
        while contrast(colors[text], colors[background]) < enough && part < 1.0 {
            part += STEP;
            colors[moving] = mix(start, strong, part);
        }
    }
}
