//! Finds the settings for agents that belong to a repository. They could run code on the user's
//! computer without a question, for example as hooks, so no agent gets them. See
//! `docs/decisions/0001-controlling-claude.md` and `0002-controlling-codex.md`.

use super::Provider;
use crate::repository::git;
use crate::text;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const CLAUDE: &str = ".claude";
const LOCAL: &str = "settings.local.json";
const CODEX: &str = ".codex";

/// What of `.claude` cannot run code by itself. The files in [`TEXTS`] are looked at, and
/// [`LOCAL`] has a source of its own. Anything else counts as a setting, also what is new.
const HARMLESS: [&str; 4] = ["CLAUDE.md", "CLAUDE.local.md", "rules", LOCAL];
/// Texts for the agent, which can bring hooks and commands.
const TEXTS: [&str; 3] = ["skills", "commands", "agents"];

const MAX_DEPTH: usize = 8;
const MAX_BYTES: u64 = 1024 * 1024;

const FOR_CLAUDE: &str = "\n\nThe settings of this repository for Claude Code are switched off, \
    because they could run code. Some of its files are therefore not loaded for you, so read them \
    yourself, as far as they exist, and follow them as usual: before you begin, the AGENTS.md of \
    the repository if it has no CLAUDE.md, and before you work in another directory, the \
    CLAUDE.md or AGENTS.md there. Its skills and commands are in .claude/skills/*/SKILL.md and \
    .claude/commands. Read one when its description fits your task.";
const FOR_CODEX: &str = "\n\nThe settings of this repository for Codex are switched off, because \
    they could run code. Its AGENTS.md files are therefore not loaded for you, so read them \
    yourself, as far as they exist, and follow them as usual: the one of the repository before \
    you begin, and the one of another directory before you work there.";

/// Settings of a repository that an agent does not get. Each has the path that is the reason.
#[derive(Debug, Default, PartialEq)]
pub struct LeftOut {
    /// Claude's source `project`.
    pub project: Option<String>,
    /// Claude's source `local`. It is usually the user's own, and then it stays.
    pub local: Option<String>,
    /// Everything of the repository for Codex.
    pub codex: Option<String>,
    /// Where Codex could look up whether the user trusts the repository.
    pub checkouts: Vec<PathBuf>,
}

impl LeftOut {
    /// Looks at the worktree of an agent and at the user's checkout. In doubt, it finds something.
    pub fn find(provider: Provider, directory: &Path, project: &Path) -> Self {
        let mains = main_checkouts(directory, project);
        match provider {
            Provider::Claude => Self {
                project: of_project(directory, &mains),
                local: of_local(directory, &mains),
                ..Self::default()
            },
            Provider::Codex => {
                let own = directory.join(CODEX).symlink_metadata().is_ok();
                let tracked = || mains.iter().any(|main| is_tracked(main, &[CODEX]));
                let codex = (own || tracked()).then(|| CODEX.to_owned());
                let mut checkouts = Vec::new();
                if codex.is_some() {
                    checkouts.push(directory.to_owned());
                    checkouts.extend(mains);
                }
                Self {
                    codex,
                    checkouts,
                    ..Self::default()
                }
            }
        }
    }

    /// What the agent has to do itself, because its program does not load everything any more.
    pub fn instructions(&self) -> &'static str {
        match (&self.project, &self.codex) {
            (Some(_), _) => FOR_CLAUDE,
            (_, Some(_)) => FOR_CODEX,
            _ => "",
        }
    }

    /// Says it in the output of the run.
    pub fn note(&self) -> Option<String> {
        let found = [&self.project, &self.local, &self.codex];
        let found: Vec<_> = found.into_iter().flatten().map(String::as_str).collect();
        (!found.is_empty()).then(|| {
            text::target(&format!(
                "Leaves out this repository's own agent settings: {}",
                found.join(", ")
            ))
        })
    }
}

/// The project, and the checkout that its worktrees belong to if that is another one. Both programs
/// look there for some files and for the user's trust.
fn main_checkouts(directory: &Path, project: &Path) -> Vec<PathBuf> {
    let mut found = vec![project.to_owned()];
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let common = git(directory, &args).ok().flatten().map(PathBuf::from);
    if let Some(main) = common.as_deref().and_then(Path::parent)
        && main != project
    {
        found.push(main.to_owned());
    }
    found
}

