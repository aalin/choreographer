//! The color theme of the page: which one the settings name, and the values that a palette gives to
//! the color variables of `page/src/base.css`.

use crate::messages::{Look, Theme};
use choreographer_client::themes::{self, Palette, Watcher, built_in, choose, contrast, mix};
use choreographer_core::theme::ThemeSetting;
use std::collections::BTreeMap;
use std::path::PathBuf;

const BLACK: u32 = 0;
const WHITE: u32 = 0x00ff_ffff;
/// The contrast that a text gets. The Web Content Accessibility Guidelines want 4.5, but the browser
/// rounds the colors that it mixes.
const AIM: f64 = 4.6;
/// How far apart what needs the user and what failed are, as a distance in red, green and blue.
const DIFFERENT: f64 = 42.0;
/// How much a color changes at once.
const STEP: f32 = 0.02;
/// How much of what is behind `--clear-sheet` shines through.
const CLEAR: f32 = 0.06;

/// The contrast of the parts of a graph with the sheet. The guidelines want 3.
const VISIBLE: f64 = 3.1;
/// How much of the accent is in the background of code in a text, see `--code` in `base.css`.
const CODE: f32 = 0.1;
/// How much of a state is in its background, see `--you-tint` in `base.css`.
const TINT: f32 = 0.14;

/// How much the two directions in the graph differ in lightness, as a contrast.
const APART: f64 = 1.6;
/// What is in the graph besides its two directions, as an area or as a text.
const IN_GRAPH: [&str; 11] = [
    "you",
    "working",
    "good",
    "bad",
    "rest",
    "you-text",
    "working-text",
    "good-text",
    "bad-text",
    "quiet",
    "accent",
];

/// What the settings say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Nothing for the list of projects.
    pub project: Option<ThemeSetting>,
    pub global: Option<ThemeSetting>,
}

/// The themes of the user's own. All connections share them, so that a file with a mistake keeps the
/// last valid ones, also for a page that is opened later.
pub struct OwnThemes {
    watcher: Watcher,
    themes: Vec<Palette>,
    /// What was made for each of the settings, because live connections ask again and again.
    made: Vec<(Settings, Theme)>,
}

impl OwnThemes {
    pub fn new(file: PathBuf) -> Self {
        Self {
            watcher: Watcher::new(file),
            themes: Vec::new(),
            made: Vec::new(),
        }
    }

    /// The theme for these settings, with the newest content of the file. The TUI reports mistakes
    /// in it.
    pub fn theme(&mut self, settings: &Settings) -> Theme {
        if let Some(Ok(text)) = self.watcher.look()
            && let Ok((themes, _)) = themes::read(&text, &self.themes)
        {
            self.themes = themes;
            self.made.clear();
        }
        if let Some((_, theme)) = self.made.iter().find(|(made, _)| made == settings) {
            return theme.clone();
        }
        let theme = theme(settings, &self.themes);
        self.made.push((settings.clone(), theme.clone()));
        theme
    }
}

fn theme(settings: &Settings, own: &[Palette]) -> Theme {
    let project = settings.project.as_ref();
    let (used, _) = choose(project, settings.global.as_ref(), own);
    let look = |id: &str| {
        let default = &built_in()[0].id;
        let palette = built_in().iter().chain(own).find(|one| one.id == id);
        palette.filter(|one| one.id != *default).map(look)
    };
    let (light, dark) = match &used {
        ThemeSetting::One(id) => (look(id), look(id)),
        ThemeSetting::Both { light, dark } => (look(light), look(dark)),
    };
    Theme {
        is_of_project: project.is_some_and(|one| choose(Some(one), None, own).1.is_empty()),
        light,
        dark,
    }
}

fn look(palette: &Palette) -> Look {
    let colors = colors(palette);
    let colors = colors.into_iter().map(|(name, color)| {
        let value = format!("#{color:06x}");
        // The page behind a sheet is darker, but still visible.
        let value = match (name, palette.is_light) {
            ("shade", true) => format!("{value}47"),
            ("shade", false) => format!("{value}99"),
            _ => value,
        };
        (name.to_owned(), value)
    });
    Look {
        is_light: palette.is_light,
        colors: colors.collect(),
    }
}

