//! Settings from `choreographer.toml` in a project and from the user's global file.

use crate::{Error, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::{Component, Path};

pub const PROJECT_FILE: &str = "choreographer.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlobalConfig {
    /// Workers and reviewers that may run at the same time in all projects together.
    pub max_workers: usize,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self { max_workers: 4 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectConfig {
    pub max_workers: usize,
    pub workspace: Workspace,
    pub checks: Checks,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            max_workers: 3,
            workspace: Workspace::default(),
            checks: Checks::default(),
        }
    }
}

/// How a worktree is prepared for a worker.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workspace {
    /// Files that git ignores but workers need, such as `.env`.
    pub copy: Vec<String>,
    /// Directories to clone with copy-on-write, such as `node_modules`.
    pub clone: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub setup: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Checks {
    pub commands: Vec<String>,
}

impl GlobalConfig {
    pub fn load(file: &Path) -> Result<Self> {
        let config: Self = read(file)?;
        require_workers(file, config.max_workers)?;
        Ok(config)
    }
}

impl ProjectConfig {
    /// Reads the settings from the user's own checkout. Never pass a worker's worktree:
    /// a worker could then change the commands that the daemon runs.
    pub fn load(project: &Path) -> Result<Self> {
        let file = project.join(PROJECT_FILE);
        let config: Self = read(&file)?;
        require_workers(&file, config.max_workers)?;
        for path in config.workspace.copy.iter().chain(&config.workspace.clone) {
            let inside = Path::new(path)
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
            if path.is_empty() || !inside {
                return Err(Error(format!(
                    "{}: \"{path}\" must be a relative path inside the project",
                    file.display()
                )));
            }
        }
        Ok(config)
    }

    /// Everything in the file that can run code, in a form the user can read. The user must
    /// trust this list before it is used. Environment variables count, because variables
    /// such as `PATH` decide which program runs.
    pub fn commands(&self) -> Vec<String> {
        let env = self.workspace.env.iter();
        env.map(|(name, value)| format!("env: {name}={value}"))
            .chain(self.workspace.setup.iter().map(|c| format!("setup: {c}")))
            .chain(self.checks.commands.iter().map(|c| format!("check: {c}")))
            .collect()
    }
}

/// Reads a settings file. A missing file means default settings.
fn read<T: DeserializeOwned + Default>(file: &Path) -> Result<T> {
    match std::fs::read_to_string(file) {
        Ok(text) => {
            toml::from_str(&text).map_err(|error| Error(format!("{}: {error}", file.display())))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(Error(format!("{}: {error}", file.display()))),
    }
}

fn require_workers(file: &Path, max_workers: usize) -> Result<()> {
    if max_workers == 0 {
        let message = "max_workers must be at least 1. Use `choreographer pause` to stop new work.";
        return Err(Error(format!("{}: {message}", file.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(text: &str) -> Result<ProjectConfig> {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join(PROJECT_FILE), text).unwrap();
        ProjectConfig::load(temp.path())
    }

    #[test]
    fn a_missing_file_means_default_settings() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            ProjectConfig::load(temp.path()).unwrap(),
            ProjectConfig::default()
        );
        let global = GlobalConfig::load(&temp.path().join("config.toml")).unwrap();
        assert_eq!(global, GlobalConfig::default());
    }

    #[test]
    fn everything_that_runs_code_needs_trust() {
        let config = load(
            r#"
            max_workers = 2
            [workspace]
            copy = [".env"]
            clone = ["node_modules"]
            env = { CARGO_INCREMENTAL = "0" }
            setup = ["npm install"]
            [checks]
            commands = ["npm test"]
            "#,
        )
        .unwrap();
        assert_eq!(config.max_workers, 2);
        assert_eq!(
            config.commands(),
            [
                "env: CARGO_INCREMENTAL=0",
                "setup: npm install",
                "check: npm test"
            ]
        );
    }

    #[test]
    fn mistakes_are_reported_instead_of_ignored() {
        let message = |text| load(text).unwrap_err().to_string();
        assert!(message("max_worker = 2").contains("max_worker"));
        assert!(message("max_workers = 0").contains("at least 1"));
    }

    #[test]
    fn copied_paths_cannot_leave_the_project() {
        for path in ["../secrets", "/etc", "a/../../b", ""] {
            let error = load(&format!("[workspace]\ncopy = [\"{path}\"]")).unwrap_err();
            assert!(error.to_string().contains("inside the project"), "{path}");
        }
    }
}
