//! The color themes that all clients share: the built-in ones, those of the user, and calculations
//! with colors. A color is a number such as `0x0083_a598`.

mod builtin;
mod own;

pub use own::{Watcher, read};

use choreographer_core::theme::ThemeSetting;

/// The colors that a palette is known for, as they are published. A client mixes all others
/// from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// It stands in the file that keeps the choice, so it never changes.
    pub id: String,
    pub name: String,
    pub is_light: bool,
    /// The built-in palette with the original of its colors, if the user has defined it.
    base: Option<&'static str>,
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

/// The names of the colors for a theme of the user's own.
const NAMES: [&str; 17] = [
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

/// The palettes that everybody has. The first one is the default.
pub fn built_in() -> &'static [Palette] {
    &*builtin::PALETTES
}

impl Palette {
    /// The user has defined it.
    pub fn is_own(&self) -> bool {
        self.base.is_some()
    }

    /// The built-in palette for the other kind of background.
    pub fn counterpart(&self) -> &'static Palette {
        let others = || {
            built_in()
                .iter()
                .filter(|one| one.is_light != self.is_light)
        };
        let base = self.base.unwrap_or(&self.id);
        let known = builtin::COUNTERPARTS.iter().find_map(|(light, dark)| {
            let is_one = [*light, *dark].contains(&base);
            is_one.then_some(if self.is_light { dark } else { light })
        });
        let known = known.and_then(|id| others().find(|one| one.id == *id));
        // The default is the first dark one, and Catppuccin Latte the first light one.
        known
            .or_else(|| others().next())
            .expect("there are both kinds")
    }

    /// The color with one of the [`NAMES`].
    fn color_mut(&mut self, name: &str) -> Option<&mut u32> {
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
}

/// A name in a settings file that no theme has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// The name of the settings file.
    pub file: &'static str,
    pub name: String,
}

/// Decides which theme is used. The setting of the project counts before that for all projects,
/// and one with a name that does not exist does not count. The result names only themes that exist.
pub fn choose(
    project: Option<&ThemeSetting>,
    global: Option<&ThemeSetting>,
    own: &[Palette],
) -> (ThemeSetting, Vec<Missing>) {
    let exists = |name: &str| built_in().iter().chain(own).any(|one| one.id == name);
    let (mut used, mut missing) = (None, Vec::new());
    for (file, setting) in [("choreographer.toml", project), ("config.toml", global)] {
        let Some(setting) = setting else { continue };
        let names = setting.names().into_iter().filter(|name| !exists(name));
        let before = missing.len();
        missing.extend(names.map(|name| Missing {
            file,
            name: name.into(),
        }));
        if missing.len() == before {
            used.get_or_insert(setting);
        }
    }
    let default = || ThemeSetting::One(built_in()[0].id.clone());
    (used.cloned().unwrap_or_else(default), missing)
}

/// Whether a color is closer to white than to black. Each part is between 0 and 1.
pub fn is_bright([red, green, blue]: [f32; 3]) -> bool {
    0.299 * red + 0.587 * green + 0.114 * blue > 0.5
}

/// Mixes two colors, from the first one at 0 to the second one at 1.
pub fn mix(from: u32, to: u32, part: f32) -> u32 {
    let (from, to) = (from.to_be_bytes(), to.to_be_bytes());
    u32::from_be_bytes(std::array::from_fn(|index| {
        let (from, to) = (f32::from(from[index]), f32::from(to[index]));
        (from + (to - from) * part).round() as u8
    }))
}

/// The contrast of the Web Content Accessibility Guidelines, from 1 to 21.
pub fn contrast(one: u32, other: u32) -> f64 {
    let luminance = |color: u32| {
        let [_, red, green, blue] = color.to_be_bytes();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_have_a_counterpart_of_the_other_kind() {
        for (id, other) in [
            ("gruvbox-light", "gruvbox-dark"),
            ("solarized-dark", "solarized-light"),
            ("catppuccin-mocha", "catppuccin-latte"),
            ("catppuccin-latte", "catppuccin-mocha"),
            ("catppuccin-frappe", "catppuccin-latte"),
            ("choreographer", "catppuccin-latte"),
        ] {
            let palette = built_in().iter().find(|one| one.id == id).unwrap();
            assert_eq!(palette.counterpart().id, other);
        }
    }

    #[test]
    fn the_first_place_that_names_only_themes_that_exist_counts() {
        let (own, _) = read("[mine]\nbased_on = \"nord\"", &[]).unwrap();
        let one = |id: &str| Some(ThemeSetting::One(id.into()));
        let both = |light: &str, dark: &str| {
            Some(ThemeSetting::Both {
                light: light.into(),
                dark: dark.into(),
            })
        };
        let (project, global) = ("choreographer.toml", "config.toml");
        for (first, second, used, missing) in [
            (None, None, one("choreographer"), vec![]),
            (None, one("nord"), one("nord"), vec![]),
            (one("mine"), one("nord"), one("mine"), vec![]),
            (one("a"), one("mine"), one("mine"), vec![(project, "a")]),
            (
                both("solarized-light", "a"),
                both("gruvbox-light", "mine"),
                both("gruvbox-light", "mine"),
                vec![(project, "a")],
            ),
            (
                one("a"),
                both("b", "b"),
                one("choreographer"),
                vec![(project, "a"), (global, "b")],
            ),
            (one("nord"), one("b"), one("nord"), vec![(global, "b")]),
        ] {
            let (found, gone) = choose(first.as_ref(), second.as_ref(), &own);
            let gone: Vec<_> = gone.iter().map(|one| (one.file, &*one.name)).collect();
            assert_eq!((Some(found), gone), (used, missing));
        }
    }
}