fn is_readable(text: u32, backgrounds: &[u32], enough: f64) -> bool {
    backgrounds
        .iter()
        .all(|background| contrast(text, *background) >= enough)
}

/// Moves a color towards another one until it is right.
fn move_until(color: u32, to: u32, is_right: impl Fn(u32) -> bool) -> u32 {
    let mut now = color;
    let mut part = 0.0;
    while !is_right(now) && part < 1.0 {
        part += STEP;
        now = mix(color, to, part);
    }
    now
}

type Colors = BTreeMap<&'static str, u32>;

fn distance(one: u32, other: u32) -> f64 {
    let parts = one.to_be_bytes().into_iter().zip(other.to_be_bytes());
    let squares = parts.map(|(one, other)| (f64::from(one) - f64::from(other)).powi(2));
    squares.sum::<f64>().sqrt()
}

/// The colors for what a task needs and for what waits for it: the purple and the yellow of the
/// theme. If they are too close to each other or to a state, they become more like those of the
/// default theme.
fn directions(palette: &Palette, colors: &Colors) -> [u32; 2] {
    let (needs, waits, strong) = match palette.is_light {
        true => (0x005a_1fb5, 0x0075_7000, BLACK),
        false => (0x00a1_8aff, 0x00ec_e480, WHITE),
    };
    // A text on the card of the selected task, and lines around and between the boxes.
    let is_visible = |color| {
        contrast(color, colors["sheet"]) >= AIM
            && contrast(color, colors["ground"]) >= VISIBLE
            && contrast(color, colors["card"]) >= VISIBLE
    };
    let is_right = |color| {
        let mut others = IN_GRAPH.iter();
        is_visible(color) && others.all(|other| distance(color, colors[other]) >= DIFFERENT)
    };
    let [needs, waits] = [needs, waits].map(|color| move_until(color, strong, is_visible));
    let needs = move_until(palette.purple, needs, |needs| {
        is_right(needs) && contrast(needs, waits) >= APART
    });
    let is_apart = |waits| is_right(waits) && contrast(needs, waits) >= APART;
    let waits = move_until(palette.yellow, waits, is_apart);
    // The amber of some dark themes is nearly yellow, and a paler one still differs. The green of some
    // light themes is nearly a dark yellow, and a darker one would look like a text.
    let other = match palette.is_light {
        true if !is_apart(waits) => 0x00b0_307f,
        _ => waits,
    };
    let waits = move_until(other, strong, is_apart);
    [needs, waits]
}

/// The variables that depend on the theme, by their names without `--`.
///
/// `base.css` says what each is for. The variables that it mixes from others are not here, because
/// they follow by themselves.
fn colors(palette: &Palette) -> Colors {
    // Some themes have an orange close to their red, and even closer once both are readable. Then
    // it gets a little of the yellow.
    let differs = |colors: &Colors| {
        let pairs = [("you", "bad"), ("you-text", "bad-text")];
        let mut pairs = pairs.into_iter();
        pairs.all(|(one, other)| distance(colors[one], colors[other]) >= DIFFERENT)
    };
    let orange = move_until(palette.orange, palette.yellow, |orange| {
        differs(&colors_with(palette, orange))
    });
    colors_with(palette, orange)
}

