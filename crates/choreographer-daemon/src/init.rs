//! Writing a first `choreographer.toml` for a project, with the settings that fit its files.

use crate::config::PROJECT_FILE;
use crate::repository::git;
use crate::{Error, Result};
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The file that was written, and the checks that were recognised for it.
#[derive(Debug, PartialEq)]
pub struct Created {
    pub path: PathBuf,
    pub checks: Vec<&'static str>,
}

/// The file with every setting. Lines that begin with `#` followed by a setting are commented out.
/// `{workspace_clone}` and `{checks}` are replaced by the lines that depend on the project.
const TEMPLATE: &str = r##"# Settings of Choreographer for this project. All of them are optional.
# A line that begins with "#" has no effect. To use a setting that is commented
# out, remove the "#" in front of it.

max_workers = 3                 # agents that work at the same time
#main_branch = "main"           # example. Default: found out from git

[workspace]                     # how the folder of a worker is prepared
# Files that git ignores but workers need. Only add what workers may see.
#copy = [".env"]
{workspace_clone}
# Environment variables for workers, for example.
#env = { NODE_ENV = "test" }
# Commands that run once in a new folder of a worker, for example.
#setup = ["npm install"]

{checks}

# Files in the repository that a command builds from others, for example. Conflicts in
# them are solved by running it again. All three lines are needed.
#[generated]
#paths = ["dist"]
#command = "npm run build"

[review]                        # when you review work, even if an agent could
#always_human = false           # true: you review all work
#human_paths = ["migrations/"]  # example: changes to these files are reviewed by you

[commits]                       # the messages of the commits that Choreographer makes
message = "title"               # "title", "short" or "full": how long they are
#task_line = false             # true: "Choreographer-Task: 84" at the end

[limits]                        # when a run is stopped, and then the user can retry it
#idle_minutes = 60             # minutes without any output from the agent
#run_minutes = 120             # example. Default: no limit
#finish_seconds = 10           # seconds an agent may stay open after its last turn
#cost_usd = 5.0                # example: money per run. Has no effect with Codex
"##;

/// The lines of `[checks]`. The commands run on finished work, so they must pass on the current
/// code, or finished work goes back to its worker.
fn checks_section(recognised: &[&str]) -> String {
    let mut text = String::from("[checks]\n");
    if recognised.is_empty() {
        text.push_str("# Commands that run on finished work, for example. They must pass on the\n");
        text.push_str("# current code, or finished work goes back to its worker.\n");
        text.push_str("#commands = [\"npm test\"]\n");
    } else {
        text.push_str(
            "# Commands that run on finished work. They were guessed from the files of\n",
        );
        text.push_str(
            "# this project. They must pass on the current code, or finished work goes\n",
        );
        text.push_str("# back to its worker.\n");
        let line = format!("commands = {}\n", quoted_list(recognised));
        text.push_str(&line);
    }
    text
}

/// The line for `clone` under `[workspace]`.
fn clone_line(recognised: &[&str]) -> String {
    if recognised.is_empty() {
        "#clone = [\"node_modules\"]    # example: directories to clone without extra disk space\n"
            .to_owned()
    } else {
        format!(
            "clone = {}              # directories to clone without using extra disk space\n",
            quoted_list(recognised)
        )
    }
}

