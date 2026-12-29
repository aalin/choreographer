//! The file that keeps which theme the user has chosen, for all projects.

use super::built_in;
use crate::app::App;
use crate::layout::replace;
use choreographer_client::Paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// What the user has chosen. The themes are named by their IDs, and stay chosen if they are gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The only one if the theme does not follow the terminal. Older programs read nothing else.
    pub theme: String,
    /// The background of the terminal decides between the next two.
    #[serde(default)]
    pub follows: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            theme: built_in()[0].id.clone(),
            follows: false,
            light: None,
            dark: None,
        }
    }
}

pub struct Keeper {
    file: PathBuf,
    /// What the user would find at the next start.
    kept: Choice,
}

impl Keeper {
    /// Loads the choice. Without a file that can be used, it is the default.
    pub fn new(paths: &Paths, app: &mut App) -> Self {
        let file = paths.theme();
        let text = fs::read(&file).unwrap_or_default();
        let kept: Choice = serde_json::from_slice(&text).unwrap_or_default();
        app.themes.choice = kept.clone();
        Self { file, kept }
    }

    /// Writes the choice when it has changed.
    pub fn update(&mut self, app: &mut App) {
        if app.themes.choice == self.kept {
            return;
        }
        // Another attempt only makes sense after another choice.
        self.kept = app.themes.choice.clone();
        if let Err(error) = replace(&self.file, &self.kept) {
            app.notice = Some(format!("The theme is not kept: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::opened;
    use choreographer_core::project::ProjectState;

    fn start(paths: &Paths) -> (App, Keeper) {
        let mut app = opened(ProjectState::Active, &[]);
        let keeper = Keeper::new(paths, &mut app);
        (app, keeper)
    }

    #[test]
    fn the_choice_survives_a_restart_and_a_broken_file_is_ignored() {
        let directory = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(directory.path().join("home")).unwrap();
        let (mut app, mut keeper) = start(&paths);
        keeper.update(&mut app);
        assert!(!paths.theme().exists(), "nothing has changed");
        for theme in [&built_in()[5], &built_in()[0]] {
            app.themes.keep(theme);
            keeper.update(&mut app);
            assert_eq!(app.notice, None);
            assert_eq!(start(&paths).0.themes.used().id, theme.id);
        }
        app.themes.switch();
        app.themes.keep(&built_in()[1]);
        keeper.update(&mut app);
        assert_eq!(start(&paths).0.themes.choice, app.themes.choice);
        let text = fs::read_to_string(paths.theme()).unwrap();
        assert!(text.starts_with("{\"theme\":\"choreographer\","), "{text}");
        for text in ["", "{\"theme\":", "[1]", "{\"theme\":\"gone\"}", "\u{0}"] {
            fs::write(paths.theme(), text).unwrap();
            let (app, _) = start(&paths);
            assert_eq!(app.themes.used().id, built_in()[0].id, "{text}");
            assert_eq!(app.notice, None);
        }
        // From a version that only knew this.
        fs::write(paths.theme(), "{\"theme\":\"nord\"}").unwrap();
        let (app, _) = start(&paths);
        assert_eq!(
            (app.themes.used().id.as_str(), app.themes.choice.follows),
            ("nord", false)
        );
    }

    #[test]
    fn a_theme_that_is_gone_stays_chosen() {
        let directory = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(directory.path().join("home")).unwrap();
        paths.create().unwrap();
        let text = "{\"theme\":\"mine\"}";
        fs::write(paths.theme(), text).unwrap();
        let (mut app, mut keeper) = start(&paths);
        let mine = || Ok("[mine]\nbased_on = \"nord\"".into());
        for (file, used) in [
            (mine(), "mine"),
            (Ok(String::new()), "choreographer"),
            (mine(), "mine"),
            (Ok("[mine".into()), "mine"),
        ] {
            app.own_themes(file);
            keeper.update(&mut app);
            assert_eq!(app.themes.used().id, used);
            assert_eq!(fs::read_to_string(paths.theme()).unwrap(), text);
        }
    }
}
