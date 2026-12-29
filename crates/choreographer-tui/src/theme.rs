//! All colors, named by what they mean. No other file mentions a concrete color.
//!
//! Everything is drawn with 24-bit colors. [`Mode::apply`] then changes the finished frame for
//! terminals with fewer colors.

use choreographer_syntax::Kind;
use ratatui::buffer::{Buffer, Cell};
pub use ratatui::style::Color;
use ratatui::style::{Modifier, Style};

/// Behind and between the panes.
pub const BACKGROUND: Color = Color::from_u32(0x0010_1118);
/// The first line of the screen.
pub const HEADER: Color = Color::from_u32(0x001d_2030);
pub const PANE: Color = Color::from_u32(0x001a_1b26);
pub const PANE_FOCUSED: Color = Color::from_u32(0x0022_263a);
/// The first line of a pane.
pub const TITLE: Color = Color::from_u32(0x0029_2e42);
pub const TITLE_FOCUSED: Color = Color::from_u32(0x003b_579e);
/// The headings between the tasks, such as milestones.
pub const SECTION: Color = Color::from_u32(0x002f_2b4a);
/// The selected row of a list, and the selected box.
pub const SELECTED: Color = Color::from_u32(0x002b_3860);
/// The current line of a review.
pub const CURSOR: Color = Color::from_u32(0x002b_3862);
/// A box of the graph.
pub const CARD: Color = Color::from_u32(0x0016_161e);
/// A card of the board, on [`PANE`].
pub const RAISED: Color = Color::from_u32(0x0029_2d42);
/// A card of the board that the mouse holds.
pub const LIFTED: Color = Color::from_u32(0x003d_4468);
/// The bands with the titles of the columns of the board.
pub const ON_HOLD_BAND: Color = Color::from_u32(0x002c_3150);
pub const NEXT_BAND: Color = Color::from_u32(0x003d_2f62);
pub const WORKING_BAND: Color = Color::from_u32(0x0014_3f58);
pub const NEEDS_YOU_BAND: Color = Color::from_u32(0x0055_331c);
pub const DONE_BAND: Color = Color::from_u32(0x0026_4229);
/// Where the user writes. A text box that waits is [`RAISED`].
pub const INPUT: Color = Color::from_u32(0x0030_3654);
/// Selected text in it.
pub const SELECTED_TEXT: Color = Color::from_u32(0x0045_5396);
/// What the mouse has selected in any other text. It is light, so that it differs from every other
/// background. The text on it is [`INVERSE`].
pub const SELECTION: Color = Color::from_u32(0x00b4_c2f0);
/// A button that is not the current one of several.
pub const BUTTON: Color = Color::from_u32(0x0031_457a);
/// The rows about what needs the user.
pub const NEEDS_YOU_ROW: Color = Color::from_u32(0x0040_2a1c);
/// The label of these rows and its text at the height of a flash.
const FLASH: Color = Color::from_u32(0x00a0_501a);
const FLASH_TEXT: Color = Color::from_u32(0x00ff_ece0);
/// The place for a decision about something that failed, and what is said after a decision.
pub const FAILED_ROW: Color = Color::from_u32(0x0041_2230);
pub const DONE_ROW: Color = Color::from_u32(0x001f_3529);
/// A decision that is not open.
pub const NEEDS_YOU_BUTTON: Color = Color::from_u32(0x007a_4a22);
/// The same for a failure, and an answer that throws something away.
pub const FAILED_BUTTON: Color = Color::from_u32(0x0080_3044);
/// The bubbles of the conversation. Their lower edges are drawn in the same colors.
pub const USER_MESSAGE: Color = Color::from_u32(0x0012_4341);
pub const PLANNER_MESSAGE: Color = Color::from_u32(0x0033_2850);
pub const AGENT_MESSAGE: Color = Color::from_u32(0x0045_2540);
pub const ADDED_LINE: Color = Color::from_u32(0x001d_3b2a);
pub const REMOVED_LINE: Color = Color::from_u32(0x0045_202d);
/// Words that changed, in a line that stayed similar.
pub const ADDED_WORD: Color = Color::from_u32(0x0026_5438);
pub const REMOVED_WORD: Color = Color::from_u32(0x0070_2e3d);
/// Such words in the current line, on [`CURSOR`].
pub const CURSOR_WORD: Color = Color::from_u32(0x0036_467c);

