//! What connected agents can read about a project without changing anything. Git and files are read
//! without the state's lock.

mod asked;
mod changes;
mod checks;
mod drafts;
mod events;
mod files;
mod ideas;
mod overview;
#[cfg(test)]
mod tests;
mod worktree;

#[cfg(test)]
pub(crate) use asked::entry;
pub(crate) use asked::state_of;
pub(crate) use overview::cannot_start;

use crate::server::{Server, State};
use crate::snapshot::{Snapshot, Snapshots};
use crate::so_far::{Found, PATIENCE, Place, Source};
use crate::store::{AskedFilter, EventFilter, Owner, StoredAssignment, StoredProject};
use crate::supervise::Changes;
use crate::worktree::work_branch;
use crate::{Error, Result, repository, text};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::graph::listed;
use choreographer_core::protocol::{ReadCall, Reply};
use std::path::Path;
use std::time::Instant;

/// How many characters of the body one answer has at most.
const ANSWER: usize = 20_000;
/// How many characters of a title are shown.
const TITLE: usize = 100;

/// An answer that can be longer than what is sent at once.
struct Answer {
    /// What the body is about. It is short, and is repeated in each part.
    head: String,
    body: String,
}

impl Answer {
    /// The part of the body from the character `start`, and how to read on.
    fn part(&self, start: usize) -> Result<String> {
        let all = self.body.chars().count();
        if start > 0 && start >= all {
            return Err(Error(format!(
                "nothing is left at start: {start}, because the answer has {all} characters. \
                 Read it again without start"
            )));
        }
        let from = self.body.char_indices().nth(start).map_or(0, |(at, _)| at);
        let rest = &self.body[from..];
        let Some((most, _)) = rest.char_indices().nth(ANSWER) else {
            return Ok(format!("{}\n\n{rest}", self.head).trim_end().to_owned());
        };
        // Lines stay whole, unless they are very long.
        let end = rest[..most].rfind('\n').map(|at| at + 1);
        let end = end.filter(|end| *end > most / 2).unwrap_or(most);
        let part = &rest[..end];
        let next = start + part.chars().count();
        Ok(format!(
            "{}\n\n{}\n\n[Cut: these are the characters {start} to {next} of {all}. To read on, \
             call it again with the same parameters and start: {next}]",
            self.head,
            part.trim_end_matches('\n')
        ))
    }
}

/// A text in one line, with at most this many characters.
fn short(text: &str, most: usize) -> String {
    let text = text::clean(text);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(most) {
        None => text,
        Some(_) => text.chars().take(most - 1).chain(['\u{2026}']).collect(),
    }
}

/// What is known about work before its files are read.
struct Work {
    stored: StoredAssignment,
    now: Now,
    /// What happens to the finished work at this moment.
    checking: Option<&'static str>,
    has_checks: bool,
}

enum Now {
    /// It has changed nothing that is kept.
    Nothing,
    /// A run prepares or saves the files, so they can belong to other work.
    Moving,
    At(Source),
}

/// The files of work as they are now.
struct Files {
    source: Source,
    snapshots: Snapshots,
    files: Snapshot,
    /// If they are not in a worktree.
    commit: Option<String>,
}

impl Work {
    fn name(&self) -> String {
        let id = self.stored.shown.id.0;
        let title = short(&self.stored.shown.title, TITLE);
        let tasks: Vec<_> = self.stored.tasks.iter().map(|task| task.id).collect();
        match &*tasks {
            [] => format!("Assignment {id}: {title}"),
            [task] => format!("Assignment {id}, task {}: {title}", task.0),
            tasks => format!("Assignment {id}, tasks {}: {title}", listed(tasks)),
        }
    }

    /// Which version of the work the files are.
    fn version(&self, base: &str, commit: Option<&str>) -> String {
        let is_running = self.stored.shown.state == AssignmentState::Running;
        match commit {
            None => format!("unfinished work, as its files are now, based on commit {base}"),
            Some(commit) if is_running => {
                format!("commit {commit}, which is being checked now, based on commit {base}")
            }
            Some(commit) if self.stored.commit.as_deref() == Some(commit) => {
                format!("finished work, commit {commit}, based on commit {base}")
            }
            Some(commit) => format!(
                "unfinished work, saved as commit {commit}, based on commit {base}. No worker \
                 changes it at this moment"
            ),
        }
    }
}

fn is_moving(id: AssignmentId) -> Error {
    Error(format!(
        "the files of assignment {} are being prepared or saved at this moment. Try again shortly",
        id.0
    ))
}

