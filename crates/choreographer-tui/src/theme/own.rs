//! The themes of the user's own, from `themes.toml`. Each is a palette, usually a built-in one with
//! a few other colors.

use super::palette::{NAMES, Palette};
use super::{Theme, built_in, builtin, is_bright};
use crate::clipboard;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;
use toml::{Table, Value};

/// The most characters of a text from the file that are shown.
const LONGEST: usize = 60;

/// Notices when the file changes, without reading it each time.
pub struct Watcher {
    file: PathBuf,
    /// When the file was changed, and its size. Nothing if there is none.
    seen: Option<(SystemTime, u64)>,
}

impl Watcher {
    pub fn new(file: PathBuf) -> Self {
        Self { file, seen: None }
    }

    /// Reads the file if it has changed since the last look. A file that is gone is empty.
    pub fn look(&mut self) -> Option<io::Result<String>> {
        let found = fs::metadata(&self.file).ok();
        let now = found
            .as_ref()
            .and_then(|found| Some((found.modified().ok()?, found.len())));
        if now == self.seen {
            return None;
        }
        self.seen = now;
        Some(match found {
            None => Ok(String::new()),
            // Reading a pipe could take forever.
            Some(found) if !found.is_file() => Err(io::Error::other("it is no normal file")),
            Some(_) => fs::read_to_string(&self.file),
        })
    }
}

/// Reads all themes in the text. One with a mistake stays as it was in `before`, and the mistakes
/// are returned as well. Without themes, the whole text is wrong.
pub fn read(text: &str, before: &[Arc<Theme>]) -> Result<(Vec<Arc<Theme>>, Vec<String>), String> {
    let table: Table = toml::from_str(text).map_err(|error| {
        let start = error.span().map_or(0, |span| span.start);
        let line = text.bytes().take(start).filter(|b| *b == b'\n').count() + 1;
        format!("line {line}: {}", clean(error.message()))
    })?;
    let (mut themes, mut mistakes) = (Vec::new(), Vec::new());
    for (id, value) in &table {
        match theme(id, value) {
            Ok(theme) => themes.push(Arc::new(theme)),
            Err(mistake) => {
                mistakes.push(format!("{} {mistake}", quoted(id)));
                themes.extend(before.iter().find(|theme| theme.id == *id).cloned());
            }
        }
    }
    Ok((themes, mistakes))
}

/// The mistake goes on after the ID of the theme.
fn theme(id: &str, value: &Value) -> Result<Theme, String> {
    let Value::Table(table) = value else {
        return Err("is not in a theme. A theme starts with its ID, such as [my-theme]".into());
    };
    if built_in().iter().any(|theme| theme.id == id) {
        return Err("is the ID of a built-in theme. Choose another one".into());
    }
    let text = |key: &str| match table.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err(format!("needs a text in quotes for {key}")),
    };
    let based_on = text("based_on")?;
    let default = Palette::of_default();
    let mut palettes = builtin::PALETTES.iter().chain([&default]);
    let mut palette = match based_on {
        Some(base) => palettes
            .find(|palette| palette.id == base)
            .cloned()
            .ok_or_else(|| format!("is based on {}, which is no built-in theme", quoted(base)))?,
        None => match NAMES.iter().find(|name| !table.contains_key(**name)) {
            Some(name) => return Err(format!("needs based_on, or all colors. {name} is missing")),
            None => default.clone(),
        },
    };
    for (key, value) in table {
        if ["name", "based_on", "is_light"].contains(&key.as_str()) {
            continue;
        }
        let Some(color) = palette.color_mut(key) else {
            return Err(format!("has {}, which is no color", quoted(key)));
        };
        *color = value.as_str().and_then(number).ok_or_else(|| {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            format!(
                "has {} for {key}. Write it like \"#83a598\"",
                quoted(&value)
            )
        })?;
    }
    palette.is_light = match table.get("is_light") {
        Some(Value::Boolean(is_light)) => *is_light,
        Some(_) => return Err("needs true or false for is_light".into()),
        None if based_on.is_some() => palette.is_light,
        None => {
            let [_, parts @ ..] = palette.pane.to_be_bytes();
            is_bright(parts.map(|part| f32::from(part) / 255.0))
        }
    };
    let name = clean(text("name")?.unwrap_or(id));
    if name.is_empty() {
        return Err("needs a name that can be shown".into());
    }
    Ok(Theme {
        id: id.into(),
        name,
        is_light: palette.is_light,
        is_own: true,
        base: palette.id,
        colors: palette.colors(),
    })
}

/// The number of a color such as `#83a598`.
fn number(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    let is_color = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_color.then(|| u32::from_str_radix(digits, 16).ok())?
}