fn quoted_list(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("\"{item}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

/// What the files in the root of a project suggest.
#[derive(Debug, Default, PartialEq)]
struct Found {
    clone: Vec<&'static str>,
    commands: Vec<&'static str>,
}

/// Looks only at files in `root`, and runs nothing.
fn recognise(root: &Path) -> Found {
    let mut found = Found::default();
    if root.join("Cargo.toml").is_file() {
        found.clone.push("target");
        found.commands.push("cargo test");
    }
    if root.join("package.json").is_file() {
        found.clone.push("node_modules");
        if let Some(command) = package_test(root) {
            found.commands.push(command);
        }
    }
    if root.join("Gemfile").is_file() {
        if root.join("spec").is_dir() {
            found.commands.push("bundle exec rspec");
        } else if root.join("bin/rails").is_file() {
            found.commands.push("bin/rails test");
        }
    }
    if root.join("go.mod").is_file() {
        found.commands.push("go test ./...");
    }
    if root.join("pyproject.toml").is_file() && root.join("tests").is_dir() {
        found.commands.push("pytest");
    }
    found
}

/// The command for the `test` script of `package.json`, if it is not npm's placeholder.
fn package_test(root: &Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(root.join("package.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let test = json.get("scripts")?.get("test")?.as_str()?;
    if test.contains("no test specified") {
        return None;
    }
    let lock = |name: &str| root.join(name).is_file();
    Some(if lock("pnpm-lock.yaml") {
        "pnpm test"
    } else if lock("yarn.lock") {
        "yarn test"
    } else if lock("bun.lock") || lock("bun.lockb") {
        "bun run test"
    } else {
        "npm test"
    })
}

/// Writes `choreographer.toml` in the root of the git repository that contains `directory`.
/// An existing file is never changed.
pub fn init(directory: &Path) -> Result<Created> {
    let root = git(directory, &["rev-parse", "--show-toplevel"])?.ok_or_else(|| {
        Error(format!(
            "{} is not in a git repository. Run `git init` first.",
            directory.display()
        ))
    })?;
    let root = PathBuf::from(root);
    let found = recognise(&root);
    let clone = clone_line(&found.clone);
    let checks = checks_section(&found.commands);
    let text = TEMPLATE
        .replace("{workspace_clone}\n", &clone)
        .replace("{checks}\n", &checks);
    let path = root.join(PROJECT_FILE);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => Error(format!(
                "{} already exists, and Choreographer does not change it",
                path.display()
            )),
            _ => Error(format!("could not create {}: {error}", path.display())),
        })?;
    file.write_all(text.as_bytes())
        .map_err(|error| Error(format!("could not write {}: {error}", path.display())))?;
    Ok(Created {
        path,
        checks: found.commands,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Checks, Commits, Limits, ProjectConfig, Review, Workspace};
    use crate::repository::tests::run_git;

    /// A git repository with `files`. A path that ends with `/` is a directory.
    fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        run_git(temp.path(), &["init"]);
        for (path, content) in files {
            let full = temp.path().join(path);
            if path.ends_with('/') {
                std::fs::create_dir_all(full).unwrap();
            } else {
                std::fs::create_dir_all(full.parent().unwrap()).unwrap();
                std::fs::write(full, content).unwrap();
            }
        }
        temp
    }

    /// Makes every commented-out setting active, as a user does by removing its `#`.
    fn uncomment(text: &str) -> String {
        let lines: Vec<&str> = text
            .lines()
            .map(|line| match line.strip_prefix('#') {
                Some(rest) if !rest.is_empty() && !rest.starts_with(' ') => rest,
                _ => line,
            })
            .collect();
        lines.join("\n")
    }

    /// The name of the setting on a line, active or commented out.
    fn setting_of(line: &str) -> Option<&str> {
        let body = line.strip_prefix('#').unwrap_or(line);
        body.split_once(" = ").map(|(key, _)| key)
    }

    #[test]
    fn nothing_recognised_loads_as_defaults() {
        let temp = repository(&[]);
        let created = init(temp.path()).unwrap();
        assert!(created.checks.is_empty());
        assert_eq!(
            ProjectConfig::load(temp.path()).unwrap(),
            ProjectConfig::default()
        );
    }

    #[test]
    fn cargo_project_only_changes_clone_and_commands() {
        let temp = repository(&[("Cargo.toml", "[package]\n")]);
        let created = init(temp.path()).unwrap();
        assert_eq!(created.checks, ["cargo test"]);
        let mut expected = ProjectConfig::default();
        expected.workspace.clone = vec!["target".to_owned()];
        expected.checks.commands = vec!["cargo test".to_owned()];
        assert_eq!(ProjectConfig::load(temp.path()).unwrap(), expected);
    }

    #[test]
    fn every_setting_is_listed_and_loads_when_uncommented() {
        // Adding a setting to these types breaks this pattern, so the list below must grow too.
        let ProjectConfig {
            max_workers: _,
            main_branch: _,
            // Not in the file, because the TUI gives the user the line for it.
            theme: _,
            // The same, in the window for permissions.
            mcp: _,
            // Only in docs/settings.md, because most projects use the user's agents.
            roles: _,
            workspace:
                Workspace {
                    copy: _,
                    clone: _,
                    env: _,
                    setup: _,
                },
            checks: Checks { commands: _ },
            generated: _,
            review:
                Review {
                    always_human: _,
                    human_paths: _,
                },
            commits:
                Commits {
                    message: _,
                    task_line: _,
                },
            limits:
                Limits {
                    idle_minutes: _,
                    run_minutes: _,
                    finish_seconds: _,
                    cost_usd: _,
                },
        } = ProjectConfig::default();
        let keys = [
            "max_workers",
            "main_branch",
            "copy",
            "clone",
            "env",
            "setup",
            "commands",
            "paths",
            "command",
            "always_human",
            "human_paths",
            "message",
            "task_line",
            "idle_minutes",
            "run_minutes",
            "finish_seconds",
            "cost_usd",
        ];
        for files in [&[][..], &[("Cargo.toml", "")][..]] {
            let temp = repository(files);
            init(temp.path()).unwrap();
            let text = std::fs::read_to_string(temp.path().join(PROJECT_FILE)).unwrap();
            for key in keys {
                assert!(
                    text.lines().any(|line| setting_of(line) == Some(key)),
                    "{key} is missing"
                );
            }
            // The only section that is commented out, because its settings belong together.
            let text = uncomment(&text).replace("#[generated]", "[generated]");
            std::fs::write(temp.path().join(PROJECT_FILE), text).unwrap();
            ProjectConfig::load(temp.path()).unwrap();
        }
    }

    #[test]
    fn existing_file_is_kept() {
        let temp = repository(&[("choreographer.toml", "max_workers = 5\n")]);
        let error = init(temp.path()).unwrap_err().to_string();
        // git reports the canonical path, which differs from the tempdir path on macOS.
        let path = temp.path().canonicalize().unwrap().join(PROJECT_FILE);
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert_eq!(std::fs::read_to_string(path).unwrap(), "max_workers = 5\n");
    }

    #[test]
    fn checks_are_recognised_from_the_root_files() {
        /// The files of a project, the clone directories and the commands that are expected.
        type Case = (
            &'static [(&'static str, &'static str)],
            &'static [&'static str],
            &'static [&'static str],
        );
        let cases: [Case; 7] = [
            (
                &[(
                    "package.json",
                    r#"{"scripts": {"test": "echo \"Error: no test specified\" && exit 1"}}"#,
                )],
                &["node_modules"],
                &[],
            ),
            (
                &[
                    ("Cargo.toml", ""),
                    ("package.json", r#"{"scripts": {"test": "vitest"}}"#),
                    ("pnpm-lock.yaml", ""),
                ],
                &["target", "node_modules"],
                &["cargo test", "pnpm test"],
            ),
            (
                &[
                    ("package.json", r#"{"scripts": {"test": "jest"}}"#),
                    ("yarn.lock", ""),
                ],
                &["node_modules"],
                &["yarn test"],
            ),
            (&[("package.json", "{")], &["node_modules"], &[]),
            (
                &[("Gemfile", ""), ("spec/", "")],
                &[],
                &["bundle exec rspec"],
            ),
            (
                &[("Gemfile", ""), ("bin/rails", "")],
                &[],
                &["bin/rails test"],
            ),
            (
                &[("go.mod", ""), ("pyproject.toml", ""), ("tests/", "")],
                &[],
                &["go test ./...", "pytest"],
            ),
        ];
        for (files, clone, commands) in cases {
            let temp = repository(files);
            let found = recognise(temp.path());
            assert_eq!(found.clone, clone, "clone for {files:?}");
            assert_eq!(found.commands, commands, "commands for {files:?}");
        }
    }
}