fn colors_with(palette: &Palette, orange: u32) -> Colors {
    // The end of the scale where the text is, and the other one.
    let (strong, weak) = match palette.is_light {
        true => (BLACK, WHITE),
        false => (WHITE, BLACK),
    };
    let (ground, sheet, blue) = (palette.back, palette.pane, palette.blue);
    // Buttons have no edge, so they have to differ a little from both.
    let raised = move_until(palette.raised, strong, |raised| {
        contrast(raised, ground) >= 1.06 && contrast(raised, sheet) >= 1.06
    });

    // Areas with a color. Dark or light signs are on them, whichever changes the areas less.
    let areas = [
        orange,
        palette.sky,
        palette.green,
        palette.red,
        palette.quiet,
    ];
    let [darkest, lightest] = match palette.is_light {
        true => [palette.text, sheet],
        false => [ground, palette.text],
    };
    let signs = [
        (mix(darkest, BLACK, 0.5), WHITE),
        (mix(lightest, WHITE, 0.5), BLACK),
    ];
    let colored = signs.map(|(sign, away)| {
        areas.map(|area| move_until(area, away, |area| contrast(sign, area) >= AIM))
    });
    let change = |now: &[u32; 5]| -> f64 {
        let each = areas.iter().zip(now);
        each.map(|(area, now)| contrast(*area, *now)).sum()
    };
    let is_dark_better = change(&colored[0]) <= change(&colored[1]);
    let index = usize::from(!is_dark_better);
    let sign = signs[index].0;
    let [you, working, good, bad, rest] = colored[index];

    // Around an image over the whole screen. It has a little of the theme.
    let dark = mix(
        if palette.is_light {
            palette.text
        } else {
            ground
        },
        BLACK,
        0.5,
    );
    let on_dark = move_until(lightest, WHITE, |text| contrast(text, dark) >= AIM);
    let (go, on_go) = match palette.is_light {
        true => (
            move_until(palette.green, BLACK, |go| contrast(sheet, go) >= AIM),
            sheet,
        ),
        false => (good, sign),
    };
    let (stop, on_stop) = match palette.is_light {
        true => (
            move_until(palette.red, BLACK, |stop| contrast(sheet, stop) >= AIM),
            sheet,
        ),
        false => (bad, sign),
    };

    // A background with a color. It keeps about the brightness of the sheet, because all texts have
    // to be readable on it. The TUI does the same.
    let calm = if palette.is_light { 0.35 } else { 0.5 };
    let tint = |color, part| mix(sheet, mix(color, weak, calm), part);
    let added = tint(palette.green, 0.24);
    let removed = tint(palette.red, 0.26);
    let added_word = tint(palette.green, 0.42);
    let removed_word = tint(palette.red, 0.45);

    let places = Places {
        ground,
        sheet,
        raised,
    };
    let everywhere = places.all();
    // The color of work, as in the default theme.
    let accent = move_until(palette.sky, strong, |accent| {
        is_readable(accent, &places.solid(), AIM) && is_readable(accent, &places.code(accent), AIM)
    });
    let for_texts = [&everywhere[..], &places.code(accent), &[added, removed]].concat();
    let checked = mix(sheet, accent, CODE);
    let lines = [
        sheet,
        raised,
        checked,
        added,
        removed,
        added_word,
        removed_word,
    ];
    let on = |color, backgrounds: &[u32]| {
        move_until(color, strong, |text| is_readable(text, backgrounds, AIM))
    };
    // A text about a state is everywhere, and on the tint of its area.
    let state = |color, area, more: &[u32]| {
        on(
            color,
            &[&everywhere[..], &[mix(sheet, area, TINT)], more].concat(),
        )
    };
    let part = |color| move_until(color, strong, |part| contrast(part, sheet) >= VISIBLE);
    let text = on(palette.text, &[&for_texts[..], &lines].concat());
    let working_text = state(palette.sky, working, &[]);
    // Some themes have a bluish gray close to their color of work.
    let quiet = move_until(palette.quiet, strong, |quiet| {
        is_readable(quiet, &for_texts, AIM) && distance(quiet, working_text) >= DIFFERENT
    });
    // The messages of the architect. Everything that is readable on the sheet has to be so here.
    let olive = mix(palette.yellow, palette.green, 0.5);
    let architect = move_until(tint(olive, 0.3), sheet, |message| {
        let message = [message, mix(message, accent, CODE)];
        let texts = [text, quiet, accent];
        texts.iter().all(|text| is_readable(*text, &message, AIM))
    });
    // The agents of ideas, also on a tint of their own color.
    let idea = move_until(palette.purple, strong, |idea| {
        is_readable(idea, &everywhere, AIM) && is_readable(idea, &[mix(sheet, idea, TINT)], AIM)
    });
    let idea_light = match palette.is_light {
        true => palette.pink,
        false => mix(palette.pink, WHITE, 0.6),
    };
    let mut colors = BTreeMap::from([
        ("ground", ground),
        ("sheet", sheet),
        ("raised", raised),
        // All texts are readable on both.
        ("card", if palette.is_light { sheet } else { raised }),
        ("text", text),
        ("quiet", quiet),
        ("dark", dark),
        ("on-dark", on_dark),
        ("rail", palette.line),
        ("accent", accent),
        ("idea-text", idea),
        ("idea-light", on(idea_light, &everywhere)),
        ("agent-text", on(palette.pink, &everywhere)),
        ("architect", architect),
        (
            "architect-text",
            on(olive, &[&everywhere[..], &[architect]].concat()),
        ),
        ("shade", if palette.is_light { text } else { BLACK }),
        ("you", you),
        ("working", working),
        ("good", good),
        ("go", go),
        ("on-go", on_go),
        ("bad", bad),
        ("stop", stop),
        ("on-stop", on_stop),
        ("rest", rest),
        ("sign", sign),
        ("you-text", state(orange, you, &[])),
        ("working-text", working_text),
        ("good-text", state(palette.green, good, &[added, checked])),
        ("bad-text", state(palette.red, bad, &[removed, checked])),
        ("new-context", part(blue)),
        ("output", part(palette.yellow)),
        ("cost", part(palette.green)),
        ("kind-work", part(palette.teal)),
        ("kind-conflicts", part(mix(palette.red, sheet, 0.2))),
        ("kind-checks", part(mix(palette.purple, sheet, 0.5))),
        ("kind-changes", part(palette.green)),
        ("kind-planning", part(palette.pink)),
        // The blue itself is too close to the teal in some themes.
        ("kind-architect", part(mix(blue, strong, 0.8))),
        ("kind-review", part(palette.yellow)),
        ("kind-other", part(palette.quiet)),
        ("added", added),
        ("removed", removed),
        ("added-word", added_word),
        ("removed-word", removed_word),
        ("code-keyword", on(palette.purple, &lines)),
        ("code-literal", on(mix(palette.yellow, orange, 0.3), &lines)),
        ("code-comment", on(palette.secondary, &lines)),
        ("code-type", on(palette.teal, &lines)),
        ("code-name", on(blue, &lines)),
    ]);
    let [needs, waits] = directions(palette, &colors);
    colors.extend([("needs", needs), ("waits", waits)]);
    colors
}

