//! Who resolves the conflicts of finished work with merged work, whether that goes on in the old
//! session, and what a new session is told.

use crate::agent::Agent;
use crate::config::{GlobalConfig, Provider};
use crate::reuse::CACHED_FOR;
use crate::server::State;
use crate::store::StoredAssignment;
use crate::{Result, approach};
use choreographer_core::assignment::{CONTINUE, Misfit, changes};
use choreographer_core::model::Effort;
use serde::{Deserialize, Serialize};

/// Shown in the output of the work.
pub const FRESH: &str = "A new session resolves the conflicts, because the old one is not cached \
any more and would have to be read again at the full price";

/// The same if the settings are the reason.
const CHOSEN: &str = "A new session resolves the conflicts, because your settings choose an agent \
for that";

/// The same when the agent of the task takes over again.
const BACK: &str = "A new session goes on with the agent of the task, because the old one belongs \
to the agent for conflicts";

/// Begins what only a new session is told, so it also shows whether that was done.
const FINISHED: &str = "This work is finished already. An earlier session did it, and you go on in \
its place.";

/// The agent from `[roles.conflicts]` that began to resolve conflicts. It is kept with the work,
/// because its session must not go on with another model if the settings change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolver {
    provider: Provider,
    model: Option<String>,
    effort: Option<Effort>,
}

impl Resolver {
    fn new(agent: Agent) -> Self {
        Self {
            provider: agent.provider,
            model: agent.model,
            effort: agent.effort,
        }
    }

    pub(crate) fn agent(&self, config: &GlobalConfig) -> Agent {
        Agent {
            provider: self.provider,
            program: config.program(self.provider).to_owned(),
            model: self.model.clone(),
            effort: self.effort,
            read_only: false,
        }
    }
}

/// Who does the next run of a worker.
#[derive(Debug, Default)]
pub(crate) struct Choice {
    /// Nothing means the agent of the task.
    pub(crate) resolver: Option<Resolver>,
    /// The session of the work, if there is one, belongs to another agent or is not worth going on
    /// with.
    pub(crate) is_new: bool,
}

impl State {
    /// Decides whether the agent for conflicts does the next run of this work. Changes nothing, so
    /// it also says whose limit counts.
    pub(crate) fn choose_resolver(&self, work: &StoredAssignment) -> Result<Choice> {
        let has_conflicts = conflicting_files(work).is_some();
        let set = self.conflicts_agent(work.project)?.map(Resolver::new);
        // A run that was cut off goes on, also if its work was just saved without conflicts.
        if let Some(own) = &work.resolver
            && work.session.is_some()
            && (has_conflicts || work.prompt.starts_with(CONTINUE))
        {
            let is_late = work.outdated && !self.is_cached(work)?;
            // Otherwise nobody could correct a model that does not exist.
            let is_corrected =
                set.as_ref() != Some(own) && self.store.last_work_failed(work.shown.id)?;
            if !is_late && !is_corrected {
                return Ok(Choice {
                    resolver: Some(own.clone()),
                    is_new: false,
                });
            }
        }
        // If the agent of the task has begun with the conflicts, it also ends that.
        let may_begin = work.outdated || work.session.is_none() || work.resolver.is_some();
        let resolver = set.filter(|_| has_conflicts && may_begin);
        Ok(Choice {
            is_new: resolver.is_some() || work.resolver.is_some(),
            resolver,
        })
    }

    fn is_cached(&self, work: &StoredAssignment) -> Result<bool> {
        let Some(session) = &work.session else {
            return Ok(true);
        };
        let ended_at = self.store.session_ended_at(session)?;
        Ok(ended_at.is_none_or(|at| (self.clock)() * 1000 - at < CACHED_FOR))
    }

