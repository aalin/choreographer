//! How the few colors of a palette become the color of every meaning.

use super::{Color, Colors, mix, readable};
use choreographer_client::themes::Palette;

const BLACK: Color = Color::from_u32(0);
const WHITE: Color = Color::from_u32(0x00ff_ffff);

/// The colors by the numbers of their meanings. Texts that would be too weak on one of their
/// backgrounds are a little stronger than in the palette.
pub fn colors(palette: &Palette) -> Vec<Color> {
    // The end of the scale where the text is, and the other one.
    let (strong, weak) = match palette.is_light {
        true => (BLACK, WHITE),
        false => (WHITE, BLACK),
    };
    // How much of the weak end a background gets.
    let calm = if palette.is_light { 0.35 } else { 0.5 };
    let pane = Color::from_u32(palette.pane);
    let raised = Color::from_u32(palette.raised);
    let line = Color::from_u32(palette.line);
    let text = Color::from_u32(palette.text);
    let secondary = Color::from_u32(palette.secondary);
    let quiet = Color::from_u32(palette.quiet);
    let [red, orange, yellow, green] =
        [palette.red, palette.orange, palette.yellow, palette.green].map(Color::from_u32);
    let [teal, sky, blue, purple, pink] = [
        palette.teal,
        palette.sky,
        palette.blue,
        palette.purple,
        palette.pink,
    ]
    .map(Color::from_u32);
    // A background with a color. It keeps about the brightness of the pane, because all
    // texts have to be readable on it.
    let tint = |color, part| mix(pane, mix(color, weak, calm), part);
    // The selection has to stand out in a dark theme, too.
    let marked = |part: f32| tint(blue, if palette.is_light { part } else { part * 1.4 });
    let mut colors = Colors {
        BACKGROUND: Color::from_u32(palette.back),
        HEADER: mix(pane, raised, 0.3),
        PANE: pane,
        PANE_FOCUSED: marked(0.1),
        TITLE: raised,
        TITLE_FOCUSED: tint(blue, 0.6),
        SECTION: tint(purple, 0.24),
        SELECTED: marked(0.32),
        CURSOR: marked(0.33),
        CARD: Color::from_u32(palette.card),
        RAISED: raised,
        LIFTED: mix(raised, blue, 0.18),
        ON_HOLD_BAND: tint(secondary, 0.22),
        NEXT_BAND: tint(purple, 0.35),
        WORKING_BAND: tint(sky, 0.35),
        NEEDS_YOU_BAND: tint(orange, 0.35),
        DONE_BAND: tint(green, 0.35),
        MILESTONE_BAND: tint(purple, 0.4),
        INPUT: mix(raised, blue, 0.08),
        SELECTED_TEXT: tint(blue, 0.55),
        SELECTION: mix(text, blue, 0.35),
        BUTTON: marked(0.45),
        TAB: match palette.is_light {
            true => mix(pane, teal, 0.22),
            false => mix(mix(pane, BLACK, 0.2), teal, 0.3),
        },
        NEEDS_YOU_ROW: tint(orange, 0.22),
        WARNING_ROW: tint(yellow, 0.22),
        FLASH: tint(orange, 0.7),
        FLASH_TEXT: mix(text, strong, 0.8),
        FAILED_ROW: tint(red, 0.26),
        DONE_ROW: tint(green, 0.22),
        NEEDS_YOU_BUTTON: tint(orange, 0.55),
        FAILED_BUTTON: tint(red, 0.6),
        USER_MESSAGE: tint(teal, 0.3),
        PLANNER_MESSAGE: tint(purple, 0.28),
        AGENT_MESSAGE: tint(pink, 0.3),
        ARCHITECT_MESSAGE: tint(mix(yellow, green, 0.5), 0.3),
        ADDED_LINE: tint(green, 0.24),
        REMOVED_LINE: tint(red, 0.26),
        ADDED_WORD: tint(green, 0.42),
        REMOVED_WORD: tint(red, 0.45),
        CURSOR_WORD: marked(0.46),
        TEXT: text,
        SECONDARY: secondary,
        QUIET: quiet,
        INVERSE: match palette.is_light {
            true => pane,
            false => Color::from_u32(palette.card),
        },
        HEADING: yellow,
        ACCENT: blue,
        KEY: mix(blue, sky, 0.5),
        USER: teal,
        PLANNER: purple,
        AGENT: pink,
        ARCHITECT: mix(yellow, green, 0.5),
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
        KIND_CONFLICTS: mix(red, pane, 0.2),
        KIND_CHECKS: mix(purple, pane, 0.5),
        KIND_CHANGES: green,
        KIND_PLANNING: pink,
        KIND_ARCHITECT: mix(blue, strong, 0.8),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, ACCENT, PANE, QUIET, TEXT, Theme};
    use choreographer_client::themes::{built_in, read};

    #[test]
    fn the_palette_of_the_default_has_the_colors_of_its_meanings() {
        let palette = &built_in()[0];
        let default = Colors::DEFAULT;
        for (number, color) in [
            (palette.back, default.BACKGROUND),
            (palette.card, default.CARD),
            (palette.pane, default.PANE),
            (palette.raised, default.RAISED),
            (palette.line, default.LINE),
            (palette.text, default.TEXT),
            (palette.secondary, default.SECONDARY),
            (palette.quiet, default.QUIET),
            (palette.red, default.FAILED),
            (palette.orange, default.NEEDS_YOU),
            (palette.yellow, default.WARNING),
            (palette.green, default.DONE),
            (palette.teal, default.USER),
            (palette.sky, default.WORKING),
            (palette.blue, default.ACCENT),
            (palette.purple, default.PLANNER),
            (palette.pink, default.AGENT),
        ] {
            assert_eq!(Color::from_u32(number), color);
        }
    }

    #[test]
    fn own_themes_are_mixed_like_the_built_in_ones() {
        // Weak texts get stronger here, too.
        let text = "[x]\nbased_on = \"catppuccin-latte\"\nquiet = \"#c0c0c0\"\n\
                    [y]\nbased_on = \"choreographer\"";
        let (own, _) = read(text, &[]).unwrap();
        let [weak, default] = [&own[0], &own[1]].map(|own| Theme::new(own.clone()));
        let contrast = readable::contrast(weak.color(QUIET), weak.color(PANE));
        assert!(contrast >= readable::ENOUGH);
        // The default has no published palette.
        for name in [PANE, TEXT, ACCENT] {
            assert_eq!(default.color(name), theme::built_in()[0].color(name));
        }
    }
}
