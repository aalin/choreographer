//! Pausing the work on one assignment, and letting it go on. The project itself is not paused.

use crate::server::State;
use crate::store::Owner;
use crate::supervise::Stop;
use crate::{Error, Result, text};
use choreographer_core::assignment::{AssignmentId, Pause};
use choreographer_core::graph::Author;

impl State {
    /// Keeps the work from going on until it is resumed. If an agent is busy with it, the next
    /// reconciliation ends its process, and the slot is free when the run has ended.
    pub(crate) fn pause_work(&mut self, id: AssignmentId, by: Author, reason: &str) -> Result<()> {
        let active = self.runs.get_mut(&Owner::Assignment(id));
        if active
            .as_ref()
            .is_some_and(|active| active.stop == Some(Stop::Cancel))
        {
            return Err(Error("this work is being cancelled".into()));
        }
        let reason = Some(one_line(reason)).filter(|reason| !reason.is_empty());
        let pause = Pause {
            by,
            reason,
            // The database keeps it.
            since: None,
        };
        self.store.pause_work(id, &pause)?;
        if let Some(active) = active {
            active.stop.get_or_insert(Stop::Interrupt);
            active.was_paused = true;
        }
        let mut what = format!("Paused by {}", name(by));
        if let Some(reason) = &pause.reason {
            what += &format!(": {reason}");
        }
        self.assignment_changed(id, &what)
    }

    /// If the interrupted run has not ended yet, the work starts again after that.
    pub(crate) fn resume_work(&mut self, id: AssignmentId, by: Author) -> Result<()> {
        self.store.resume_work(id)?;
        self.assignment_changed(id, &format!("Resumed by {}", name(by)))
    }
}