    /// Prepares a run that starts because finished work does not fit, or that another agent did
    /// not begin. If it leaves an old session behind, returns why. What the worker has to know
    /// becomes part of its message, so that it is still there if the run is cut off.
    pub(crate) fn prepare_misfit(
        &mut self,
        work: &mut StoredAssignment,
        choice: Choice,
    ) -> Result<Option<&'static str>> {
        if !work.outdated && !choice.is_new {
            return Ok(None);
        }
        let id = work.shown.id;
        let is_late =
            work.outdated && conflicting_files(work).is_some() && !self.is_cached(work)?;
        let reason = match (&choice.resolver, &work.resolver) {
            // A late session of the task's agent would also have been left for the settings.
            (Some(_), None) => Some(CHOSEN),
            _ if is_late => Some(FRESH),
            (Some(_), Some(_)) if choice.is_new => Some(CHOSEN),
            (None, Some(_)) => Some(BACK),
            _ => None,
        };
        let had_session = work.session.is_some();
        if reason.is_some() {
            work.session = None;
        }
        let requests = self.store.requested_changes(id)?;
        let is_back = choice.resolver.is_none() && work.resolver.is_some();
        let prompt = message(work, &requests, is_back);
        if reason.is_some() {
            self.store
                .begin_session(id, &prompt, choice.resolver.as_ref())?;
            work.resolver = choice.resolver;
        } else if prompt != work.prompt {
            self.store.set_message(id, &prompt)?;
        }
        work.prompt = prompt;
        Ok(reason.filter(|_| had_session))
    }
}

fn conflicting_files(work: &StoredAssignment) -> Option<&[String]> {
    match work.compared.as_ref()?.misfit()? {
        Misfit::Conflicts(files) => Some(files),
        Misfit::Check { .. } => None,
    }
}

/// The message of the worker with everything that belongs to it. Safe to repeat. `is_back` says
/// that the agent of the task takes over from the one for conflicts.
fn message(work: &StoredAssignment, requests: &[String], is_back: bool) -> String {
    let mut parts = vec![work.prompt.clone()];
    if work.session.is_none() && !work.prompt.contains(FINISHED) {
        let known = match conflicting_files(work) {
            Some(files) => for_conflicts(work, files, requests),
            None if is_back => for_other_changes(work, requests),
            None => None,
        };
        parts.splice(0..0, known);
    }
    let note = work.compared.as_ref().and_then(|known| known.note.clone());
    parts.extend(note.filter(|note| !work.prompt.contains(note)));
    parts.join("\n\n")
}

/// The commit that a worker handed in. Nothing if no worker has done this work before.
fn finished_commit(work: &StoredAssignment) -> Option<&str> {
    let commit = work.commit.as_deref()?;
    (work.merges.as_deref() != Some(commit)).then_some(commit)
}

/// What a new session has to know to resolve conflicts.
fn for_conflicts(work: &StoredAssignment, files: &[String], requests: &[String]) -> Option<String> {
    let commit = finished_commit(work)?;
    let mut parts = vec![format!(
        "{FINISHED} Only conflicts with other merged work are left."
    )];
    parts.extend(summary(work));
    parts.extend(requests.iter().map(|request| earlier_request(request)));
    parts.push(format!(
        "The files with conflicts:\n\n{}",
        approach::listed_files(files)
    ));
    parts.push(commands(commit, true));
    parts.push(
        "Do not do the task again. Only resolve the conflicts, and keep both changes. The user \
         reviews the summary that you hand in, so describe the whole work in it and not only the \
         conflicts."
            .into(),
    );
    Some(parts.join("\n\n"))
}

