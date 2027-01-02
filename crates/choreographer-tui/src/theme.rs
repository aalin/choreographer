//! All colors, named by what they mean. No other file mentions a concrete color, except for
//! those in `theme/`.
//!
//! Everything is drawn with names. [`Mode::apply`] then gives the finished frame the colors of the
//! theme, or those that a terminal with fewer colors can show. What mixes two colors needs them
//! earlier, so [`between`] looks them up in the theme that [`draw_with`] has set. The number of a
//! link, which is the color of an underline, and that of a picture are never looked up.

pub mod old;
mod palette;
mod readable;

use choreographer_client::themes::{self, Palette};
use choreographer_syntax::{Group, Kind};
use ratatui::buffer::{Buffer, Cell};
pub use ratatui::style::Color;
use ratatui::style::{Modifier, Style};
use std::cell::RefCell;
use std::ops::Deref;
use std::sync::{Arc, LazyLock};

/// Defines the meanings with their colors in the default theme. A constant is only the name of a
/// color: its number stands in the frame until [`Mode::apply`] looks it up in the theme. The
/// compiler finds a theme that lacks one.
macro_rules! meanings {
    ($($(#[$doc:meta])* $visible:vis const $name:ident = $default:literal;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Number { $($name),* }

        $($(#[$doc])* $visible const $name: Color = Color::Indexed(Number::$name as u8);)*

        /// The color of every meaning.
        #[allow(non_snake_case)]
        struct Colors { $($name: Color),* }

        impl Colors {
            const DEFAULT: Self = Self { $($name: Color::from_u32($default)),* };

            /// In the order of their numbers.
            fn list(&self) -> Vec<Color> {
                vec![$(self.$name),*]
            }
        }
    };
}

meanings! {
    /// Behind and between the panes.
    pub const BACKGROUND = 0x000e_0f18;
    /// The first line of the screen.
    pub const HEADER = 0x001d_1f30;
    pub const PANE = 0x0017_1825;
    pub const PANE_FOCUSED = 0x001d_1f30;
    /// The first line of a pane.
    pub const TITLE = 0x0026_2940;
    pub const TITLE_FOCUSED = 0x002a_7093;
    /// The headings between the tasks, such as milestones.
    pub const SECTION = 0x002e_2a4c;
    /// The selected row of a list, and the selected box.
    pub const SELECTED = 0x0020_3a52;
    /// The current line of a review.
    pub const CURSOR = 0x0020_3b53;
    /// A box of the graph.
    pub const CARD = 0x0011_121c;
    /// A card of the board, on [`PANE`].
    pub const RAISED = 0x0023_253a;
    /// A card of the board that the mouse holds.
    pub const LIFTED = 0x003b_4066;
    /// The bands with the titles of the columns of the board.
    pub const ON_HOLD_BAND = 0x002b_2e48;
    pub const NEXT_BAND = 0x003b_3062;
    pub const WORKING_BAND = 0x001c_4a64;
    pub const NEEDS_YOU_BAND = 0x0055_371f;
    pub const DONE_BAND = 0x0026_4531;
    /// The label of the milestone of a card of the board, on [`RAISED`] and [`SELECTED`].
    pub const MILESTONE_BAND = 0x0043_3870;
    /// Where the user writes. A text box that waits is [`RAISED`].
    pub const INPUT = 0x002c_3050;
    /// Selected text in it.
    pub const SELECTED_TEXT = 0x002f_6485;
    /// What the mouse has selected in any other text. It is light, so that it differs from every other
    /// background. The text on it is [`INVERSE`].
    pub const SELECTION = 0x00c0_dcf2;
    /// A button that does something.
    pub const BUTTON = 0x0027_506c;
    /// A tab that is not open. It is quieter than a button and has another tone.
    pub const TAB = 0x0038_3a60;
    /// The rows about what needs the user.
    pub const NEEDS_YOU_ROW = 0x0043_2e20;
    /// The row that says that the whole project is paused or stopped.
    pub const WARNING_ROW = 0x0038_341f;
    /// The label of these rows and its text at the height of a flash.
    const FLASH = 0x00a0_541c;
    const FLASH_TEXT = 0x00ff_eede;
    /// The place for a decision about something that failed, and what is said after a decision.
    pub const FAILED_ROW = 0x0043_2637;
    pub const DONE_ROW = 0x001f_382e;
    /// A decision that is not open.
    pub const NEEDS_YOU_BUTTON = 0x007a_4c22;
    /// The same for a failure, and an answer that throws something away.
    pub const FAILED_BUTTON = 0x0080_3547;
    /// The bubbles of the conversation. Their lower edges are drawn in the same colors.
    pub const USER_MESSAGE = 0x0013_3f3c;
    pub const PLANNER_MESSAGE = 0x0020_364a;
    pub const AGENT_MESSAGE = 0x0043_2742;
    pub const ARCHITECT_MESSAGE = 0x0027_2917;
    pub const ADDED_LINE = 0x0029_3538;
    pub const REMOVED_LINE = 0x0038_2c3b;
    /// Words that changed, in a line that stayed similar.
    pub const ADDED_WORD = 0x0038_5349;
    pub const REMOVED_WORD = 0x005c_3d4a;
    /// Such words in the current line, on [`CURSOR`].
    pub const CURSOR_WORD = 0x002b_4f6b;

    pub const TEXT = 0x00ee_f0ff;
    /// Hints and details that matter less than the text next to them.
    pub const SECONDARY = 0x009a_a0c4;
    /// What is only read when it is looked for, such as events and calls of tools.
    pub const QUIET = 0x0088_8eb5;
    /// Text on a strong color, such as [`ACCENT`].
    pub const INVERSE = 0x0017_1825;
    pub const HEADING = 0x00ff_e0ac;
    /// What is current, and the focus. Buttons are a darker shade of it.
    pub const ACCENT = 0x005b_c0eb;
    /// The name of a key.
    pub const KEY = 0x009b_dcf8;

    pub const USER = 0x004f_d6be;
    pub const PLANNER = 0x005b_c0eb;
    /// An agent of the user that is connected from outside.
    pub const AGENT = 0x00ff_a3d6;
    /// Gives advice to the planner and to the agents of ideas.
    pub const ARCHITECT = 0x00d3_cf62;

    pub const WORKING = 0x005b_c0eb;
    pub const NEEDS_YOU = 0x00f5_a65b;
    pub const NEXT = 0x00c9_b0ff;
    pub const DONE = 0x007e_d98b;
    pub const FAILED = 0x00ff_8b8b;
    pub const WAITING = 0x00b9_bedb;
    /// The number of a task, in front of its title.
    pub const NUMBER = 0x0084_dfd6;
    /// The place of a task that starts soon, and what is behind it.
    pub const PLACE = 0x00e6_dcff;
    pub const PLACE_BAND = 0x0055_458a;
    /// Something that gets scarce or is not as usual, but needs no decision.
    pub const WARNING = 0x00e6_c27a;

    /// The place in the code that lines of a review belong to.
    pub const LOCATION = 0x008a_dcf0;

    /// A link in a text. It is underlined as well.
    pub const LINK = 0x005b_c0eb;
    /// Code inside a text.
    pub const CODE = 0x00b5_e3ae;

    /// The kinds of tokens. They have the same colors in all charts.
    pub const NEW_CONTEXT = 0x0039_87e5;
    pub const OUTPUT = 0x00c9_8500;
    pub const CACHED = 0x008a_63d2;
    /// Money, instead of tokens.
    pub const COST = 0x0019_9e70;
    // See [`KINDS`].
    const KIND_WORK = 0x001f_a3a8;
    const KIND_CONFLICTS = 0x00e0_503c;
    const KIND_CHECKS = 0x008a_63d2;
    const KIND_CHANGES = 0x003f_9e3f;
    const KIND_PLANNING = 0x00d5_5181;
    const KIND_ARCHITECT = 0x0039_87e5;
    const KIND_REVIEW = 0x008f_9a1c;
    // See [`TILES`].
    const TILE_1 = 0x0039_87e5;
    const TILE_2 = 0x00d9_5926;
    const TILE_3 = 0x0019_9e70;
    const TILE_4 = 0x00d5_5181;
    const TILE_5 = 0x00c9_8500;
    const TILE_6 = 0x0090_85e9;
    const TILE_7 = 0x002f_a8b8;
    const TILE_8 = 0x00e6_6767;
    const BEHIND_1 = 0x001e_3a63;
    const BEHIND_2 = 0x0056_2a16;
    const BEHIND_3 = 0x0013_432f;
    const BEHIND_4 = 0x0056_2339;
    const BEHIND_5 = 0x004a_3508;
    const BEHIND_6 = 0x0037_2f66;
    const BEHIND_7 = 0x0010_424b;
    const BEHIND_8 = 0x0057_2628;

    // Code in its colors. They are only for 24-bit colors.
    const SYNTAX_KEYWORD = 0x00d3_b5ff;
    const SYNTAX_LITERAL = 0x00ff_c79a;
    const SYNTAX_COMMENT = 0x00b5_bde2;
    const SYNTAX_TYPE = 0x008a_dcf0;
    const SYNTAX_NAME = 0x00aa_c4ff;

    /// Lines between boxes, and the part of a bar that is empty. Never for text.
    pub const LINE = 0x0056_5b7d;
    pub const SCROLLBAR = 0x0086_a9cc;

    /// What is below the pointer is mixed with this color, its background less than its text. It stays
    /// close to the color that it had, and is no blue like the selection and the focus. A light theme
    /// has a dark one.
    const POINTER = 0x00ff_ffff;
}

/// Somebody wants it to wait, so it is quieter than [`WAITING`].
pub const ON_HOLD: Color = SECONDARY;

pub const ADDED: Color = DONE;
pub const CHANGED: Color = WARNING;
pub const REMOVED: Color = FAILED;

/// The kinds of work in the charts, in the order of `UsageKind::ALL` of the core. Colors next to each other
/// can be told apart by people who see fewer colors, and each has a filling of its own, too.
pub const KINDS: [Color; 8] = [
    KIND_WORK,
    KIND_CONFLICTS,
    KIND_CHECKS,
    KIND_CHANGES,
    KIND_PLANNING,
    KIND_ARCHITECT,
    KIND_REVIEW,
    QUIET,
];
/// A rectangle of the map: its edge, and what is behind its text.
pub const TILES: [(Color, Color); 8] = [
    (TILE_1, BEHIND_1),
    (TILE_2, BEHIND_2),
    (TILE_3, BEHIND_3),
    (TILE_4, BEHIND_4),
    (TILE_5, BEHIND_5),
    (TILE_6, BEHIND_6),
    (TILE_7, BEHIND_7),
    (TILE_8, BEHIND_8),
];

/// The color of a part of the code.
pub fn syntax(kind: Kind) -> Color {
    match kind.group() {
        Group::Keyword => SYNTAX_KEYWORD,
        Group::Literal => SYNTAX_LITERAL,
        Group::Comment => SYNTAX_COMMENT,
        Group::Type => SYNTAX_TYPE,
        Group::Name => SYNTAX_NAME,
    }
}

/// How much [`POINTER`] is mixed into what is below the pointer.
const POINTED_BACKGROUND: f32 = 0.1;
const POINTED_TEXT: f32 = 0.4;

/// A palette that the user can choose, with the colors that are mixed from it.
#[derive(Debug)]
pub struct Theme {
    palette: Palette,
    /// By the numbers of the meanings.
    colors: Vec<Color>,
}

impl Deref for Theme {
    type Target = Palette;

    fn deref(&self) -> &Palette {
        &self.palette
    }
}

static BUILT_IN: LazyLock<Vec<Arc<Theme>>> = LazyLock::new(|| {
    let mut all: Vec<_> = themes::built_in().iter().cloned().map(Theme::new).collect();
    all[0].colors = Colors::DEFAULT.list();
    all.into_iter().map(Arc::new).collect()
});

/// The themes that everybody has. The first one is the default.
pub fn built_in() -> &'static [Arc<Theme>] {
    &BUILT_IN
}

impl Theme {
    pub fn new(palette: Palette) -> Self {
        let colors = palette::colors(&palette);
        Self { palette, colors }
    }

    /// The color that a name stands for. Everything else is a color already.
    pub fn color(&self, color: Color) -> Color {
        match color {
            Color::Indexed(number) => self.colors[usize::from(number)],
            _ => color,
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<Theme>>> = const { RefCell::new(None) };
}

/// Sets the theme for the frame that is drawn next on this thread.
pub fn draw_with(theme: Arc<Theme>) {
    CURRENT.set(Some(theme));
}

fn current() -> Arc<Theme> {
    CURRENT.with_borrow(|theme| theme.as_ref().unwrap_or(&built_in()[0]).clone())
}

/// The backgrounds of everything that looks like a button, of the open one of several tabs, and
/// of strong titles. The other tabs have [`TAB`].
pub const BUTTONS: [Color; 9] = [
    ACCENT,
    ARCHITECT,
    NEEDS_YOU,
    FAILED,
    DONE,
    WARNING,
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

/// The color that a meaning has in the theme that is shown, for pictures.
pub fn rgb(color: Color) -> [u8; 3] {
    match current().color(color) {
        Color::Rgb(red, green, blue) => [red, green, blue],
        // All colors of themes are exact.
        _ => [0x80; 3],
    }
}

/// The color of the text that names a picture for the terminal, see [`crate::graphics`]. Nobody
/// sees it, because the picture takes its place.
pub fn picture(number: u32) -> Color {
    Color::from_u32(number)
}

/// Marks a symbol that moves, as the color of an underline that nobody sees. No link has it.
pub const MOVING: Color = Color::Indexed(0);

/// Marks a time that counts up in the same way, with a place in the list of [`crate::elapsed`].
pub fn counting(place: u8) -> Style {
    Style::new().underline_color(Color::Indexed(place.saturating_add(1)))
}

/// The place that [`counting`] gave this mark, if it is one.
pub fn counted(mark: Color) -> Option<usize> {
    match mark {
        Color::Indexed(number @ 1..) => Some(usize::from(number) - 1),
        _ => None,
    }
}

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

/// Mixes two colors of the current theme. Without a mixture, the name stays.
fn between(from: Color, to: Color, part: f32) -> Color {
    if part <= 0.0 {
        return from;
    }
    if part >= 1.0 {
        return to;
    }
    let theme = current();
    mix(theme.color(from), theme.color(to), part)
}

fn mix(from: Color, to: Color, part: f32) -> Color {
    match (number(from), number(to)) {
        (Some(from), Some(to)) => Color::from_u32(themes::mix(from, to, part)),
        _ => from,
    }
}

/// The contrast that a text keeps when its pane is dimmed. It is lower than [`readable::ENOUGH`],
/// because otherwise quiet and colored texts could not be dimmed at all.
pub const DIMMED_CONTRAST: f64 = readable::VISIBLE;

/// The colors of a text and its background in a pane that is dimmed, from unchanged at 0 to
/// invisible at 1. A text stops where it would be hard to read. What the mouse has selected stays as
/// it is, and so does [`INVERSE`], where the strong color behind it stops instead.
pub fn dim(text: Color, background: Color, part: f32) -> (Color, Color) {
    /// How much less is tried at once.
    const LESS: f32 = 0.02;

    let theme = current();
    let (full_text, full_background) = (theme.color(text), theme.color(background));
    let is_exact = number(full_text).is_some() && number(full_background).is_some();
    if part <= 0.0 || background == SELECTION || !is_exact {
        return (text, background);
    }
    let mixed = |color, part| mix(color, theme.color(BACKGROUND), part);
    let contrast = |text_part, part| {
        readable::contrast(mixed(full_text, text_part), mixed(full_background, part))
    };
    let mut text_part = if text == INVERSE { 0.0 } else { part };
    let mut part = part;
    // A shape or a line can be weaker from the start.
    if contrast(0.0, 0.0) >= DIMMED_CONTRAST {
        while contrast(text_part, part) < DIMMED_CONTRAST && text_part + part > 0.0 {
            if text_part > 0.0 {
                text_part = (text_part - LESS).max(0.0);
            } else {
                part = (part - LESS).max(0.0);
            }
        }
    }
    let text = match text_part > 0.0 {
        true => mixed(full_text, text_part),
        false => text,
    };
    (text, mixed(full_background, part))
}

/// The number of a 24-bit color.
fn number(color: Color) -> Option<u32> {
    match color {
        Color::Rgb(red, green, blue) => Some(u32::from_be_bytes([0, red, green, blue])),
        _ => None,
    }
}

/// Makes a cell below the pointer a little brighter, or darker in a light theme. Without
/// shades it is underlined, or reversed if it is a tab, whose name is underlined already.
pub fn point(cell: &mut Cell, has_shades: bool) {
    if !has_shades {
        cell.modifier.insert(match cell.bg {
            TAB => Modifier::REVERSED,
            _ => Modifier::UNDERLINED,
        });
        return;
    }
    // It is on a strong color, from which it must not get closer.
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
    number(underline)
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

    /// Replaces the names of the colors in a finished frame by what the terminal can show.
    pub fn apply(self, buffer: &mut Buffer) {
        if self == Self::Full {
            let theme = current();
            for cell in &mut buffer.content {
                (cell.fg, cell.bg) = (theme.color(cell.fg), theme.color(cell.bg));
            }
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
        NEEDS_YOU | WARNING => return (Color::Black, Color::Yellow),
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
    if let Some(index) = KINDS[..6].iter().position(|kind| *kind == text) {
        return (
            [
                Color::Cyan,
                Color::Red,
                Color::Blue,
                Color::Green,
                Color::Magenta,
                Color::Yellow,
            ][index],
            Color::Reset,
        );
    }
    if let Some(index) = TILES.iter().position(|(edge, _)| *edge == text) {
        let colors = [Color::Blue, Color::Red, Color::Green, Color::Magenta];
        return (colors[index % colors.len()], Color::Reset);
    }
    let text = match text {
        NEW_CONTEXT => Color::Blue,
        OUTPUT => Color::Yellow,
        CACHED => Color::Magenta,
        COST => Color::Green,
        ACCENT | KEY | WORKING | NUMBER | LOCATION | TITLE_FOCUSED | SCROLLBAR | LINK => {
            Color::Cyan
        }
        USER | USER_MESSAGE | DONE | CODE => Color::Green,
        PLANNER | NEXT | PLANNER_MESSAGE | PLACE => Color::Magenta,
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
    pub use super::readable::contrast;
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

    #[test]
    fn text_is_readable_on_its_background() {
        for theme in built_in() {
            draw_with(theme.clone());
            let label = (0..=100).map(|percent| {
                let style = needs_you(percent as f32 / 100.0);
                (style.fg.unwrap(), style.bg.unwrap())
            });
            for (shape, background) in readable::shapes() {
                let contrast = contrast(theme.color(shape), theme.color(background));
                let name = &theme.name;
                assert!(
                    contrast >= readable::VISIBLE,
                    "{name}: {shape} on {background} has {contrast:.2}"
                );
            }
            for (text, background) in readable::pairs().into_iter().chain(label) {
                let contrast = contrast(theme.color(text), theme.color(background));
                let name = &theme.name;
                assert!(
                    contrast >= readable::ENOUGH,
                    "{name}: {text} on {background} has {contrast:.2}"
                );
            }
        }
    }

    #[test]
    fn text_is_readable_in_a_dimmed_pane() {
        use crate::app::focus_mode::{INACTIVE, UNDER_MOUSE};
        for theme in built_in() {
            draw_with(theme.clone());
            for (text, background) in readable::pairs() {
                for part in [UNDER_MOUSE, INACTIVE] {
                    let (dimmed, behind) = dim(text, background, part);
                    let contrast = contrast(theme.color(dimmed), theme.color(behind));
                    let name = &theme.name;
                    assert!(
                        contrast >= DIMMED_CONTRAST,
                        "{name}: {text} on {background} has {contrast:.2} at {part}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_tab_has_another_tone_than_what_is_near_it() {
        for theme in built_in() {
            let parts = |name| match theme.color(name) {
                Color::Rgb(red, green, blue) => [red, green, blue].map(i32::from),
                color => panic!("{color:?}"),
            };
            for other in [BUTTON, TITLE, TITLE_FOCUSED, PANE, PANE_FOCUSED] {
                let pairs = parts(TAB).into_iter().zip(parts(other));
                let away: i32 = pairs.map(|(one, other)| (one - other).abs()).sum();
                assert!(away >= 20, "{}: {away} from {other}", theme.name);
            }
        }
    }

    #[test]
    fn no_other_file_mentions_a_concrete_color() {
        fn check(directory: &Path, count: &mut usize) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.ends_with("src/theme") {
                    continue;
                }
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
