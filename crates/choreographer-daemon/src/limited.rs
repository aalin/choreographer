//! Waiting for the limit of a provider. A report stops new runs with that provider until the limit
//! resets, and `reconcile` starts them again, because it runs every few seconds. A program that
//! cannot be used stops them in the same way, and is tried again from time to time.

use crate::agent::{Agent, Reached, Role, Unusable};
use crate::server::State;
use crate::store::{Owner, StoredAssignment};
use crate::{Result, supervise};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::graph::TaskId;
use choreographer_core::model::Provider;
use choreographer_core::project::{Project, ProjectId, ProjectState};
use choreographer_core::reached::{Held, Stops, Wait};
use choreographer_core::scheduler;
use jiff::tz::TimeZone;
use tracing::info;

/// The time in seconds since the Unix epoch. Tests set it.
pub(crate) type Clock = Box<dyn Fn() -> i64 + Send>;

pub(crate) fn clock() -> Clock {
    Box::new(|| supervise::now() / 1000)
}

impl State {
    /// What this agent has to wait for, if a limit is reached.
    pub(crate) fn limit_on(&self, agent: &Agent) -> Result<Option<Wait>> {
        let waits = self.store.limit_waits(agent.provider)?;
        Ok(waits.of(agent.model.as_deref(), (self.clock)()).cloned())
    }

    /// Keeps that a limit is reached. The report does not say which other models a limit of one
    /// model stops, so it counts for this setting. Another one finds out itself.
    pub(crate) fn limit_reached(&mut self, agent: &Agent, reached: Reached) -> Result<()> {
        let stops = match reached.is_for_model {
            true => Stops::Model(agent.model.clone()),
            false => Stops::Everything,
        };
        let mut waits = self.store.limit_waits(agent.provider)?;
        if waits.add(stops, reached.resets_at, (self.clock)()) {
            info!(provider = agent.provider.as_str(), ?waits, "limit reached");
            self.store.set_limit_waits(agent.provider, &waits)?;
            self.announce_changes();
        }
        Ok(())
    }

    /// Keeps that the program of this agent cannot be used, and tells the user once how to solve it.
    pub(crate) fn cannot_use(
        &mut self,
        project: ProjectId,
        agent: &Agent,
        why: &Unusable,
    ) -> Result<()> {
        let advice = agent.advice(why);
        let mut waits = self.store.limit_waits(agent.provider)?;
        if waits.add_problem(advice.short, (self.clock)()) {
            self.store.set_limit_waits(agent.provider, &waits)?;
            self.log(project, &advice.long)?;
            self.announce_changes();
        }
        Ok(())
    }

    /// Forgets all reached limits. The caller has to reconcile, which starts the work.
    pub(crate) fn try_now(&mut self, project: ProjectId) -> Result<()> {
        for provider in [Provider::Claude, Provider::Codex] {
            self.store.set_limit_waits(provider, &Default::default())?;
        }
        self.log(project, "You let the waiting work try again")?;
        self.announce_changes();
        Ok(())
    }

    /// The agent that would work on this now, or review it.
    fn agent_for(&self, work: &StoredAssignment) -> Result<Agent> {
        if work.shown.state == AssignmentState::Reviewing {
            return self.agent(work.project, Role::Reviewer, None);
        }
        if let Some(resolver) = self.choose_resolver(work)?.resolver {
            return Ok(resolver.agent(&self.global.config));
        }
        let tasks: Vec<_> = work.tasks.iter().map(|task| task.id).collect();
        self.worker_for(work.project, &tasks)
    }

    fn worker_for(&self, project: ProjectId, tasks: &[TaskId]) -> Result<Agent> {
        let (chosen, _) = self.find_model(project, tasks)?;
        self.agent(project, Role::Worker, chosen.as_ref())
    }

    /// Whether this work has to wait for a limit, also if it was only interrupted for a message.
    pub(crate) fn waits_for_limit(&self, work: &StoredAssignment) -> Result<bool> {
        Ok(self.limit_on(&self.agent_for(work)?)?.is_some())
    }

    /// What the history says when a run ends because of a limit.
    pub(crate) fn limit_message(&self, project: ProjectId, id: AssignmentId) -> Result<String> {
        let view = self.view(&self.store.project(project)?)?;
        let limit = view.limit_of_work(id);
        Ok(limit.unwrap_or("Usage limit reached").to_owned())
    }