/// What texts of all kinds are on.
struct Places {
    ground: u32,
    sheet: u32,
    raised: u32,
}

impl Places {
    /// Where formatted texts are, with links.
    fn solid(&self) -> [u32; 3] {
        [self.ground, self.sheet, self.raised]
    }

    /// Code in these texts.
    fn code(&self, accent: u32) -> [u32; 3] {
        self.solid().map(|background| mix(background, accent, CODE))
    }

    fn all(&self) -> Vec<u32> {
        let mut all = self.solid().to_vec();
        // The titles and bars that content scrolls behind.
        all.extend(self.solid().map(|behind| mix(self.sheet, behind, CLEAR)));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const STYLES: &str = include_str!("../page/src/base.css");

    /// The variables at the start of the styles with a color of their own, and not one that is
    /// mixed from others.
    fn variables() -> BTreeSet<&'static str> {
        let (start, _) = STYLES.split_once("\n}").unwrap();
        let lines = start.split(';').filter_map(|line| {
            let (name, value) = line.rsplit_once("\n  --")?.1.split_once(':')?;
            let is_color = value.contains('#') || value.contains("rgb(");
            (is_color && !value.contains("var(")).then_some(name)
        });
        lines.collect()
    }

    /// Checks the pairs of text and background that the page has.
    fn check(id: &str, colors: &Colors) {
        let color = |name: &str| colors[name];
        let places = Places {
            ground: color("ground"),
            sheet: color("sheet"),
            raised: color("raised"),
        };
        let everywhere = places.all();
        let readable = |name: &str, backgrounds: &[u32]| {
            for background in backgrounds {
                let contrast = contrast(color(name), *background);
                assert!(
                    contrast >= 4.5,
                    "{id}: {name} on {background:06x} has only {contrast:.2}"
                );
            }
        };
        for name in [
            "text",
            "quiet",
            "idea-text",
            "idea-light",
            "agent-text",
            "architect-text",
        ] {
            readable(name, &everywhere);
        }
        readable(
            "idea-text",
            &[mix(color("sheet"), color("idea-text"), TINT)],
        );
        check_architect(id, &color);
        for state in ["you", "working", "good", "bad"] {
            let name = format!("{state}-text");
            readable(&name, &everywhere);
            let tint = mix(color("sheet"), color(state), TINT);
            readable(&name, &[tint]);
            // A notice, and the sign of a state.
            readable("text", &[tint]);
        }
        readable("accent", &places.solid());
        let code = places.code(color("accent"));
        readable("accent", &code);
        readable("text", &code);
        readable("quiet", &code);
        for name in ["good-text", "bad-text"] {
            // The command of a check.
            readable(name, &[mix(color("sheet"), color("accent"), CODE)]);
        }
        readable("quiet", &[color("added"), color("removed")]);
        readable("good-text", &[color("added")]);
        readable("bad-text", &[color("removed")]);
        let lines = ["sheet", "added", "removed", "added-word", "removed-word"].map(color);
        readable("text", &lines);
        for name in colors.keys().filter(|name| name.starts_with("code-")) {
            readable(name, &lines);
            // A line of a file that is marked.
            readable(name, &[mix(color("sheet"), color("accent"), CODE)]);
        }
        for area in ["you", "working", "good", "bad", "rest"] {
            readable("sign", &[color(area)]);
        }
        readable("on-go", &[color("go")]);
        readable("on-stop", &[color("stop")]);
        for name in ["text", "quiet", "you-text", "good-text"] {
            readable(name, &[color("card")]);
        }
        readable("on-dark", &[color("dark")]);

        check_graphs(id, &|name| color(name));
        check_directions(id, &color);

        // What says something with its color differs, in areas and in texts.
        for states in [
            ["you", "working", "good", "bad", "rest"],
            ["you-text", "working-text", "good-text", "bad-text", "quiet"],
        ] {
            for (index, one) in states.iter().enumerate() {
                for other in &states[index + 1..] {
                    let distance = distance(color(one), color(other));
                    assert!(distance >= 40.0, "{id}: {one} and {other}: {distance:.0}");
                }
            }
        }
    }

