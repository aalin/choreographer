//! Notices that a project has no instructions for agents, and asks the planner for some.

use crate::repository::git;
use crate::server::{Server, State};
use crate::store::StoredProject;
use crate::worktree::INTEGRATION;
use crate::{Error, Result};
use choreographer_core::model::Provider;
use choreographer_core::protocol::Event;
use std::path::Path;
use tracing::warn;

const AGENTS: &str = "AGENTS.md";
/// Codex does not read these.
const OF_CLAUDE: [&str; 2] = ["CLAUDE.md", ".claude/CLAUDE.md"];
/// With fewer files, there is little to describe.
const MIN_FILES: usize = 10;

/// What a look at the files of a commit has found.
pub(crate) struct Looked {
    commit: String,
    provider: Provider,
    missing: Option<Missing>,
}

/// The agents of the project get no instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Missing {
    /// Instructions that only Claude reads, if the provider is another one.
    of_claude: Option<&'static str>,
}

impl Missing {
    /// The message to the planner, in the user's name.
    fn request(self) -> String {
        let mut text = "This project has no AGENTS.md, so agents have to explore the code for \
            each task. Please propose one task that writes a short AGENTS.md from the code, with:\n\n\
            - a map of the code: where things are, and where changes begin\n\
            - the rules that apply to every change\n\
            - the commands for tests and other checks\n\
            - which documents to read for what\n\n\
            It should stay short, because every agent reads it at every step."
            .to_owned();
        if let Some(file) = self.of_claude {
            text += &format!(
                " There is already a {file}, which Codex does not read. The task has to make sure \
                 that both files do not contradict each other."
            );
        }
        text
    }
}

/// Reads from git whether the files of a commit lack instructions for agents.
fn look(project: &Path, commit: &str, provider: Provider) -> Result<Option<Missing>> {
    let list = |args: &[&str]| {
        let found = git(project, &[&["ls-tree", "-z", "--full-tree"], args].concat())?;
        found.ok_or_else(|| Error(format!("git could not list the files of {commit}")))
    };
    let mut known = vec!["-l", commit, "--", AGENTS];
    known.extend(OF_CLAUDE);
    let known = list(&known)?;
    // Each entry is "<mode> <type> <object> <size>\t<path>".
    let has = |file: &str| {
        known.split('\0').any(|entry| {
            entry.split_once('\t').is_some_and(|(about, path)| {
                let size = about.split_whitespace().last();
                path == file && size.and_then(|size| size.parse().ok()) > Some(0_u64)
            })
        })
    };
    let of_claude = OF_CLAUDE.into_iter().find(|file| has(file));
    if has(AGENTS) || provider == Provider::Claude && of_claude.is_some() {
        return Ok(None);
    }
    let files = list(&["-r", "--name-only", commit])?;
    let count = files.split('\0').filter(|file| !file.is_empty()).count();
    Ok((count >= MIN_FILES).then_some(Missing { of_claude }))
}

impl Server {
    /// Looks for instructions if the integration branch or the provider has changed. Nothing
    /// depends on the result, so a failure is only logged.
    pub(crate) fn look_for_instructions(&self, project: &StoredProject, integrated: Option<&str>) {
        if project.has_ended_hint {
            return;
        }
        if let Err(error) = self.try_look(project, integrated) {
            warn!(%error, project = project.id.0, "could not look for instructions");
            self.state().instructions.remove(&project.id);
        }
    }

    fn try_look(&self, project: &StoredProject, integrated: Option<&str>) -> Result<()> {
        let commit = match integrated {
            Some(commit) => Some(commit.to_owned()),
            // The first work creates the integration branch from this commit.
            None => git(&project.path, &["rev-parse", "--verify", "--quiet", "HEAD"])?,
        };
        let mut state = self.state();
        let provider = state.global.config.provider;
        let Some(commit) = commit else {
            state.instructions.remove(&project.id);
            return Ok(());
        };
        let known = state.instructions.get(&project.id);
        if known.is_some_and(|known| known.commit == commit && known.provider == provider) {
            return Ok(());
        }
        drop(state);
        let missing = look(&project.path, &commit, provider)?;
        let mut state = self.state();
        let looked = Looked {
            commit,
            provider,
            missing,
        };
        let before = state.instructions.insert(project.id, looked);
        if before.and_then(|before| before.missing).is_some() != missing.is_some() {
            state.announce(project.id)?;
        }
        Ok(())
    }
}

impl State {
    fn missing_instructions(&self, project: &StoredProject) -> Option<Missing> {
        let looked = self.instructions.get(&project.id)?;
        looked.missing.filter(|_| !project.has_ended_hint)
    }

    pub(crate) fn lacks_instructions(&self, project: &StoredProject) -> bool {
        self.missing_instructions(project).is_some()
    }