/// What a new session has to know to change finished work for another reason. The reason follows.
fn for_other_changes(work: &StoredAssignment, requests: &[String]) -> Option<String> {
    let commit = finished_commit(work)?;
    let mut parts = vec![format!(
        "{FINISHED} Now it needs a change, and what that is follows below."
    )];
    parts.extend(summary(work));
    let earlier = requests.iter();
    // The newest one can be what has to be done now.
    let decided = work.shown.work_decisions.last().map(|one| &one.by);
    let is_new = |request: &str| {
        let mut told = [None, decided].into_iter();
        told.any(|by| work.prompt.contains(&changes(request, by)))
    };
    let earlier = earlier.filter(|request| !is_new(request));
    parts.extend(earlier.map(|request| earlier_request(request)));
    parts.push(commands(commit, work.outdated));
    parts.push(
        "Do not do the task again. Only make the change that is needed now, and keep the rest of \
         the work. The user reviews the summary that you hand in, so describe the whole work in \
         it and not only this change."
            .into(),
    );
    Some(parts.join("\n\n"))
}

fn summary(work: &StoredAssignment) -> Option<String> {
    let summary = work.shown.summary.as_ref()?;
    let mut text = format!("The summary of the finished work:\n\n{summary}\n\nEnd of the summary.");
    if let Some(decision) = &work.shown.decision {
        text += &format!(
            "\n\nThe decision that was handed in with it:\n\n{decision}\n\nEnd of the decision. Hand it \
             in again as long as it is right, because it is lost otherwise."
        );
    }
    Some(text)
}

fn earlier_request(request: &str) -> String {
    format!(
        "A review of an earlier version requested this, so keep what was done for it:\n\n{request}"
    )
}