    /// What is in a message of the architect can be read.
    fn check_architect(id: &str, color: &dyn Fn(&str) -> u32) {
        let message = color("architect");
        let code = mix(message, color("accent"), CODE);
        for (name, backgrounds) in [
            ("architect-text", &[message][..]),
            ("text", &[message, code]),
            ("quiet", &[message, code]),
            ("accent", &[message, code]),
        ] {
            for background in backgrounds {
                let contrast = contrast(color(name), *background);
                assert!(contrast >= 4.5, "{id}: {name} has only {contrast:.2}");
            }
        }
    }

    /// What a task needs and what waits for it differ from each other, also in lightness, and from
    /// everything else in the graph.
    fn check_directions(id: &str, color: &dyn Fn(&str) -> u32) {
        let (needs, waits) = (color("needs"), color("waits"));
        let apart = contrast(needs, waits);
        assert!(apart >= 1.5, "{id}: needs and waits: {apart:.2}");
        for (name, one) in [("needs", needs), ("waits", waits)] {
            for (place, enough) in [("sheet", 4.5), ("ground", 3.0), ("card", 3.0)] {
                let contrast = contrast(one, color(place));
                assert!(contrast >= enough, "{id}: {name} on {place}: {contrast:.2}");
            }
            for other in IN_GRAPH {
                let distance = distance(one, color(other));
                assert!(distance >= 40.0, "{id}: {name} and {other}: {distance:.0}");
            }
        }
        let distance = distance(needs, waits);
        assert!(distance >= 80.0, "{id}: needs and waits: {distance:.0}");
    }