    /// Sends the request to the planner, which ends the hint.
    pub(crate) fn ask_for_instructions(&mut self, path: &Path) -> Result<()> {
        let project = self.locate(path)?;
        // A second click can arrive before the first one has removed the button.
        if project.has_ended_hint {
            return Ok(());
        }
        let missing = self.missing_instructions(&project).ok_or_else(|| {
            Error(format!(
                "{INTEGRATION} does not lack an {AGENTS} any more. Nothing was sent"
            ))
        })?;
        let message = self
            .store
            .ask_for_instructions(project.id, &missing.request())?;
        self.publish(project.id, Event::Chat { message });
        self.announce(project.id)
    }

    pub(crate) fn dismiss_instructions(&mut self, path: &Path) -> Result<()> {
        let project = self.locate(path)?;
        self.store.end_hint(project.id)?;
        self.announce(project.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::tests::{repository, run_git};
    use crate::server::tests::state;
    use crate::store::Store;
    use choreographer_core::protocol::Speaker;
    use std::fs;

    /// Creates a repository in which these files are committed, next to others.
    fn commit(project: &Path, files: &[(&str, &str)], others: usize) {
        fs::create_dir_all(project.join(".claude")).unwrap();
        repository(project);
        for index in 0..others {
            fs::write(project.join(format!("{index}.rs")), "x").unwrap();
        }
        for (file, text) in files {
            fs::write(project.join(file), text).unwrap();
        }
        run_git(project, &["add", "--force", "--all"]);
        run_git(
            project,
            &["commit", "--quiet", "--allow-empty", "--message", "files"],
        );
    }

    #[test]
    fn only_files_that_the_provider_reads_count() {
        let (claude, codex) = (Provider::Claude, Provider::Codex);
        let nothing = Some(Missing { of_claude: None });
        let unread = |file| {
            Some(Missing {
                of_claude: Some(file),
            })
        };
        type Case<'a> = (&'a [(&'a str, &'a str)], usize, Provider, Option<Missing>);
        let cases: [Case<'_>; 10] = [
            (&[], MIN_FILES, claude, nothing),
            (&[], MIN_FILES, codex, nothing),
            (&[], MIN_FILES - 1, claude, None),
            (&[("AGENTS.md", "x")], MIN_FILES, claude, None),
            (&[("AGENTS.md", "x")], MIN_FILES, codex, None),
            (&[("AGENTS.md", "")], MIN_FILES, codex, nothing),
            (&[("CLAUDE.md", "x")], MIN_FILES, claude, None),
            (&[("CLAUDE.md", "x")], MIN_FILES, codex, unread("CLAUDE.md")),
            (&[(".claude/CLAUDE.md", "x")], MIN_FILES, claude, None),
            (&[("CLAUDE.md", "")], MIN_FILES, claude, nothing),
        ];
        for (files, others, provider, expected) in cases {
            let temp = tempfile::tempdir().unwrap();
            commit(temp.path(), files, others);
            // Only what is committed counts.
            fs::write(temp.path().join("AGENTS.md"), "of the user").unwrap();
            let found = look(temp.path(), "HEAD", provider).unwrap();
            assert_eq!(found, expected, "{files:?}, {others}, {provider:?}");
        }
        assert!(look(tempfile::tempdir().unwrap().path(), "HEAD", claude).is_err());
        assert!(unread("CLAUDE.md").unwrap().request().contains("CLAUDE.md"));
    }

    #[test]
    fn both_answers_end_the_hint_for_good_and_asking_sends_one_message() {
        for asks in [true, false] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().canonicalize().unwrap();
            repository(&path);
            let (_paths, mut state) = state(&path);
            let id = state.store.project_at(&path).unwrap().id;
            let is_shown = |state: &State| {
                let project = state.store.project(id).unwrap();
                state.view(&project).unwrap().lacks_instructions
            };
            assert!(state.ask_for_instructions(&path).is_err());
            let looked = Looked {
                commit: "c".into(),
                provider: Provider::Claude,
                missing: Some(Missing { of_claude: None }),
            };
            state.instructions.insert(id, looked);
            assert!(is_shown(&state), "a refused message does not end the hint");

            if asks {
                state.ask_for_instructions(&path).unwrap();
                state.ask_for_instructions(&path).unwrap();
            } else {
                state.dismiss_instructions(&path).unwrap();
            }
            state.store = Store::open(&path.join("test.db")).unwrap();
            assert!(!is_shown(&state));
            let chat = state.store.chat(id, 10).unwrap();
            assert_eq!(chat.len(), usize::from(asks));
            assert!(chat.iter().all(|message| message.speaker == Speaker::User));
        }
    }
}