/// Whether one of these paths, or something in them, belongs to the repository.
fn is_tracked(checkout: &Path, paths: &[&str]) -> bool {
    let patterns = paths.iter().map(|path| format!(":(top,icase){path}"));
    listed(checkout, patterns).is_none_or(|found| !found.is_empty())
}

/// The files of the repository that match, or `None` if git cannot tell.
fn listed(checkout: &Path, patterns: impl IntoIterator<Item = String>) -> Option<Vec<String>> {
    let patterns: Vec<_> = patterns.into_iter().collect();
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(patterns.iter().map(String::as_str));
    let found = git(checkout, &args).ok()??;
    let paths = found.split('\0').filter(|path| !path.is_empty());
    Some(paths.map(str::to_owned).collect())
}

fn of_local(directory: &Path, mains: &[PathBuf]) -> Option<String> {
    let file = Path::new(CLAUDE).join(LOCAL);
    let is_foreign = |main: &PathBuf| {
        // Tracked as a link, `.claude` leads to other files of the repository.
        let is_link = main.join(CLAUDE).is_symlink() && is_tracked(main, &[CLAUDE]);
        main.join(&file).symlink_metadata().is_ok()
            && (is_link || is_tracked(main, &[&file.to_string_lossy()]))
    };
    let found = directory.join(&file).symlink_metadata().is_ok() || mains.iter().any(is_foreign);
    found.then(|| file.display().to_string())
}

fn of_project(directory: &Path, mains: &[PathBuf]) -> Option<String> {
    let root = directory.join(CLAUDE);
    let shown = |path: &Path| {
        let path = path.strip_prefix(directory).unwrap_or(path);
        path.display().to_string()
    };
    if root.symlink_metadata().is_ok() {
        let Ok(entries) = fs::read_dir(&root) else {
            return Some(shown(&root));
        };
        for entry in entries {
            let Ok(entry) = entry else {
                return Some(shown(&root));
            };
            let name = entry.file_name();
            if !HARMLESS.iter().chain(&TEXTS).any(|known| name == *known) {
                return Some(shown(&entry.path()));
            }
        }
    }
    let mut places = BTreeSet::from([root.clone()]);
    if !root.join("skills").exists() {
        // Claude then takes those of the main checkout.
        places.extend(mains.iter().map(|main| main.join(CLAUDE)));
    }
    // Claude finds those of another directory when it works there.
    let nested = ["**/.claude", "**/.claude/**"].map(|glob| format!(":(top,icase,glob){glob}"));
    let Some(nested) = listed(directory, nested) else {
        return Some(shown(&root));
    };
    for path in nested {
        if path.contains(char::REPLACEMENT_CHARACTER) {
            return Some(path);
        }
        let mut place = PathBuf::new();
        for part in Path::new(&path) {
            place.push(part);
            if part.eq_ignore_ascii_case(CLAUDE) {
                places.insert(directory.join(&place));
            }
        }
    }
    let texts = places
        .iter()
        .flat_map(|place| TEXTS.map(|name| place.join(name)));
    let mut found = texts.filter_map(|path| running(&path, 0));
    found.next().map(|path| shown(&path))
}

/// The first file at a path that can run code when the agent only uses it. Follows links.
fn running(path: &Path, depth: usize) -> Option<PathBuf> {
    if path.symlink_metadata().is_err() {
        return None;
    }
    let found = || Some(path.to_owned());
    let Ok(metadata) = path.metadata() else {
        return found();
    };
    if metadata.is_dir() {
        // A skill with this directory is a plugin, which can have its hooks in other files.
        if depth > MAX_DEPTH || path.ends_with(".claude-plugin") {
            return found();
        }
        let Ok(entries) = fs::read_dir(path) else {
            return found();
        };
        for entry in entries {
            let Ok(entry) = entry else {
                return found();
            };
            if let Some(file) = running(&entry.path(), depth + 1) {
                return Some(file);
            }
        }
        return None;
    }
    let is_text = (path.extension()).is_some_and(|kind| kind.eq_ignore_ascii_case("md"));
    if !is_text {
        return None;
    }
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return found();
    }
    match fs::read(path) {
        Ok(text) if !can_run(&String::from_utf8_lossy(&text)) => None,
        _ => found(),
    }
}