impl Server {
    /// Answers a call that only reads, for an agent that the user connected.
    pub(crate) fn read_call(&self, path: &Path, call: ReadCall) -> Result<Reply> {
        let project = self.found(path)?;
        let (answer, start) = match call {
            ReadCall::ReadChanges {
                assignment,
                files,
                start,
            } => (self.read_changes(&project, assignment, &files)?, start),
            ReadCall::ReadChecks { assignment, start } => {
                (self.read_checks(&project, assignment)?, start)
            }
            ReadCall::ReadFiles {
                assignment,
                paths,
                from_line,
                to_line,
                start,
            } => {
                let lines = files::Lines::new(from_line, to_line)?;
                (self.read_files(&project, assignment, &paths, lines)?, start)
            }
            ReadCall::ReadQuestions {
                task,
                origin,
                state,
                start,
            } => {
                let wanted = AskedFilter {
                    task,
                    origin,
                    state,
                };
                (self.state().read_questions(&project, wanted)?, start)
            }
            ReadCall::ReadDecisions { before, start } => {
                (self.state().read_decisions(&project, before)?, start)
            }
            ReadCall::ListIdeas { state, start } => {
                (self.state().list_ideas(&project, state)?, start)
            }
            ReadCall::ReadIdea {
                idea,
                conversation,
                start,
            } => {
                let answer = self.state().whole_idea(&project, idea, conversation)?;
                (answer, start)
            }
            ReadCall::ReadIdeaHistory {
                idea,
                revision,
                start,
            } => (self.state().idea_history(&project, idea, revision)?, start),
            ReadCall::CompareIdeaRevisions {
                idea,
                from,
                to,
                start,
            } => {
                let answer = self.state().compared_revisions(&project, idea, from, to)?;
                (answer, start)
            }
            ReadCall::ReadEvents {
                cursor,
                kinds,
                task,
                idea,
            } => {
                let wanted = EventFilter { kinds, task, idea };
                let text = self.state().read_events(&project, cursor, wanted)?;
                return Ok(Reply::Text { text });
            }
            ReadCall::ReadOverview => {
                let text = self.state().overview(&project)?;
                return Ok(Reply::Text { text });
            }
        };
        let text = answer.part(start)?;
        Ok(Reply::Text { text })
    }

    /// Finds the files of work and gives them a name, without touching them.
    fn files_of(&self, project: &StoredProject, id: AssignmentId, source: Source) -> Result<Files> {
        let (directory, commit) = match &source.place {
            Place::Files(directory) => (directory, None),
            Place::Commit(name) => (&project.path, Some(commit_of(&project.path, name)?)),
        };
        let started = Instant::now();
        let gives_up = || started.elapsed() > PATIENCE;
        let place = format!("read-{}", uuid::Uuid::new_v4());
        let snapshots = Snapshots::begin(directory, self.paths.snapshots().join(place))?;
        let files = match &commit {
            None => snapshots.take(&gives_up)?,
            Some(commit) => snapshots.of(commit, &gives_up)?,
        };
        let files = files.ok_or_else(too_slow)?;
        self.still_at(project, id, &source)?;
        Ok(Files {
            source,
            snapshots,
            files,
            commit,
        })
    }

    /// Fails if the work has moved since. Its worktree can then belong to other work.
    fn still_at(&self, project: &StoredProject, id: AssignmentId, source: &Source) -> Result<()> {
        match self.state().work(project, id)?.now {
            Now::At(now) if now == *source => Ok(()),
            _ => Err(is_moving(id)),
        }
    }
}

fn too_slow() -> Error {
    Error("comparing the files takes too long".into())
}

/// The commit with this name, such as a branch.
fn commit_of(project: &Path, name: &str) -> Result<String> {
    let name = format!("{name}^{{commit}}");
    let commit = repository::git(project, &["rev-parse", "--verify", "--quiet", &name])?;
    commit.ok_or_else(|| {
        Error("the files of this work are not kept any more, only what was merged of it".into())
    })
}

impl State {
    /// Finds work for a connected agent, and where its files are now.
    fn work(&self, project: &StoredProject, id: AssignmentId) -> Result<Work> {
        let stored = self.assignment_of(project.id, id)?;
        let state = stored.shown.state;
        let now = match (self.changes_of(id)?, &stored.base, &stored.commit) {
            (Found::At(source), ..) => Now::At(source),
            _ if state == AssignmentState::Running => Now::Moving,
            (_, Some(base), Some(commit)) => Now::At(Source::finished(&stored, base, commit)),
            // Its branch stays.
            (_, Some(base), None) if state == AssignmentState::Cancelled => {
                Now::At(Source::finished(&stored, base, &work_branch(id)))
            }
            _ => Now::Nothing,
        };
        let active = self.runs.get(&Owner::Assignment(id));
        let checking = active.and_then(|active| match active.changes {
            Changes::Saved { .. } => Some("The project's checks run on it at this moment."),
            _ if active.merging || active.checking => Some(
                "It is being tried together with the merged work at this moment, and the \
                 project's checks can run for that.",
            ),
            _ => None,
        });
        let has_checks = match self.project_config(&project.path) {
            Ok(valid) => !valid.config.checks.commands.is_empty(),
            Err(_) => true,
        };
        Ok(Work {
            stored,
            now,
            checking,
            has_checks,
        })
    }
}