    /// The parts of the graphs about usage can be seen, and differ from those beside them.
    fn check_graphs(id: &str, color: &dyn Fn(&str) -> u32) {
        let sheet = color("sheet");
        let kinds = [
            "kind-work",
            "kind-conflicts",
            "kind-checks",
            "kind-changes",
            "kind-planning",
            "kind-architect",
            "kind-review",
            "kind-other",
        ];
        for part in ["new-context", "output", "cost"].iter().chain(&kinds) {
            let contrast = contrast(color(part), sheet);
            assert!(contrast >= 3.0, "{id}: {part} has only {contrast:.2}");
        }
        // Any kind can be missing between two others.
        let kinds =
            (0..kinds.len()).flat_map(|one| (0..one).map(move |other| (kinds[one], kinds[other])));
        for (one, other) in kinds.chain([("new-context", "output")]) {
            let distance = distance(color(one), color(other));
            assert!(distance >= 40.0, "{id}: {one} and {other}: {distance:.0}");
        }
    }

    /// The colors of the styles for light, 0, or dark, 1. Without the shade, which no text is on.
    fn defaults(scheme: usize) -> Colors {
        let names = variables().into_iter().filter(|name| *name != "shade");
        let colors = names.map(|name| {
            let (_, rest) = STYLES.split_once(&format!("\n  --{name}: ")).unwrap();
            let (value, _) = rest.split_once(';').unwrap();
            let colors: Vec<_> = value.split('#').skip(1).collect();
            let color = colors.get(scheme).unwrap_or(&colors[0]);
            (name, u32::from_str_radix(&color[..6], 16).unwrap())
        });
        colors.collect()
    }

    #[test]
    fn the_default_theme_is_readable_and_its_states_differ() {
        check("default, light", &defaults(0));
        check("default, dark", &defaults(1));
    }

    #[test]
    fn what_the_styles_mix_is_what_is_checked_here() {
        for (name, color, part, on) in [
            ("code", "accent", CODE, "transparent"),
            ("you-tint", "you", TINT, "var(--sheet)"),
            ("idea-tint", "idea-text", TINT, "var(--sheet)"),
            ("clear-sheet", "sheet", 1.0 - CLEAR, "transparent"),
        ] {
            let part = (part * 100.0).round();
            let line = format!("--{name}: color-mix(in srgb, var(--{color}) {part}%, {on});");
            assert!(STYLES.contains(&line), "{line}");
        }
    }

    #[test]
    fn every_theme_is_readable_and_its_states_differ() {
        for palette in &built_in()[1..] {
            check(&palette.id, &colors(palette));
        }
    }

    #[test]
    fn a_theme_has_exactly_the_colors_of_the_styles() {
        let ours: BTreeSet<_> = colors(&built_in()[1]).into_keys().collect();
        assert_eq!(ours, variables());
    }

    #[test]
    fn the_project_counts_first_and_the_default_has_no_values() {
        let one = |id: &str| Some(ThemeSetting::One(id.into()));
        let both = |light: &str, dark: &str| {
            let (light, dark) = (light.into(), dark.into());
            Some(ThemeSetting::Both { light, dark })
        };
        for (project, global, is_of_project, light, dark) in [
            (None, None, false, None, None),
            (None, one("nord"), false, Some("nord"), Some("nord")),
            (one("choreographer"), one("nord"), true, None, None),
            (one("gone"), one("nord"), false, Some("nord"), Some("nord")),
            (
                both("choreographer", "gruvbox-dark"),
                one("nord"),
                true,
                None,
                Some("gruvbox-dark"),
            ),
        ] {
            let expected = |id: Option<&str>| {
                let palette = id.and_then(|id| built_in().iter().find(|one| one.id == id));
                palette.map(look)
            };
            let expected = Theme {
                is_of_project,
                light: expected(light),
                dark: expected(dark),
            };
            assert_eq!(theme(&Settings { project, global }, &[]), expected);
        }
    }

    #[test]
    fn a_mistake_keeps_the_last_valid_themes() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("themes.toml");
        let mut own = OwnThemes::new(file.clone());
        let settings = Settings {
            project: None,
            global: Some(ThemeSetting::One("mine".into())),
        };
        assert_eq!(own.theme(&settings).dark, None);
        std::fs::write(&file, "[mine]\nbased_on = \"choreographer\"").unwrap();
        let before = own.theme(&settings);
        // A theme of the user's own is no default, even if it is based on it.
        assert!(before.dark.is_some());
        std::fs::write(&file, "[mine").unwrap();
        assert_eq!(own.theme(&settings), before);
    }
}