/// A reason that somebody wrote. It is shown in one line.
pub(crate) fn one_line(reason: &str) -> String {
    let reason = text::clean(reason);
    reason.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn name(author: Author) -> &'static str {
    match author {
        Author::User => "you",
        Author::Planner => "the planner",
        Author::Mcp => "a connected agent",
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::Provider;
    use crate::server::tests::{connect, state};
    use crate::store::Store;
    use choreographer_client::Paths;
    use choreographer_core::assignment::{Assignment, AssignmentState, CONTINUE, Outcome, RunEnd};
    use choreographer_core::graph::TaskId;
    use choreographer_core::project::ProjectId;
    use choreographer_core::protocol::{Command, PlanCall, Speaker, WorkerCall};
    use choreographer_core::question::{Answer, Part};

    /// An open project with one task, which has no run yet.
    pub(crate) struct Work {
        pub(crate) temp: tempfile::TempDir,
        paths: Paths,
        pub(crate) state: State,
        pub(crate) project: ProjectId,
        pub(crate) id: AssignmentId,
    }

    impl Work {
        pub(crate) fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let (paths, mut state) = state(temp.path());
            state.global.config.min_free_disk_gb = 0;
            let project = state.store.project_at(temp.path()).unwrap().id;
            connect(&mut state, project);
            let store = &mut state.store;
            let id = store
                .add_task(project, "Task", "x", Default::default())
                .unwrap();
            Self {
                temp,
                paths,
                state,
                project,
                id,
            }
        }

        /// Starts what is next, and returns its message.
        pub(crate) fn start(&mut self) -> Option<String> {
            let job = self.state.start_next(&self.paths).unwrap()?;
            assert_eq!(job.assignment.shown.id, self.id);
            Some(job.assignment.prompt)
        }

        pub(crate) fn pause(&mut self) -> Result<()> {
            let (assignment, reason) = (self.id, " Something\nelse first ".into());
            let command = Command::PauseWork { assignment, reason };
            self.state.execute(1, command).map(|_| ())
        }

        pub(crate) fn resume(&mut self) -> Result<()> {
            let assignment = self.id;
            let command = Command::ResumeWork { assignment };
            self.state.execute(1, command).map(|_| ())
        }

        pub(crate) fn end(&mut self, end: &RunEnd, report: Option<&WorkerCall>) {
            self.state.end_run(self.id, end, report, None).unwrap();
        }

        pub(crate) fn shown(&self) -> Assignment {
            self.state.store.assignment(self.id).unwrap().shown
        }

        /// The state, and whether it is paused.
        pub(crate) fn now(&self) -> (AssignmentState, bool) {
            let shown = self.shown();
            (shown.state, shown.pause.is_some())
        }

        pub(crate) fn history(&self) -> Vec<String> {
            let entries = self.state.store.history(self.project, 50).unwrap();
            entries.into_iter().map(|entry| entry.message).collect()
        }
    }

    #[test]
    fn interrupted_work_waits_until_it_is_resumed_and_keeps_its_session_and_message() {
        let mut work = Work::new();
        let owner = Owner::Assignment(work.id);
        work.start().unwrap();
        let store = &mut work.state.store;
        store
            .set_session(owner, Provider::Claude, Some("s"))
            .unwrap();
        let comment = "Do it differently";
        let requested = RunEnd::ChangesRequested(comment.into());
        work.end(&requested, None);
        work.start().unwrap();

        work.pause().unwrap();
        assert_eq!(work.state.runs[&owner].stop, Some(Stop::Interrupt));
        assert!(work.pause().unwrap_err().0.contains("already paused"));
        work.end(&RunEnd::Interrupted, None);
        assert_eq!(work.now(), (AssignmentState::Queued, true));
        assert_eq!(work.start(), None);
        let history = work.history();
        let paused = "Task 1: Paused by you: Something else first";
        assert_eq!(history.last().unwrap(), paused, "{history:?}");

        // It is still there after a restart.
        let file = work.temp.path().join("test.db");
        work.state.store = Store::open(&file).unwrap();
        let pause = work.shown().pause.unwrap();
        assert_eq!(pause.reason.as_deref(), Some("Something else first"));

        work.resume().unwrap();
        assert!(work.resume().unwrap_err().0.contains("not paused"));
        let message = work.start().unwrap();
        assert!(message.starts_with(CONTINUE) && message.contains(comment));
        let stored = work.state.store.assignment(work.id).unwrap();
        assert_eq!(stored.session.as_deref(), Some("s"));
    }

    #[test]
    fn work_that_is_resumed_before_its_run_has_ended_starts_once_after_it() {
        let mut work = Work::new();
        work.start().unwrap();
        work.pause().unwrap();
        work.resume().unwrap();
        assert_eq!(work.start(), None, "the old run has not ended");
        work.end(&RunEnd::Interrupted, None);
        assert!(
            !work
                .history()
                .iter()
                .any(|line| line.contains("Interrupted"))
        );
        assert!(work.start().is_some());
        assert_eq!(work.start(), None);
    }

    #[test]
    fn a_paused_review_does_not_start_again() {
        let mut work = Work::new();
        work.start().unwrap();
        work.end(&RunEnd::ForReview { by_agent: true }, None);
        work.start().unwrap();
        work.pause().unwrap();
        work.end(&RunEnd::Interrupted, None);
        assert_eq!(work.now(), (AssignmentState::Reviewing, true));
        assert_eq!(work.start(), None);
        work.resume().unwrap();
        assert!(work.start().is_some());
    }

    #[test]
    fn an_answer_to_paused_work_is_kept_and_starts_nothing() {
        let mut work = Work::new();
        work.start().unwrap();
        let parts = vec![Part::new("Which?", &["left", "right"])];
        work.end(&RunEnd::Asked, Some(&WorkerCall::AskQuestion { parts }));
        work.pause().unwrap();
        assert_eq!(work.now(), (AssignmentState::NeedsInput, true));
        let question = work.shown().question.unwrap().id;
        let command = Command::Answer {
            assignment: work.id,
            question,
            answers: vec![Answer::option(2)],
        };
        work.state.execute(1, command).unwrap();
        assert_eq!(work.now(), (AssignmentState::Queued, true));
        assert_eq!(work.start(), None);
        work.resume().unwrap();
        assert!(work.start().unwrap().contains("right"));
    }

    #[test]
    fn a_result_counts_and_ends_the_pause() {
        let mut work = Work::new();
        work.start().unwrap();
        work.pause().unwrap();
        let report = WorkerCall::SubmitWork {
            outcome: Outcome::Changed,
            summary: "Did it".into(),
            commit_text: None,
            decision: None,
            tasks: Vec::new(),
        };
        work.end(&RunEnd::ForReview { by_agent: false }, Some(&report));
        assert_eq!(work.now(), (AssignmentState::InReview, false));
        assert_eq!(work.shown().summary.as_deref(), Some("Did it"));
        assert!(
            work.pause()
                .unwrap_err()
                .0
                .contains("waits for your review")
        );
        assert_eq!(work.now(), (AssignmentState::InReview, false));
    }

    #[test]
    fn a_cancellation_wins_over_a_pause() {
        let cancelled = (AssignmentState::Cancelled, false);
        let mut work = Work::new();
        work.start().unwrap();
        work.state.cancel(work.id).unwrap();
        assert!(work.pause().unwrap_err().0.contains("being cancelled"));
        work.end(&RunEnd::Cancelled, None);
        assert_eq!(work.now(), cancelled);

        // The run was already found to be interrupted when the user cancelled it.
        let mut work = Work::new();
        work.start().unwrap();
        work.pause().unwrap();
        work.state.cancel(work.id).unwrap();
        work.end(&RunEnd::Interrupted, None);
        assert_eq!(work.now(), cancelled);

        let mut work = Work::new();
        work.pause().unwrap();
        work.state.cancel(work.id).unwrap();
        assert_eq!(work.now(), cancelled);
    }

    #[test]
    fn rejected_work_is_on_hold_and_the_planner_hears_it_once() {
        for (reason, logged, told) in [
            (
                " Too\ncomplicated ",
                "You rejected the work on task 1: Too complicated",
                "The user rejected the work on task 1 (Task). Their reason: Too complicated\n\n",
            ),
            (
                "",
                "You rejected the work on task 1",
                "The user rejected the work on task 1 (Task). They gave no reason.\n\n",
            ),
        ] {
            let mut work = Work::new();
            let (project, assignment) = (work.project, work.id);
            work.state.say(project, Speaker::User, "Hello").unwrap();
            let reject = Command::RejectWork {
                assignment,
                reason: reason.into(),
            };
            work.start().unwrap();
            assert!(work.state.execute(1, reject.clone()).is_err());
            let report = WorkerCall::SubmitWork {
                outcome: Outcome::Changed,
                summary: "Did it".into(),
                commit_text: None,
                decision: None,
                tasks: Vec::new(),
            };
            work.end(&RunEnd::ForReview { by_agent: false }, Some(&report));

            // The rejection does not wait for a check that is running.
            let stored = work.state.store.project(project).unwrap();
            let waiting = work.state.store.assignment(assignment).unwrap();
            work.state.job(&work.paths, stored, waiting, None).unwrap();
            work.state.execute(1, reject).unwrap();
            assert_eq!(work.now(), (AssignmentState::Cancelled, false));
            let owner = Owner::Assignment(assignment);
            assert_eq!(work.state.runs[&owner].stop, Some(Stop::Interrupt));
            work.end(&RunEnd::Interrupted, None);
            assert_eq!(work.now(), (AssignmentState::Cancelled, false));
            assert_eq!(work.start(), None);

            assert!(work.history().iter().any(|entry| entry == logged));
            let unread = work.state.store.unread(project).unwrap();
            let events = unread.iter().filter(|m| m.speaker == Speaker::Event);
            let events: Vec<_> = events.map(|message| &*message.text).collect();
            assert_eq!(events.len(), 1, "{events:?}");
            assert!(events[0].starts_with(told), "{events:?}");
            assert!(events[0].contains("on hold until the user releases it"));
            assert!(work.state.store.unread_choices(project).unwrap().is_empty());
        }
    }

    #[test]
    fn only_the_planner_pauses_work_by_its_task_and_sees_it_in_the_plan() {
        let mut work = Work::new();
        let project = work.project;
        let mut call = |author, call| work.state.plan_call(project, author, None, call);
        let task = TaskId(1);
        let pause = || PlanCall::PauseWork {
            task,
            reason: "#2 goes first".into(),
        };
        let resume = || PlanCall::ResumeWork { task };
        let read = || PlanCall::ReadPlan {
            revision: None,
            all: false,
        };
        assert!(!call(Author::Planner, read()).unwrap().contains("paused"));
        assert!(call(Author::Mcp, pause()).is_err());
        call(Author::Planner, pause()).unwrap();
        let plan = call(Author::Planner, read()).unwrap();
        let expected = r##""paused":{"by":"planner","reason":"#2 goes first"}"##;
        assert!(plan.contains(expected), "{plan}");
        assert!(call(Author::Mcp, resume()).is_err());
        call(Author::Planner, resume()).unwrap();
        let expected = [
            "Task 1: Paused by the planner: #2 goes first",
            "Task 1: Resumed by the planner",
        ];
        assert_eq!(work.history(), expected);
    }
}