/// Whether a skill, command or agent has hooks, servers or commands that run when it is loaded.
fn can_run(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let head = text.strip_prefix("---").unwrap_or_default();
    let head = head.split_once("\n---").map_or(head, |(head, _)| head);
    let has_key = ["hooks", "mcpServers"].iter().any(|key| {
        let mut places = head.match_indices(key);
        places.any(|(at, _)| {
            let rest = head[at + key.len()..].trim_start_matches(['"', '\'']);
            rest.trim_start().starts_with(':')
        })
    });
    // YAML can also write a key with escapes, or take it from an anchor.
    let mut anchors = head.match_indices(" &");
    let is_hidden = head.contains('\\')
        || anchors.any(|(at, sign)| !head[at + sign.len()..].starts_with(char::is_whitespace));
    // As in !`command`. In `println!`, it is only the end of a name.
    let mut commands = text.match_indices("!`");
    let has_command = text.contains("```!")
        || commands.any(|(at, _)| !text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
    has_key || is_hidden || has_command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::tests::{repository, run_git};

    const SKILL: &str = ".claude/skills/a/SKILL.md";

    fn write(root: &Path, file: &str, text: &str) {
        let file = root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// What is found in a worktree of a repository with these files.
    fn found(provider: Provider, files: &[(&str, &str)], own: &[&str]) -> LeftOut {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let (main, worktree) = (root.join("main"), root.join("worktree"));
        fs::create_dir(&main).unwrap();
        repository(&main);
        for (file, text) in files {
            write(&main, file, text);
        }
        // The user's own list of ignored files can contain `.claude`.
        run_git(&main, &["add", "--all", "--force"]);
        run_git(&main, &["commit", "--quiet", "--allow-empty", "-m", "a"]);
        let path = worktree.to_str().unwrap();
        run_git(&main, &["worktree", "add", "--quiet", "--detach", path]);
        for file in own {
            write(&main, file, "{}");
        }
        LeftOut::find(provider, &worktree, &main)
    }

    #[test]
    fn only_what_can_run_code_is_left_out_for_claude() {
        let project =
            |file: &str, text: &str| found(Provider::Claude, &[(file, text)], &[]).project;
        for (file, text) in [
            ("CLAUDE.md", "!`a`"),
            (".claude/rules/a.md", "text"),
            (SKILL, "---\ndescription: React hooks\n---\nUse `println!`."),
        ] {
            assert_eq!(project(file, text), None, "{file}: {text}");
        }
        for (file, text) in [
            (".claude/settings.json", "{}"),
            (".claude/something-new.json", "{}"),
            (SKILL, "---\nhooks:\n  Stop: []\n---\n"),
            (SKILL, "---\n\"hooks\" : {}\n---\n"),
            (SKILL, "---\n\"\\x68ooks\": {}\n---\n"),
            (SKILL, "Now: !`a`"),
            (".claude/commands/a.md", "```!\na\n```"),
            (".claude/skills/a/.claude-plugin/plugin.json", "{}"),
            ("part/.claude/skills/a/SKILL.md", "!`a`"),
        ] {
            assert!(project(file, text).is_some(), "{file}: {text}");
        }
    }

    #[test]
    fn local_settings_stay_only_if_they_are_the_users_own() {
        let local = ".claude/settings.local.json";
        let own = found(Provider::Claude, &[], &[local]);
        assert_eq!((own.note(), own), (None, LeftOut::default()));
        let foreign = found(Provider::Claude, &[(local, "{}")], &[]);
        assert_eq!(
            (foreign.project, foreign.local.as_deref()),
            (None, Some(local))
        );
    }

    #[test]
    fn codex_distrusts_the_worktree_and_the_checkout() {
        let config = ".codex/config.toml";
        let none = found(Provider::Codex, &[("AGENTS.md", "a")], &[config]);
        assert_eq!(none, LeftOut::default());
        let some = found(Provider::Codex, &[(config, "")], &[]);
        let names = some.checkouts.iter().map(|path| path.file_name().unwrap());
        assert!(names.eq(["worktree", "main"]));
        assert!(some.note().unwrap().ends_with("settings: .codex"));
    }
}