/// `is_applied_again` says that the files are on top of what was merged since.
fn commands(commit: &str, is_applied_again: bool) -> String {
    let mut text = format!(
        "The finished work is the commit {commit}. These commands show what you need:\n\n\
         - `git diff {commit}^ {commit}`: the finished work. Add `-- FILE` for one file."
    );
    if is_applied_again {
        text += &format!(
            "\n- `git log --oneline {commit}^..HEAD`: what was merged since.\n\
             - `git diff {commit}^ HEAD -- FILE`: how that changed a file.\n\
             - `git diff`: your files as they are now, with the finished work applied again."
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Reached;
    use crate::config::Provider;
    use crate::runs::Job;
    use crate::server::tests::state;
    use crate::store::By;
    use crate::store::{Compared, Owner};
    use choreographer_core::assignment::{AssignmentId, Fit, Found, Outcome, RunEnd};
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::question::{Answer, Part};
    use choreographer_core::usage::RunKind;

    /// The next run of work that did not fit, this long after its worker had handed it in.
    fn next_run(settings: &str, misfit: Misfit, passed: i64) -> (tempfile::TempDir, State, Job) {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        state.global.config = toml::from_str(settings).unwrap();
        let store = &mut state.store;
        let project = store.project_at(temp.path()).unwrap().id;
        let id = (store.add_task(project, "Title", "Text", Default::default())).unwrap();
        let owner = Owner::Assignment(id);
        store
            .set_session(owner, Provider::Claude, Some("old"))
            .unwrap();
        let mut hand_in = |commit: &str, end: &RunEnd, compared: Option<&Compared>| {
            let run = store.start_run(id, RunKind::Work).unwrap();
            store.set_run_session(run, Some("old")).unwrap();
            store.set_work(id, "base", commit, &[], compared).unwrap();
            let call = WorkerCall::SubmitWork {
                outcome: Outcome::Changed,
                summary: "It sorts by name".into(),
                commit_text: None,
                decision: None,
                tasks: Vec::new(),
            };
            store.end_run(run, end, Some(&call), None).unwrap();
            if commit == "one" {
                store
                    .review(id, "one", Some("Use fewer words"), By::User)
                    .unwrap();
            }
        };
        hand_in("one", &RunEnd::ForReview { by_agent: false }, None);
        let compared = Compared {
            integrated: "tip".into(),
            tree: None,
            fit: Fit::Misfit(misfit.clone()),
            checks: None,
            ..Compared::default()
        };
        let end = RunEnd::Outdated(Found::BeforeApproval, misfit);
        hand_in("two", &end, Some(&compared));
        let ended_at = store.session_ended_at("old").unwrap().unwrap();
        // The clock has seconds.
        state.clock = Box::new(move || (ended_at + passed) / 1000);
        let job = start(&mut state, id);
        (temp, state, job)
    }

    fn start(state: &mut State, id: AssignmentId) -> Job {
        let paths = state.paths.clone();
        let work = state.store.assignment(id).unwrap();
        let project = state.store.project(work.project).unwrap();
        state.job(&paths, project, work, Some(1)).unwrap()
    }

    fn conflict() -> Misfit {
        Misfit::Conflicts(vec!["src/a.rs".into()])
    }

    #[test]
    fn a_late_conflict_starts_a_new_session_that_knows_the_work() {
        let (_temp, state, job) = next_run("", conflict(), CACHED_FOR + 1000);
        assert_eq!(job.why_new, Some(FRESH));
        assert_eq!(job.assignment.session, None);
        let stored = state.store.assignment(job.assignment.shown.id).unwrap();
        assert_eq!(stored.session, None);
        // It is still there if the run is cut off.
        assert_eq!(stored.prompt, job.assignment.prompt);
        for part in [
            FINISHED,
            "It sorts by name",
            "Use fewer words",
            "- src/a.rs",
            "`git diff two^ two`",
            "conflict markers now: src/a.rs",
        ] {
            assert!(stored.prompt.contains(part), "{part}: {}", stored.prompt);
        }
        // The runs of the old session keep it, so they still count.
        assert!(state.store.session_ended_at("old").unwrap().is_some());
        assert_eq!(message(&stored, &[], false), stored.prompt);
    }

    #[test]
    fn other_runs_go_on_in_the_old_session() {
        for (misfit, passed) in [(conflict(), CACHED_FOR - 1000), (check(), 10 * CACHED_FOR)] {
            let (_temp, _state, job) = next_run("", misfit, passed);
            assert_eq!(job.why_new, None);
            assert_eq!(job.assignment.session.as_deref(), Some("old"));
            assert!(!job.assignment.prompt.contains(FINISHED));
        }
    }

    const SMALL: &str = "[claude]\nmodel = 'opus'\n[roles.conflicts]\nmodel = 'small'";

    fn check() -> Misfit {
        Misfit::Check {
            command: "make test".into(),
            output: "it failed".into(),
            alone: false,
        }
    }

    /// The model, the session and why it is a new one.
    fn used(job: &Job) -> (&str, Option<&str>, Option<&str>) {
        let model = job.context.agent.model.as_deref().unwrap();
        (model, job.assignment.session.as_deref(), job.why_new)
    }

    /// Hands in what the agent for conflicts made, in the session "new".
    fn resolved(state: &mut State, job: &Job, misfit: Option<Misfit>) {
        let (id, store) = (job.assignment.shown.id, &mut state.store);
        let compared = misfit.clone().map(|misfit| Compared {
            integrated: "tip".into(),
            tree: None,
            fit: Fit::Misfit(misfit),
            checks: None,
            ..Compared::default()
        });
        let (owner, run) = (job.context.owner, job.context.run);
        (store.set_session(owner, Provider::Claude, Some("new"))).unwrap();
        store.set_run_session(run, Some("new")).unwrap();
        store.set_base(id, "tip").unwrap();
        (store.set_work(id, "tip", "three", &[], compared.as_ref())).unwrap();
        let end = match misfit {
            Some(misfit) => RunEnd::Outdated(Found::BeforeApproval, misfit),
            None => RunEnd::ForReview { by_agent: false },
        };
        let call = WorkerCall::SubmitWork {
            outcome: Outcome::Changed,
            summary: "It sorts by name and date".into(),
            commit_text: None,
            decision: None,
            tasks: Vec::new(),
        };
        state.end_run(id, &end, Some(&call), None).unwrap();
    }

    #[test]
    fn the_chosen_agent_keeps_its_conflict_and_nothing_else() {
        let (temp, mut state, job) = next_run(SMALL, conflict(), 1000);
        let id = job.assignment.shown.id;
        assert_eq!(used(&job), ("small", None, Some(CHOSEN)));
        assert!(job.assignment.prompt.contains(FINISHED));

        // Its question is answered after a restart and with other settings.
        let owner = job.context.owner;
        (state
            .store
            .set_session(owner, Provider::Claude, Some("new")))
        .unwrap();
        state.store.set_base(id, "tip").unwrap();
        let question = WorkerCall::AskQuestion {
            parts: vec![Part::new("Which one?", &[])],
        };
        (state.end_run(id, &RunEnd::Asked, Some(&question), None)).unwrap();
        state.store = crate::store::Store::open(&temp.path().join("test.db")).unwrap();
        state.global.config = toml::from_str("claude.model = 'opus'").unwrap();
        let question = state.store.assignment(id).unwrap().shown.question.unwrap();
        let answers = [Answer::own("Both")];
        (state.store.answer(id, question.id, &answers, By::User)).unwrap();
        // The limit of the model that goes on counts.
        let own = job.assignment.resolver.as_ref().unwrap();
        let reached = Reached {
            resets_at: None,
            is_for_model: true,
        };
        let agent = own.agent(&state.global.config);
        state.limit_reached(&agent, reached).unwrap();
        let work = state.store.assignment(id).unwrap();
        assert!(state.waits_for_limit(&work).unwrap());
        let job = start(&mut state, id);
        assert_eq!(used(&job), ("small", Some("new"), None));

        // The agent of the task makes requested changes.
        resolved(&mut state, &job, None);
        state
            .store
            .review(id, "three", Some("Use tabs"), By::User)
            .unwrap();
        let job = start(&mut state, id);
        assert_eq!(used(&job), ("opus", None, Some(BACK)));
        let stored = state.store.assignment(id).unwrap();
        assert_eq!((&stored.session, &stored.resolver), (&None, &None));
        assert_eq!(stored.prompt, job.assignment.prompt);
        for part in [
            FINISHED,
            "It sorts by name and date",
            "keep what was done for it:\n\nUse fewer words",
            "`git diff three^ three`",
        ] {
            assert!(stored.prompt.contains(part), "{part}: {}", stored.prompt);
        }
        assert_eq!(stored.prompt.matches("Use tabs").count(), 1);
        assert!(!stored.prompt.contains("Only resolve the conflicts"));
    }

    #[test]
    fn a_further_conflict_stays_and_a_failed_check_goes_back() {
        for (misfit, expected) in [
            (conflict(), ("small", Some("new"), None)),
            (check(), ("opus", None, Some(BACK))),
        ] {
            let (_temp, mut state, job) = next_run(SMALL, conflict(), 1000);
            let id = job.assignment.shown.id;
            resolved(&mut state, &job, Some(misfit));
            let job = start(&mut state, id);
            assert_eq!(used(&job), expected);
            if expected.0 == "opus" {
                for part in [FINISHED, "`make test` fails", "it failed", "git log"] {
                    assert!(job.assignment.prompt.contains(part), "{part}");
                }
            }
        }
    }

    #[test]
    fn a_model_that_does_not_exist_can_be_corrected() {
        let (_temp, mut state, job) = next_run(SMALL, conflict(), 1000);
        let id = job.assignment.shown.id;
        let owner = job.context.owner;
        (state
            .store
            .set_session(owner, Provider::Claude, Some("new")))
        .unwrap();
        let end = RunEnd::Failed("no such model".into());
        state.end_run(id, &end, None, None).unwrap();
        state.store.retry(id).unwrap();
        state.global.config = toml::from_str(&SMALL.replace("small", "other")).unwrap();
        assert_eq!(used(&start(&mut state, id)), ("other", None, Some(CHOSEN)));
    }
}
