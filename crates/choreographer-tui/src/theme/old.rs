//! The file in which older versions kept the theme. It decides nothing any more.

use crate::app::App;
use crate::app::themes::{Choice, short};
use crate::theme::built_in;
use choreographer_client::Paths;
use choreographer_core::theme::ThemeSetting;
use std::fs;
use std::path::PathBuf;

/// Tells the user once which setting keeps the theme from the file.
pub struct Old {
    file: PathBuf,
    settings: String,
    kept: Option<ThemeSetting>,
    /// It is not needed any more.
    is_done: bool,
}

impl Old {
    /// Reads the file. One with a mistake is ignored.
    pub fn new(paths: &Paths) -> Self {
        let file = paths.theme();
        let text = fs::read(&file).unwrap_or_default();
        let kept = serde_json::from_slice(&text).ok();
        let kept = kept.map(|choice: Choice| choice.setting());
        Self {
            file,
            settings: short(paths.config()),
            kept: kept.filter(|kept| *kept != ThemeSetting::One(built_in()[0].id.clone())),
            is_done: false,
        }
    }

    /// Says it as soon as the settings are known, unless one of them is the same.
    pub fn tell(&mut self, app: &mut App) {
        if app.project.is_none() {
            return;
        }
        let Some(kept) = self.kept.take() else { return };
        // For all projects, like the file.
        self.is_done = app.themes.global() == Some(&kept);
        if !self.is_done && app.themes.project() != Some(&kept) {
            app.also_tell(format!(
                "The theme is a setting now. To keep yours, add this line to {}, above the first \
                 [table]: {}",
                self.settings,
                kept.line()
            ));
            self.is_done = true;
        }
    }

    /// Removes the file after a frame has shown the message.
    pub fn drawn(&mut self) {
        if std::mem::take(&mut self.is_done) {
            // If this fails, the message comes again at the next start.
            let _ = fs::remove_file(&self.file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::opened;
    use choreographer_core::project::ProjectState;

    #[test]
    fn a_theme_that_no_setting_names_is_told_once() {
        let directory = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(directory.path().join("home")).unwrap();
        paths.create().unwrap();
        // Starts the TUI with this file, and returns what it says.
        let start = |setting: Option<ThemeSetting>| {
            let mut old = Old::new(&paths);
            let mut app = opened(ProjectState::Active, &[]);
            app.set_themes(None, setting);
            old.tell(&mut app);
            assert_eq!(app.themes.used().id, app.themes.choice().theme);
            old.drawn();
            app.notice
        };
        let follows =
            "{\"theme\":\"nord\",\"follows\":true,\"light\":\"gruvbox-light\",\"dark\":\"nord\"}";
        for (text, line) in [
            // From a version that only knew this.
            ("{\"theme\":\"nord\"}", "theme = \"nord\""),
            (
                follows,
                "theme = { light = \"gruvbox-light\", dark = \"nord\" }",
            ),
        ] {
            fs::write(paths.theme(), text).unwrap();
            let notice = start(None).unwrap();
            assert!(notice.ends_with(line), "{notice}");
            assert!(notice.contains("config.toml, above the first [table]"));
            assert_eq!((start(None), paths.theme().exists()), (None, false));
        }
        for text in ["", "{\"theme\":", "[1]", "{\"theme\":\"choreographer\"}"] {
            fs::write(paths.theme(), text).unwrap();
            assert_eq!(start(None), None, "{text}");
        }
        fs::write(paths.theme(), "{\"theme\":\"nord\"}").unwrap();
        assert_eq!(start(Some(ThemeSetting::One("nord".into()))), None);
        assert!(!paths.theme().exists(), "the setting has replaced it");
    }
}