pub const TEXT: Color = Color::from_u32(0x00c8_d3f5);
/// Hints and details that matter less than the text next to them.
pub const SECONDARY: Color = Color::from_u32(0x00a0_a9d0);
/// What is only read when it is looked for, such as events and calls of tools.
pub const QUIET: Color = Color::from_u32(0x0089_92bf);
/// Text on a strong color, such as [`ACCENT`].
pub const INVERSE: Color = Color::from_u32(0x0016_161e);
pub const HEADING: Color = Color::from_u32(0x00ff_c777);
/// What is current, and the focus. Buttons are a darker shade of it.
pub const ACCENT: Color = Color::from_u32(0x007a_a2f7);
/// The name of a key.
pub const KEY: Color = Color::from_u32(0x008f_c1ff);

pub const USER: Color = Color::from_u32(0x004f_d6be);
pub const PLANNER: Color = Color::from_u32(0x00bb_9af7);
/// An agent of the user that is connected from outside.
pub const AGENT: Color = Color::from_u32(0x00ff_8ad8);

pub const WORKING: Color = Color::from_u32(0x0056_ccff);
pub const NEEDS_YOU: Color = Color::from_u32(0x00ff_9e64);
pub const NEXT: Color = Color::from_u32(0x00bb_9af7);
pub const DONE: Color = Color::from_u32(0x009e_ce6a);
pub const FAILED: Color = Color::from_u32(0x00ff_7a93);
/// Somebody wants it to wait, so it is quieter than [`WAITING`].
pub const ON_HOLD: Color = SECONDARY;
pub const WAITING: Color = Color::from_u32(0x0097_a6e8);
/// The number of a task, in front of its title.
pub const NUMBER: Color = Color::from_u32(0x0070_dccb);
/// The place of a task that starts soon, and what is behind it.
pub const PLACE: Color = Color::from_u32(0x00e4_d8ff);
pub const PLACE_BAND: Color = Color::from_u32(0x0058_4394);
/// Something that gets scarce or is not as usual, but needs no decision.
pub const WARNING: Color = Color::from_u32(0x00e0_af68);

pub const ADDED: Color = DONE;
pub const CHANGED: Color = WARNING;
pub const REMOVED: Color = FAILED;
/// The place in the code that lines of a review belong to.
pub const LOCATION: Color = Color::from_u32(0x007d_cfff);

/// A link in a text. It is underlined as well.
pub const LINK: Color = Color::from_u32(0x0086_c8ff);
/// Code inside a text.
pub const CODE: Color = Color::from_u32(0x00b8_db87);

// Code in its colors. They are only for 24-bit colors, so none is the same as another color here.
const SYNTAX_KEYWORD: Color = Color::from_u32(0x00c9_b0ff);
const SYNTAX_LITERAL: Color = Color::from_u32(0x00e8_c48c);
const SYNTAX_COMMENT: Color = Color::from_u32(0x00b4_bcd8);
const SYNTAX_TYPE: Color = Color::from_u32(0x008d_dcd3);
const SYNTAX_NAME: Color = Color::from_u32(0x009c_cbff);

/// The color of a part of the code. Few colors stay calm, so some kinds share one.
pub fn syntax(kind: Kind) -> Color {
    match kind {
        Kind::Keyword | Kind::Tag => SYNTAX_KEYWORD,
        Kind::String | Kind::Literal => SYNTAX_LITERAL,
        Kind::Comment => SYNTAX_COMMENT,
        Kind::Type | Kind::Attribute => SYNTAX_TYPE,
        Kind::Function | Kind::Property | Kind::Title => SYNTAX_NAME,
    }
}

/// Lines between boxes, and the part of a bar that is empty. Never for text.
pub const LINE: Color = Color::from_u32(0x0056_5f89);
pub const SCROLLBAR: Color = Color::from_u32(0x008f_a8e8);

/// What is below the pointer is mixed with this color, its background less than its text. It stays
/// close to the color that it had, and is no blue like the selection and the focus.
const POINTER: Color = Color::from_u32(0x00ff_ffff);
const POINTED_BACKGROUND: f32 = 0.1;
const POINTED_TEXT: f32 = 0.4;