/// Texts of the file can contain anything.
fn clean(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = clipboard::clean(&text);
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}\u{2026}", &text[..end]),
        None => text,
    }
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", clean(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tests::contrast;
    use crate::theme::{ACCENT, Color, PANE, QUIET, TEXT, readable};
    use std::fs::File;
    use std::time::Duration;

    const GOOD: &str = "[my-gruvbox]\nname = \"My Gruvbox\"\nbased_on = \"gruvbox-dark\"\n\
                        blue = \"#83a598\"\npane = \"#1d2021\"\n";

    #[test]
    fn a_theme_can_be_a_built_in_one_with_a_few_other_colors() {
        let (themes, mistakes) = read(GOOD, &[]).unwrap();
        assert_eq!(mistakes, [""; 0]);
        let theme = &themes[0];
        assert_eq!(
            (theme.id.as_str(), theme.name.as_str()),
            ("my-gruvbox", "My Gruvbox")
        );
        assert!(theme.is_own && !theme.is_light);
        assert_eq!(theme.color(PANE), Color::from_u32(0x001d_2021));
        assert_eq!(theme.counterpart().id, "gruvbox-light");
        let base = built_in().iter().find(|one| one.id == "gruvbox-dark");
        assert_eq!(theme.color(TEXT), base.unwrap().color(TEXT));

        // Without a base, all colors are needed. Weak texts get stronger here, too.
        let all = NAMES.map(|name| match name {
            "pane" | "back" | "card" | "raised" => format!("{name} = \"#fafafa\"\n"),
            _ => format!("{name} = \"#C0C0C0\"\n"),
        });
        let (themes, _) = read(&format!("[x]\n{}", all.concat()), &[]).unwrap();
        assert!(themes[0].is_light && themes[0].name == "x");
        let [quiet, pane] = [QUIET, PANE].map(|name| themes[0].color(name));
        assert!(contrast(quiet, pane) >= readable::ENOUGH);
        let (_, mistakes) = read(&format!("[x]\n{}", all[1..].concat()), &[]).unwrap();
        assert!(mistakes[0].contains("back is missing"), "{mistakes:?}");
        // The default has no published palette.
        let (themes, _) = read("[x]\nbased_on = \"choreographer\"", &[]).unwrap();
        for name in [PANE, TEXT, ACCENT] {
            assert_eq!(themes[0].color(name), built_in()[0].color(name));
        }
    }

    #[test]
    fn a_mistake_is_named_and_hides_no_other_theme() {
        let (before, _) = read("[bad]\nbased_on = \"nord\"", &[]).unwrap();
        for (bad, expected) in [
            (
                "based_on = \"nord\"\nblu = \"#000000\"",
                "\"blu\", which is no color",
            ),
            (
                "based_on = \"nord\"\nblue = \"#12345\"",
                "\"#12345\" for blue",
            ),
            ("based_on = \"nord\"\nblue = 7", "\"7\" for blue"),
            ("based_on = \"nord\"\nis_light = 1", "is_light"),
            ("based_on = \"no\\u001b[31mrd\"", "\"no[31mrd\""),
            ("blue = \"#000000\"", "needs based_on"),
        ] {
            let text = format!("[bad]\n{bad}\n{GOOD}");
            let (themes, mistakes) = read(&text, &before).unwrap();
            let ids: Vec<_> = themes.iter().map(|theme| theme.id.as_str()).collect();
            assert_eq!(ids, ["bad", "my-gruvbox"]);
            assert!(Arc::ptr_eq(&themes[0], &before[0]), "it stays as it was");
            assert_eq!(mistakes.len(), 1);
            assert!(mistakes[0].starts_with("\"bad\" "), "{mistakes:?}");
            assert!(mistakes[0].contains(expected), "{mistakes:?}");
        }
        let (themes, mistakes) = read("a = 1\n[nord]\nbased_on = \"nord\"", &[]).unwrap();
        assert_eq!((themes.len(), mistakes.len()), (0, 2));
        assert!(read("[x]\n[y", &[]).unwrap_err().starts_with("line 2: "));
    }

    #[test]
    fn a_change_of_the_file_is_noticed_once() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("themes.toml");
        let mut watcher = Watcher::new(file.clone());
        assert!(watcher.look().is_none(), "there is no file");
        let write = |text: &str, seconds| {
            fs::write(&file, text).unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
            File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(time)
                .unwrap();
        };
        for (text, seconds) in [("one", 1), ("two", 2)] {
            write(text, seconds);
            assert_eq!(watcher.look().unwrap().unwrap(), text);
            assert!(watcher.look().is_none());
        }
        fs::remove_file(&file).unwrap();
        assert_eq!(watcher.look().unwrap().unwrap(), "");
        fs::create_dir(&file).unwrap();
        assert!(watcher.look().unwrap().is_err());
        assert!(watcher.look().is_none());
    }
}