    /// What does not start in this project because a limit is reached. Everything that starts agents
    /// asks this, so the clients show exactly what waits.
    pub(crate) fn held_by_limits(&self, project: &Project) -> Result<Vec<Held>> {
        let now = (self.clock)();
        let providers = [Provider::Claude, Provider::Codex].into_iter();
        let waits = providers.map(|provider| Ok((provider, self.store.limit_waits(provider)?)));
        let waits = waits.collect::<Result<Vec<_>>>()?;
        let mut waits = waits.iter().flat_map(|(_, waits)| &waits.0);
        // Nearly always, so this costs nothing.
        if !waits.any(|wait| wait.until > now) || project.state == ProjectState::Stopped {
            return Ok(Vec::new());
        }
        let id = project.id;
        let zone = TimeZone::system();
        let mut all: Vec<Held> = Vec::new();
        let mut hold = |agent: &Agent, add: &dyn Fn(&mut Held)| -> Result<()> {
            let Some(wait) = self.limit_on(agent)? else {
                return Ok(());
            };
            let text = wait.text(agent.provider, now, &zone);
            match all.iter_mut().find(|held| held.text == text) {
                Some(held) => add(held),
                None => {
                    let mut held = Held::new(text);
                    add(&mut held);
                    all.push(held);
                }
            }
            Ok(())
        };
        let is_idle = |owner| !self.runs.contains_key(&owner);
        for work in self.store.assignments(id)? {
            let shown = &work.shown;
            let waits = matches!(
                shown.state,
                AssignmentState::Queued | AssignmentState::Reviewing
            );
            if waits && shown.pause.is_none() && is_idle(Owner::Assignment(shown.id)) {
                hold(&self.agent_for(&work)?, &|held| held.work.push(shown.id))?;
            }
        }
        let (_, graph) = self.store.graph(id)?;
        for task in scheduler::startable(&graph, &self.store.work_states(id)?) {
            let tasks: Vec<_> = graph.together(task).iter().map(|task| task.id).collect();
            let agent = self.worker_for(id, &tasks)?;
            hold(&agent, &|held| held.tasks.push(task))?;
        }
        if is_idle(Owner::Planner(id)) && self.planner_has_work(id, project.max_workers)? {
            let agent = self.agent(id, Role::Planner, None)?;
            hold(&agent, &|held| held.planner = true)?;
        }
        for idea in self.store.waiting_ideas(id)? {
            if is_idle(Owner::Idea(idea)) {
                let agent = self.agent(id, Role::Idea, None)?;
                hold(&agent, &|held| held.ideas.push(idea))?;
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Roles;
    use crate::pause::tests::Work;
    use crate::store::{Change, Store};
    use choreographer_core::assignment::{CONTINUE, RunEnd};
    use choreographer_core::graph::{Author, Edit};
    use choreographer_core::protocol::Speaker;

    const NOW: i64 = 1_798_680_000;
    const RESET: i64 = 1_798_694_400;

    fn set_time(state: &mut State, now: i64) {
        state.clock = Box::new(move || now);
    }

    /// Lets the general provider report a limit now.
    fn report(state: &mut State, now: i64, resets_at: Option<i64>) {
        set_time(state, now);
        let agent = (state.global.config).agent(&Roles::default(), Role::Worker, None);
        let reached = Reached {
            resets_at,
            is_for_model: false,
        };
        state.limit_reached(&agent, reached).unwrap();
    }

    #[test]
    fn work_waits_for_the_reset_and_then_goes_on() {
        let mut work = Work::new();
        let owner = Owner::Assignment(work.id);
        work.start().unwrap();
        let store = &mut work.state.store;
        (store.set_session(owner, Provider::Claude, Some("s"))).unwrap();
        // More often than work may crash.
        for round in 0..5 {
            let now = NOW + round * 100_000;
            report(&mut work.state, now, Some(RESET + round * 100_000));
            work.end(&RunEnd::LimitReached, None);
            assert_eq!(work.now(), (AssignmentState::Queued, false));
            let history = work.history();
            let last = history.last().unwrap();
            assert!(last.contains("Claude limit reached, continues at"));
            // It is still there after a restart.
            work.state.store = Store::open(&work.temp.path().join("test.db")).unwrap();
            set_time(&mut work.state, RESET + round * 100_000 - 1);
            assert_eq!(work.start(), None);
            set_time(&mut work.state, RESET + round * 100_000);
            assert!(work.start().unwrap().starts_with(CONTINUE));
        }
        let stored = work.state.store.assignment(work.id).unwrap();
        assert_eq!(stored.session.as_deref(), Some("s"));

        // A review goes on as a review.
        work.end(&RunEnd::ForReview { by_agent: true }, None);
        work.start().unwrap();
        let now = RESET + 1_000_000;
        report(&mut work.state, now, None);
        work.end(&RunEnd::LimitReached, None);
        assert_eq!(work.now(), (AssignmentState::Reviewing, false));
        // Without a time, it is not tried again at once.
        set_time(&mut work.state, now + 60);
        assert_eq!(work.start(), None);
        work.state.try_now(work.project).unwrap();
        assert!(work.start().is_some());
    }

    #[test]
    fn nothing_starts_with_an_unusable_program_until_it_is_tried_again() {
        let mut work = Work::new();
        let (project, paths) = (work.project, work.state.paths.clone());
        let store = &mut work.state.store;
        store.tell(project, "Hello", &[]).unwrap();
        let idea = store.start_idea(project, "Idea", &[]).unwrap();
        set_time(&mut work.state, NOW);
        let agent = work.state.agent(project, Role::Planner, None).unwrap();
        // Several runs find the same problem.
        for _ in 0..2 {
            (work.state)
                .cannot_use(project, &agent, &Unusable::LoggedOut)
                .unwrap();
        }
        let history = work.history();
        let told = |line: &&String| line.contains("is not logged in. Run `claude auth login`.");
        assert_eq!(history.iter().filter(told).count(), 1, "{history:?}");

        assert_eq!(work.start(), None);
        assert!(work.state.start_planner(&paths).unwrap().is_none());
        assert!(work.state.start_idea_turn(&paths).unwrap().is_none());
        let stored = work.state.store.project(project).unwrap();
        let view = work.state.view(&stored).unwrap();
        let [held] = &view.held_by_limits[..] else {
            panic!("one problem: {view:?}");
        };
        let expected = "Claude is not logged in, run `claude auth login`";
        assert_eq!(held.text, expected);
        assert_eq!(
            (&held.work[..], &held.ideas[..]),
            (&[work.id][..], &[idea][..])
        );
        assert!(held.planner);

        // By itself after a while, and then at once for a review.
        set_time(&mut work.state, NOW + choreographer_core::reached::RETRY);
        assert!(work.start().is_some());
        assert!(work.state.start_planner(&paths).unwrap().is_some());
        assert!(work.state.start_idea_turn(&paths).unwrap().is_some());
        work.end(&RunEnd::ForReview { by_agent: true }, None);
        work.start().unwrap();
        let agent = work.state.agent(project, Role::Reviewer, None).unwrap();
        (work.state)
            .cannot_use(project, &agent, &Unusable::LoggedOut)
            .unwrap();
        work.end(&RunEnd::LimitReached, None);
        assert_eq!(work.now(), (AssignmentState::Reviewing, false));
        assert_eq!(work.start(), None);
        work.state.try_now(project).unwrap();
        assert!(work.start().is_some());
    }

    #[test]
    fn the_other_provider_goes_on_and_messages_to_the_planner_are_kept() {
        let mut work = Work::new();
        let paths = work.state.paths.clone();
        let settings =
            "[[models]]\nname = 'other'\nprovider = 'codex'\nmodel = 'm'\ngood_for = 'x'";
        work.state.global.config = toml::from_str(settings).unwrap();
        work.state.global.config.min_free_disk_gb = 0;
        let edits = [
            r#"{"edit":"add_task","key":"a","title":"Task"}"#,
            r#"{"edit":"set_specification","task":"a","specification":"x"}"#,
        ];
        let edits: Vec<Edit> = edits
            .iter()
            .map(|edit| serde_json::from_str(edit).unwrap())
            .collect();
        let (project, store) = (work.project, &mut work.state.store);
        let (base, _) = store.graph(project).unwrap();
        let change = Change {
            project,
            base,
            edits: &edits,
            reason: "Test",
            author: Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
        let task = store.graph(project).unwrap().1.tasks.last().unwrap().id;
        (store.choose_model(project, task, Some("other".into()))).unwrap();
        store.tell(project, "Hello", &[]).unwrap();

        report(&mut work.state, NOW, Some(RESET));
        assert!(work.state.start_planner(&paths).unwrap().is_none());
        // The first in the queue waits, and the one behind it does not.
        let job = work.state.start_next(&paths).unwrap().unwrap();
        assert_ne!(job.assignment.shown.id, work.id);
        assert_eq!(job.context.agent.provider, Provider::Codex);
        assert!(work.state.start_next(&paths).unwrap().is_none());
        let stored = work.state.store.project(project).unwrap();
        let view = work.state.view(&stored).unwrap();
        let [held] = &view.held_by_limits[..] else {
            panic!("one limit: {view:?}");
        };
        assert_eq!((&held.work[..], held.planner), (&[work.id][..], true));

        set_time(&mut work.state, RESET);
        assert!(work.start().is_some());
        let turn = work.state.start_planner(&paths).unwrap().unwrap();
        assert!(turn.prompt.contains("Hello"));
        let unread = work.state.store.unread(project).unwrap();
        assert!(unread.iter().any(|one| one.speaker == Speaker::User));
    }
}