/// The backgrounds of everything that looks like a button.
pub const BUTTONS: [Color; 7] = [
    ACCENT,
    NEEDS_YOU,
    FAILED,
    DONE,
    BUTTON,
    NEEDS_YOU_BUTTON,
    FAILED_BUTTON,
];

/// The highest number of a link.
pub const MAX_LINK: u32 = 0x00ff_ffff;

/// The style of the link with this number. Nothing uses the color of an underline, so it carries
/// the number to [`crate::links::LinkBackend`], which never shows it as a color.
pub fn link(number: u32) -> Style {
    let style = Style::new()
        .fg(LINK)
        .underline_color(Color::from_u32(number));
    style.add_modifier(Modifier::UNDERLINED)
}

/// Marks a text that does something else, with a number like that of a link.
pub fn mark(number: u32) -> Style {
    Style::new().underline_color(Color::from_u32(number))
}

/// The color of the text that names a picture for the terminal, see [`crate::graphics`]. Nobody
/// sees it, because the picture takes its place.
pub fn picture(number: u32) -> Color {
    Color::from_u32(number)
}

/// Marks a symbol that moves, as the color of an underline that nobody sees. No link has it.
pub const MOVING: Color = Color::Indexed(0);

/// A cell of something new, from invisible on the color behind it at 0 to complete at 1. What the
/// mouse has selected stays as it is.
pub fn appear(cell: &mut Cell, behind: Color, part: f32) {
    if cell.bg != SELECTION {
        cell.fg = between(behind, cell.fg, part);
        cell.bg = between(behind, cell.bg, part);
    }
}

/// A card of the board that has just arrived. The highlight is over at 1. Without shades, it is as
/// strong until then.
pub fn land(cell: &mut Cell, part: f32, has_shades: bool) {
    if has_shades {
        cell.bg = between(LIFTED, cell.bg, part);
    } else if part < 1.0 {
        (cell.fg, cell.bg) = (TEXT, LIFTED);
    }
}

/// The label NEEDS YOU, from still at 0 to the height of a flash at 1.
pub fn needs_you(strength: f32) -> Style {
    Style::new()
        .fg(between(NEEDS_YOU, FLASH_TEXT, strength))
        .bg(between(NEEDS_YOU_ROW, FLASH, strength))
}

fn between(from: Color, to: Color, part: f32) -> Color {
    let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (from, to) else {
        return from;
    };
    let mix = |from: u8, to: u8| {
        let (from, to) = (f32::from(from), f32::from(to));
        (from + (to - from) * part).round() as u8
    };
    Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
}

/// Makes a cell below the pointer a little brighter. Without shades it is underlined.
pub fn point(cell: &mut Cell, has_shades: bool) {
    if !has_shades {
        cell.modifier.insert(Modifier::UNDERLINED);
        return;
    }
    // Dark text is on a bright button.
    if cell.fg != INVERSE {
        cell.fg = between(cell.fg, POINTER, POINTED_TEXT);
    }
    cell.bg = between(cell.bg, POINTER, POINTED_BACKGROUND);
}

pub fn selection() -> Style {
    Style::new().fg(INVERSE).bg(SELECTION)
}

/// The number of the link that a cell with this color of the underline belongs to.
pub fn link_number(underline: Color) -> Option<u32> {
    match underline {
        Color::Rgb(high, middle, low) => Some(u32::from_be_bytes([0, high, middle, low])),
        _ => None,
    }
}

/// Which colors the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 24-bit colors.
    Full,
    /// The 16 colors of the terminal, on its own background.
    Basic,
    /// Only bold, reversed and the symbols.
    None,
}

impl Mode {
    /// Finds out what the terminal can do. `variable` reads the environment.
    pub fn detect(variable: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name| variable(name).unwrap_or_default();
        let term = value("TERM");
        if !value("NO_COLOR").is_empty() {
            Self::None
        } else if ["truecolor", "24bit"].contains(&value("COLORTERM").as_str())
            || ["kitty", "ghostty"].iter().any(|name| term.contains(name))
        {
            Self::Full
        } else {
            Self::Basic
        }
    }

