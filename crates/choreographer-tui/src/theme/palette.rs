//! How the few colors of a palette become the color of every meaning.

use super::{Color, Colors, link_number, mix, readable};

/// The colors that a palette is known for, as they are published. [`Palette::colors`] mixes the
/// others from them.
#[derive(Clone)]
pub struct Palette {
    pub id: &'static str,
    pub name: &'static str,
    pub is_light: bool,
    /// Between the panes, and what is a little closer to it than a pane.
    pub back: u32,
    pub card: u32,
    pub pane: u32,
    /// What stands out of a pane, such as a card of the board.
    pub raised: u32,
    pub line: u32,
    pub text: u32,
    pub secondary: u32,
    pub quiet: u32,
    pub red: u32,
    pub orange: u32,
    pub yellow: u32,
    pub green: u32,
    pub teal: u32,
    pub sky: u32,
    /// The most common one: the focus, the selection and buttons.
    pub blue: u32,
    pub purple: u32,
    pub pink: u32,
}

const BLACK: Color = Color::from_u32(0);
const WHITE: Color = Color::from_u32(0x00ff_ffff);

/// The names of the colors for a theme of the user's own.
pub const NAMES: [&str; 17] = [
    "back",
    "card",
    "pane",
    "raised",
    "line",
    "text",
    "secondary",
    "quiet",
    "red",
    "orange",
    "yellow",
    "green",
    "teal",
    "sky",
    "blue",
    "purple",
    "pink",
];

impl Palette {
    /// The palette that is closest to the default theme, for themes that are based on it.
    pub fn of_default() -> Self {
        let default = Colors::DEFAULT;
        let number = |color| link_number(color).expect("the default has 24-bit colors");
        Self {
            id: "choreographer",
            name: "Choreographer",
            is_light: false,
            back: number(default.BACKGROUND),
            card: number(default.CARD),
            pane: number(default.PANE),
            raised: number(default.RAISED),
            line: number(default.LINE),
            text: number(default.TEXT),
            secondary: number(default.SECONDARY),
            quiet: number(default.QUIET),
            red: number(default.FAILED),
            orange: number(default.NEEDS_YOU),
            yellow: number(default.WARNING),
            green: number(default.DONE),
            teal: number(default.USER),
            sky: number(default.WORKING),
            blue: number(default.ACCENT),
            purple: number(default.PLANNER),
            pink: number(default.AGENT),
        }
    }

    /// The color with one of the [`NAMES`].
    pub fn color_mut(&mut self, name: &str) -> Option<&mut u32> {
        Some(match name {
            "back" => &mut self.back,
            "card" => &mut self.card,
            "pane" => &mut self.pane,
            "raised" => &mut self.raised,
            "line" => &mut self.line,
            "text" => &mut self.text,
            "secondary" => &mut self.secondary,
            "quiet" => &mut self.quiet,
            "red" => &mut self.red,
            "orange" => &mut self.orange,
            "yellow" => &mut self.yellow,
            "green" => &mut self.green,
            "teal" => &mut self.teal,
            "sky" => &mut self.sky,
            "blue" => &mut self.blue,
            "purple" => &mut self.purple,
            "pink" => &mut self.pink,
            _ => return None,
        })
    }

