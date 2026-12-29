//! How the user has arranged the panes, and the file that keeps it for the next start.

use crate::app::App;
use choreographer_client::Paths;
use choreographer_core::project::ProjectId;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A width as a part of the terminal in which the user chose it. In a terminal of the same size,
/// it is exactly what the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub columns: u16,
    pub of: u16,
}

impl Share {
    pub fn at(self, width: u16) -> u16 {
        let of = u32::from(self.of.max(1));
        let columns = (u32::from(self.columns) * u32::from(width) + of / 2) / of;
        columns.min(width.into()) as u16
    }
}

/// What the user has changed. Everything else is as usual.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneLayout {
    pub tasks: Option<Share>,
    pub planner: Option<Share>,
    /// The width of the tasks next to a single other pane.
    pub tasks_of_two: Option<Share>,
    pub tasks_hidden: bool,
    /// Only for three columns. Two have no place for the conversation of its own.
    pub planner_hidden: bool,
}

/// Keeps the layout of the project in a file. Each project has its own, so that TUIs of different
/// projects do not write to the same one.
pub struct Keeper {
    directory: PathBuf,
    /// The file, and what the user would find there. Unknown until the daemon has said which
    /// project this is.
    kept: Option<(PathBuf, PaneLayout)>,
    has_failed: bool,
}

impl Keeper {
    pub fn new(paths: &Paths) -> Self {
        Self {
            directory: paths.layouts(),
            kept: None,
            has_failed: false,
        }
    }

    /// Loads the layout once the project is known, and writes it when it has changed. While the
    /// user drags a border, it waits for the end.
    pub fn update(&mut self, app: &mut App) {
        let Some(project) = app.project.as_ref().map(|project| project.id) else {
            return;
        };
        let (file, kept) = self.kept.get_or_insert_with(|| {
            let file = file(&self.directory, project);
            let layout = load(&file);
            // What the user did in the meantime is newer.
            if app.panes.layout() == PaneLayout::default() {
                app.panes.restore(layout);
            }
            (file, layout)
        });
        let layout = app.panes.layout();
        if app.panes.grabbed().is_some() || layout == *kept {
            return;
        }
        // Another attempt only makes sense after another change.
        *kept = layout;
        if let Err(error) = replace(file, &layout)
            && !std::mem::replace(&mut self.has_failed, true)
        {
            app.notice = Some(format!("The layout of the panes is not kept: {error}"));
        }
    }
}

fn file(directory: &Path, project: ProjectId) -> PathBuf {
    directory.join(format!("{}.json", project.0))
}

/// Without a file that can be used, everything is as usual.
fn load(file: &Path) -> PaneLayout {
    let text = fs::read(file).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

/// Replaces a file as a whole, so that there is never a part of it.
pub fn replace(file: &Path, content: &impl Serialize) -> io::Result<()> {
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    // Another TUI may write at the same time.
    let new = file.with_extension(format!("{}.new", std::process::id()));
    let write = || {
        let mut opened = File::create(&new)?;
        opened.write_all(&serde_json::to_vec(content)?)?;
        opened.sync_all()?;
        fs::rename(&new, file)
    };
    write().inspect_err(|_| drop(fs::remove_file(&new)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{opened, press};
    use crate::panes::Pane;
    use crate::view::tests::{drag, sized};
    use choreographer_core::project::ProjectState;
    use ratatui::crossterm::event::{MouseButton, MouseEventKind};

    fn paths(directory: &tempfile::TempDir) -> Paths {
        Paths::in_directory(directory.path().join("home")).unwrap()
    }

    /// A TUI that has just started.
    fn start(paths: &Paths, project: i64) -> (App, Keeper) {
        let mut app = opened(ProjectState::Active, &[]);
        app.project.as_mut().unwrap().id = ProjectId(project);
        let mut keeper = Keeper::new(paths);
        keeper.update(&mut app);
        sized(&app, 200, 40);
        (app, keeper)
    }

    #[test]
    fn a_share_is_exact_in_the_same_terminal_and_grows_with_it() {
        let share = Share {
            columns: 47,
            of: 200,
        };
        assert_eq!([200, 100, 400].map(|width| share.at(width)), [47, 24, 94]);
        let odd = Share { columns: 9, of: 0 };
        assert_eq!(odd.at(80), 80);
    }

    #[test]
    fn every_project_finds_its_layout_at_the_next_start() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths(&directory);
        let (mut app, mut keeper) = start(&paths, 1);
        assert!(!paths.layouts().exists(), "nothing has changed");
        press(&mut app, '+');
        press(&mut app, '>');
        keeper.update(&mut app);

        let (mut again, mut other) = start(&paths, 1);
        assert_eq!(again.panes.layout(), app.panes.layout());
        assert_eq!(again.panes.widths(200), (54, 0));
        assert_eq!(start(&paths, 2).0.panes.layout(), PaneLayout::default());

        // The last change wins.
        press(&mut again, '-');
        other.update(&mut again);
        press(&mut app, '<');
        keeper.update(&mut app);
        let (last, _) = start(&paths, 1);
        assert_eq!(last.panes.layout(), app.panes.layout());
        assert_eq!(last.panes.focused(), Pane::Details, "the focus is visible");
        let files = fs::read_dir(paths.layouts()).unwrap();
        assert_eq!(files.count(), 1, "nothing else is left");
    }

    #[test]
    fn a_damaged_file_leads_to_the_normal_layout() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths(&directory);
        fs::create_dir_all(paths.layouts()).unwrap();
        let file = file(&paths.layouts(), ProjectId(1));
        for text in [
            "",
            "{\"tasks\":{\"colu",
            "[1]",
            "{\"tasks\":{\"columns\":-1,\"of\":9}}",
            "\u{0}",
        ] {
            fs::write(&file, text).unwrap();
            let (app, _) = start(&paths, 1);
            assert_eq!(app.panes.layout(), PaneLayout::default(), "{text}");
            assert_eq!(app.notice, None);
        }
        // Numbers without a meaning are no problem either.
        let odd = "{\"tasks\":{\"columns\":65535,\"of\":0},\"planner\":{\"columns\":0,\"of\":1}}";
        fs::write(&file, odd).unwrap();
        let (app, _) = start(&paths, 1);
        assert_eq!(app.panes.widths(120), (44, 34));
    }

    #[test]
    fn a_drag_is_written_at_its_end() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths(&directory);
        let (mut app, mut keeper) = start(&paths, 1);
        let button = MouseButton::Left;
        drag(&mut app, MouseEventKind::Down(button), (52, 20));
        for column in [60, 70] {
            drag(&mut app, MouseEventKind::Drag(button), (column, 20));
            keeper.update(&mut app);
            assert!(!paths.layouts().exists());
        }
        drag(&mut app, MouseEventKind::Up(button), (70, 20));
        keeper.update(&mut app);
        assert_eq!(start(&paths, 1).0.panes.widths(200).0, 70);
    }

    #[test]
    fn a_failure_is_only_reported_once() {
        let directory = tempfile::tempdir().unwrap();
        let paths = paths(&directory);
        fs::create_dir_all(paths.home()).unwrap();
        fs::write(paths.layouts(), "a file").unwrap();
        let (mut app, mut keeper) = start(&paths, 1);
        press(&mut app, '+');
        keeper.update(&mut app);
        assert!(app.notice.as_ref().unwrap().contains("not kept"));
        app.update(Message::Paste(String::new()));
        press(&mut app, '+');
        keeper.update(&mut app);
        assert_eq!(app.notice, None);
        assert_eq!(app.panes.widths(200).0, 56, "it still works");
    }
}