    /// Replaces the colors of a finished frame by what the terminal can show.
    pub fn apply(self, buffer: &mut Buffer) {
        if self == Self::Full {
            return;
        }
        for cell in &mut buffer.content {
            let is_button = BUTTONS.contains(&cell.bg);
            if [CURSOR, CURSOR_WORD, SELECTED_TEXT, LIFTED].contains(&cell.bg)
                || (self == Self::None && is_button)
            {
                cell.modifier.insert(Modifier::REVERSED);
            }
            // Different from the current line of a review, which is reversed, too.
            if self == Self::None && cell.bg == SELECTION {
                cell.modifier
                    .insert(Modifier::REVERSED | Modifier::UNDERLINED);
            }
            // A color does not say it here.
            if self == Self::None && cell.bg == FAILED_BUTTON {
                cell.modifier.insert(Modifier::UNDERLINED);
            }
            // The edge of a bubble. It would be stronger than the text.
            if self == Self::None
                && [USER_MESSAGE, PLANNER_MESSAGE, AGENT_MESSAGE].contains(&cell.fg)
            {
                cell.modifier.insert(Modifier::DIM);
            }
            // Without this, only the signs at the start would show what changed in a line.
            if [ADDED_WORD, REMOVED_WORD, CURSOR_WORD].contains(&cell.bg)
                || (self == Self::None && cell.fg == CODE)
            {
                cell.modifier.insert(Modifier::BOLD);
            }
            (cell.fg, cell.bg) = match self {
                Self::Basic => basic(cell.fg, cell.bg),
                _ => (Color::Reset, Color::Reset),
            };
        }
    }
}

