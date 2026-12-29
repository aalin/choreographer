//! The file that keeps which theme the user has chosen, for all projects.

use super::{Theme, all};
use crate::app::App;
use crate::layout::replace;
use choreographer_client::Paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
struct Kept {
    theme: String,
}

pub struct Keeper {
    file: PathBuf,
    /// What the user would find at the next start.
    kept: &'static str,
}

impl Keeper {
    /// Loads the theme. Without a file that can be used, it is the default.
    pub fn new(paths: &Paths, app: &mut App) -> Self {
        let file = paths.theme();
        app.theme = load(&fs::read(&file).unwrap_or_default()).unwrap_or(&all()[0]);
        Self {
            file,
            kept: app.theme.id,
        }
    }

    /// Writes the choice when it has changed.
    pub fn update(&mut self, app: &mut App) {
        let theme = app.theme.id;
        if theme == self.kept {
            return;
        }
        // Another attempt only makes sense after another choice.
        self.kept = theme;
        let kept = Kept {
            theme: theme.into(),
        };
        if let Err(error) = replace(&self.file, &kept) {
            app.notice = Some(format!("The theme is not kept: {error}"));
        }
    }
}

fn load(text: &[u8]) -> Option<&'static Theme> {
    let kept: Kept = serde_json::from_slice(text).ok()?;
    all().iter().find(|theme| theme.id == kept.theme)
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
        for theme in [&all()[5], &all()[0]] {
            app.theme = theme;
            keeper.update(&mut app);
            assert_eq!(app.notice, None);
            assert_eq!(start(&paths).0.theme.id, theme.id);
        }
        for text in ["", "{\"theme\":", "[1]", "{\"theme\":\"gone\"}", "\u{0}"] {
            fs::write(paths.theme(), text).unwrap();
            let (app, _) = start(&paths);
            assert_eq!(app.theme.id, all()[0].id, "{text}");
            assert_eq!(app.notice, None);
        }
    }
}