    /// The colors by the numbers of their meanings. Texts that would be too weak on one of their
    /// backgrounds are a little stronger than in the palette.
    pub fn colors(&self) -> Vec<Color> {
        // The end of the scale where the text is, and the other one.
        let (strong, weak) = match self.is_light {
            true => (BLACK, WHITE),
            false => (WHITE, BLACK),
        };
        // How much of the weak end a background gets.
        let calm = if self.is_light { 0.35 } else { 0.5 };
        let pane = Color::from_u32(self.pane);
        let raised = Color::from_u32(self.raised);
        let line = Color::from_u32(self.line);
        let text = Color::from_u32(self.text);
        let secondary = Color::from_u32(self.secondary);
        let quiet = Color::from_u32(self.quiet);
        let [red, orange, yellow, green] =
            [self.red, self.orange, self.yellow, self.green].map(Color::from_u32);
        let [teal, sky, blue, purple, pink] =
            [self.teal, self.sky, self.blue, self.purple, self.pink].map(Color::from_u32);
        // A background with a color. It keeps about the brightness of the pane, because all
        // texts have to be readable on it.
        let tint = |color, part| mix(pane, mix(color, weak, calm), part);
        // The selection has to stand out in a dark theme, too.
        let marked = |part: f32| tint(blue, if self.is_light { part } else { part * 1.4 });
        let mut colors = Colors {
            BACKGROUND: Color::from_u32(self.back),
            HEADER: mix(pane, raised, 0.3),
            PANE: pane,
            PANE_FOCUSED: marked(0.1),
            TITLE: raised,
            TITLE_FOCUSED: tint(blue, 0.6),
            SECTION: tint(purple, 0.24),
            SELECTED: marked(0.32),
            CURSOR: marked(0.33),
            CARD: Color::from_u32(self.card),
            RAISED: raised,
            LIFTED: mix(raised, blue, 0.18),
            ON_HOLD_BAND: tint(secondary, 0.22),
            NEXT_BAND: tint(purple, 0.35),
            WORKING_BAND: tint(sky, 0.35),
            NEEDS_YOU_BAND: tint(orange, 0.35),
            DONE_BAND: tint(green, 0.35),
            INPUT: mix(raised, blue, 0.08),
            SELECTED_TEXT: tint(blue, 0.55),
            SELECTION: mix(text, blue, 0.35),
            BUTTON: marked(0.45),
            TAB: match self.is_light {
                true => mix(pane, teal, 0.22),
                false => mix(mix(pane, BLACK, 0.2), teal, 0.3),
            },
            NEEDS_YOU_ROW: tint(orange, 0.22),
            FLASH: tint(orange, 0.7),
            FLASH_TEXT: mix(text, strong, 0.8),
            FAILED_ROW: tint(red, 0.26),
            DONE_ROW: tint(green, 0.22),
            NEEDS_YOU_BUTTON: tint(orange, 0.55),
            FAILED_BUTTON: tint(red, 0.6),
            USER_MESSAGE: tint(teal, 0.3),
            PLANNER_MESSAGE: tint(purple, 0.28),
            AGENT_MESSAGE: tint(pink, 0.3),
            ADDED_LINE: tint(green, 0.24),
            REMOVED_LINE: tint(red, 0.26),
            ADDED_WORD: tint(green, 0.42),
            REMOVED_WORD: tint(red, 0.45),
            CURSOR_WORD: marked(0.46),
            TEXT: text,
            SECONDARY: secondary,
            QUIET: quiet,
            INVERSE: match self.is_light {
                true => pane,
                false => Color::from_u32(self.card),
            },
            HEADING: yellow,
            ACCENT: blue,
            KEY: mix(blue, sky, 0.5),
            USER: teal,
            PLANNER: purple,
            AGENT: pink,
            WORKING: sky,
            NEEDS_YOU: orange,
            NEXT: purple,
            DONE: green,
            FAILED: red,
            WAITING: mix(blue, secondary, 0.5),
            NUMBER: teal,
            PLACE: mix(purple, text, 0.5),
            PLACE_BAND: tint(purple, 0.55),
            WARNING: yellow,
            LOCATION: sky,
            LINK: mix(blue, sky, 0.4),
            CODE: mix(green, yellow, 0.25),
            NEW_CONTEXT: blue,
            OUTPUT: yellow,
            CACHED: purple,
            COST: green,
            KIND_WORK: teal,
            KIND_PLANNING: pink,
            KIND_REVIEW: yellow,
            TILE_1: blue,
            TILE_2: orange,
            TILE_3: green,
            TILE_4: pink,
            TILE_5: yellow,
            TILE_6: purple,
            TILE_7: teal,
            TILE_8: red,
            BEHIND_1: tint(blue, 0.3),
            BEHIND_2: tint(orange, 0.3),
            BEHIND_3: tint(green, 0.3),
            BEHIND_4: tint(pink, 0.3),
            BEHIND_5: tint(yellow, 0.3),
            BEHIND_6: tint(purple, 0.3),
            BEHIND_7: tint(teal, 0.3),
            BEHIND_8: tint(red, 0.3),
            SYNTAX_KEYWORD: purple,
            SYNTAX_LITERAL: mix(yellow, orange, 0.3),
            SYNTAX_COMMENT: secondary,
            SYNTAX_TYPE: teal,
            SYNTAX_NAME: blue,
            LINE: line,
            SCROLLBAR: mix(line, blue, 0.5),
            POINTER: strong,
        }
        .list();
        readable::improve(&mut colors, strong);
        colors
    }
}