/// The closest of the 16 colors. Only buttons keep a background, because the shades of the panes
/// do not exist there.
fn basic(text: Color, background: Color) -> (Color, Color) {
    match background {
        SELECTION => return (Color::Black, Color::Magenta),
        ACCENT => return (Color::Black, Color::Cyan),
        NEEDS_YOU => return (Color::Black, Color::Yellow),
        FAILED => return (Color::Black, Color::Red),
        DONE => return (Color::Black, Color::Green),
        NEEDS_YOU_BUTTON => return (Color::Black, Color::Gray),
        FAILED_BUTTON => return (Color::White, Color::Red),
        BUTTON if text == KEY => return (Color::Cyan, Color::DarkGray),
        BUTTON => return (Color::White, Color::DarkGray),
        ADDED_LINE | ADDED_WORD => return (Color::Green, Color::Reset),
        REMOVED_LINE | REMOVED_WORD => return (Color::Red, Color::Reset),
        _ => {}
    }
    let text = match text {
        ACCENT | KEY | WORKING | NUMBER | LOCATION | TITLE_FOCUSED | SCROLLBAR | LINK => {
            Color::Cyan
        }
        USER | USER_MESSAGE | DONE | CODE => Color::Green,
        PLANNER | PLANNER_MESSAGE | PLACE => Color::Magenta,
        AGENT | AGENT_MESSAGE => Color::Blue,
        NEEDS_YOU | WARNING => Color::Yellow,
        FAILED | FAILED_BUTTON => Color::Red,
        BUTTON | SECONDARY | QUIET | WAITING | LINE | TITLE => Color::DarkGray,
        _ => Color::Reset,
    };
    (text, Color::Reset)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_environment_decides_about_the_colors() {
        let detect = |variables: &[(&str, &str)]| {
            let find = |name: &str| variables.iter().find(|(key, _)| *key == name);
            Mode::detect(|name| find(name).map(|(_, value)| (*value).to_owned()))
        };
        for (variables, mode) in [
            (vec![("COLORTERM", "truecolor")], Mode::Full),
            (vec![("COLORTERM", "24bit"), ("TERM", "xterm")], Mode::Full),
            (vec![("TERM", "xterm-kitty")], Mode::Full),
            (vec![("TERM", "xterm-ghostty")], Mode::Full),
            (vec![("TERM", "xterm-256color")], Mode::Basic),
            (vec![("COLORTERM", "yes")], Mode::Basic),
            (vec![], Mode::Basic),
            (vec![("NO_COLOR", "1"), ("TERM", "xterm-kitty")], Mode::None),
            // An empty value does not count, see https://no-color.org.
            (vec![("NO_COLOR", ""), ("TERM", "xterm-kitty")], Mode::Full),
        ] {
            assert_eq!(detect(&variables), mode, "{variables:?}");
        }
    }

    /// The color that the terminal uses by itself.
    pub const DEFAULT: Color = Color::Reset;

    /// Whether it is a 24-bit color.
    pub fn is_exact(color: Color) -> bool {
        matches!(color, Color::Rgb(..))
    }

    /// The contrast of the Web Content Accessibility Guidelines, from 1 to 21.
    pub fn contrast(one: Color, other: Color) -> f64 {
        let luminance = |color| {
            let Color::Rgb(red, green, blue) = color else {
                panic!("{color:?} is not a 24-bit color");
            };
            let part = |value: u8| {
                let value = f64::from(value) / 255.0;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue)
        };
        let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
        one.max(other) / one.min(other)
    }

    #[test]
    fn text_is_readable_on_its_background() {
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
            &[TEXT, SECONDARY, QUIET, HEADING, KEY, PLANNER, LOCATION],
        );
        add(&[SELECTED, CARD, CURSOR], &states);
        add(&[SELECTED, CARD], &[TEXT, SECONDARY]);
        add(&[SELECTED], &[KEY]);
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
        add(&[NEXT_BAND], &[NEXT]);
        add(&[WORKING_BAND], &[WORKING]);
        add(&[NEEDS_YOU_BAND], &[NEEDS_YOU]);
        add(&[DONE_BAND], &[DONE]);
        add(&[CURSOR], &[TEXT, SECONDARY, HEADING, LOCATION]);
        add(&[TITLE, TITLE_FOCUSED], &[TEXT]);
        add(&[SECTION], &[TEXT, HEADING]);
        add(
            &[INPUT],
            &[TEXT, SECONDARY, HEADING, KEY, NEEDS_YOU, WORKING, FAILED],
        );
        add(&[NEEDS_YOU_ROW], &[TEXT, NEEDS_YOU]);
        add(
            &[NEEDS_YOU_ROW, FAILED_ROW, DONE_ROW],
            &[TEXT, SECONDARY, FAILED, WARNING],
        );
        add(&[NEEDS_YOU_BUTTON, FAILED_BUTTON], &[TEXT]);
        let formatted = [SECONDARY, HEADING, LINK, CODE];
        add(&panes, &formatted);
        add(&[USER_MESSAGE, PLANNER_MESSAGE, AGENT_MESSAGE], &formatted);
        add(&[USER_MESSAGE], &[TEXT, USER]);
        add(&[PLANNER_MESSAGE], &[TEXT, PLANNER, WARNING]);
        add(&[AGENT_MESSAGE], &[TEXT, AGENT]);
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
        add(&[USER_MESSAGE, PLANNER_MESSAGE, AGENT_MESSAGE], &code);
        add(&[RAISED, CURSOR, CURSOR_WORD, SELECTED], &code);
        add(&[RAISED, SELECTED], &[HEADING, LINK, CODE, DONE, KEY]);
        add(&[ADDED_LINE, REMOVED_LINE], &code);
        add(&[ADDED_WORD, REMOVED_WORD], &code);
        add(&[BUTTON], &[TEXT, KEY]);
        add(&[ACCENT, NEEDS_YOU, FAILED, DONE], &[INVERSE]);
        pairs.extend((0..=100).map(|percent| {
            let style = needs_you(percent as f32 / 100.0);
            (style.fg.unwrap(), style.bg.unwrap())
        }));
        for (text, background) in pairs {
            let contrast = contrast(text, background);
            assert!(contrast >= 4.5, "{text} on {background}: {contrast:.2}");
        }
    }

    #[test]
    fn no_other_file_mentions_a_concrete_color() {
        fn check(directory: &Path, count: &mut usize) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    check(&path, count);
                } else if !path.ends_with("theme.rs") {
                    *count += 1;
                    let text = std::fs::read_to_string(&path).unwrap();
                    let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan"];
                    let names = names.iter().chain(&["gray", "white"]);
                    let methods = names.flat_map(|name| {
                        ["", "on_", "light_", "dark_"].map(|kind| format!(".{kind}{name}()"))
                    });
                    for word in methods.chain(["Color::".into()]) {
                        assert!(!text.contains(&word), "{word} in {}", path.display());
                    }
                }
            }
        }
        let mut count = 0;
        check(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut count,
        );
        assert!(count > 10, "the files were not found");
    }
}
