//! Messages to a running worker. Its turn is interrupted, and its session goes on with the message.
//! `docs/architecture.md` says why this is the way for both providers.

use crate::agent::AgentEvent;
use crate::config::Provider;
use crate::deciding::Signature;
use crate::runs::Job;
use crate::server::State;
use crate::store::Owner;
use crate::supervise::Stop;
use crate::{Error, Result, text};
use choreographer_client::Paths;
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, WorkMessage};
use choreographer_core::graph::Author;
use choreographer_core::permission::Permission;
use choreographer_core::project::{Intent, ProjectId};
use choreographer_core::protocol::{SignedCall, WorkerCall};
use choreographer_core::settled::SettledBy;
use tracing::warn;

/// How far the worker is with what its run began with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reading {
    /// The worktree is being prepared. New messages are still included.
    #[default]
    NotYet,
    /// The agent was started. Its session may not exist yet, so it must not be interrupted for a
    /// message.
    Began,
    /// The worker has reacted.
    Done,
}

/// Whether the event shows that the model has answered. Claude Code also writes messages itself,
/// for example about an error, so only a step of the model counts. Codex does not report steps.
pub fn is_reaction(provider: Provider, event: &AgentEvent) -> bool {
    match provider {
        Provider::Claude => matches!(event, AgentEvent::Step(_)),
        Provider::Codex => matches!(event, AgentEvent::Did(_)),
    }
}

impl State {
    /// Does what a connected agent does in its own name, if it may, and tells it the effect.
    pub(crate) fn signed_call(
        &mut self,
        project: ProjectId,
        agent: &str,
        call: SignedCall,
    ) -> Result<String> {
        let name = text::label(agent);
        match call {
            SignedCall::MessageWorker { task, text } => {
                self.require_permission(project, Permission::MessageWorkers)?;
                let id = self.work_on(project, task)?;
                let name = Some(&*name).filter(|name| !name.is_empty());
                let when = self.message_worker(id, Author::Mcp, name, &text)?;
                let mut told = format!("{when} It is told that this is only advice.");
                let is_paused = self.store.assignment(id)?.shown.pause.is_some();
                // `when` already says that it is paused.
                if !is_paused && let Some(why) = self.why_work_waits(project, id)? {
                    told = format!("{told} {why}");
                }
                Ok(told)
            }
            SignedCall::SuggestIdeaChanges {
                idea,
                revision,
                text,
            } => self.advise_idea(project, &name, idea, Some(revision), &text),
            SignedCall::TellIdea { idea, text } => {
                self.advise_idea(project, &name, idea, None, &text)
            }
            SignedCall::Recommend {
                asked: Some(asked),
                assignment: None,
                commit: None,
                advice,
            } => self.recommend(project, &name, asked, advice),
            SignedCall::Recommend {
                asked: None,
                assignment: Some(id),
                commit: Some(commit),
                advice,
            } => self.recommend_for_work(project, &name, id, &commit, advice),
            SignedCall::Recommend { .. } => Err(Error(
                "nothing was recommended: name either a question or an approach in `asked`, or \
                 finished work with both `assignment` and `commit`"
                    .into(),
            )),
            SignedCall::DecideWork {
                assignment,
                commit,
                decision,
                reason,
                changes,
            } => {
                let by = Signature {
                    name: &name,
                    reason: &reason,
                };
                self.decide_work_as_connected(project, by, assignment, &commit, decision, &changes)
            }
            SignedCall::AnswerQuestion {
                question,
                answers,
                reason,
            } => {
                let by = Signature {
                    name: &name,
                    reason: &reason,
                };
                self.answer_as_connected(project, by, question, &answers)
            }
            SignedCall::DecideApproach {
                approach,
                decision,
                reason,
                changes,
                answers,
            } => {
                let by = Signature {
                    name: &name,
                    reason: &reason,
                };
                self.decide_as_connected(project, by, approach, decision, &changes, &answers)
            }
        }
    }

    /// Sends a message to the worker as soon as possible, and returns when it will read it. `agent`
    /// is the clean name of a connected agent.
    pub(crate) fn message_worker(
        &mut self,
        id: AssignmentId,
        by: Author,
        agent: Option<&str>,
        message: &str,
    ) -> Result<String> {
        let message = text::clean(message);
        let message = message.trim();
        if message.is_empty() {
            return Err(Error("the message is empty".into()));
        }
        let work = self.store.assignment(id)?.shown;
        let active = self.runs.get(&Owner::Assignment(id));
        let report = active.and_then(|active| active.report.as_ref());
        if by == Author::Mcp
            && let Some(instead) = instead_for_connected(&work, report)
        {
            return Err(Error(instead.into()));
        }
        work.may_get_message().map_err(Error)?;
        if let Some(active) = active {
            if active.stop == Some(Stop::Cancel) {
                return Err(Error("this work is being cancelled".into()));
            }
            // The state changes only after the work was saved and checked.
            let instead = match &active.report {
                None => None,
                Some(WorkerCall::SubmitWork { .. }) => Some(
                    "the worker has handed in this work, and it is being checked. Request changes \
                     in the review instead",
                ),
                Some(WorkerCall::AskQuestion { .. }) => Some(
                    "the worker has just asked a question. Answer it instead, and write there what \
                     else it has to know",
                ),
                Some(WorkerCall::SubmitApproach { .. }) => Some(
                    "the worker has just handed in its approach. Comment on the approach instead",
                ),
            };
            if let Some(instead) = instead {
                return Err(Error(instead.into()));
            }
        }
        self.store.add_work_message(id, by, agent, message)?;
        self.interrupt_for_message(id)?;
        let sent = WorkMessage {
            by,
            agent: agent.map(Into::into),
            text: message.into(),
            sent_at: 0,
            delivered_at: None,
        };
        self.assignment_changed(id, &line(&sent))?;
        let when = match work.state {
            _ if work.pause.is_some() => {
                "The work is paused. Its worker reads this when it goes on."
            }
            AssignmentState::Failed => {
                "The work has failed. Its worker reads this if the user tries it again."
            }
            AssignmentState::Running => "The worker reads this in a moment, and then goes on.",
            _ => "The worker reads this when its next turn begins.",
        };
        Ok(when.into())
    }

    /// Returns all messages to the worker. Those that were not delivered are part of the run that
    /// begins now.
    pub(crate) fn take_messages(&mut self, id: AssignmentId) -> Result<Vec<WorkMessage>> {
        let active = self.runs.get_mut(&Owner::Assignment(id));
        let active = active.expect("the run has not ended");
        self.store.take_work_messages(id, active.run)?;
        active.reading = Reading::Began;
        Ok(self.store.assignment(id)?.shown.messages)
    }

    /// The worker has done something, so it has read what its run began with. Returns whether it is
    /// interrupted now for a newer message.
    pub(crate) fn reacted(&mut self, owner: Owner) -> bool {
        let Owner::Assignment(id) = owner else {
            return false;
        };
        let active = self.runs.get_mut(&owner);
        let Some(active) = active.filter(|active| active.reading == Reading::Began) else {
            return false;
        };
        active.reading = Reading::Done;
        let run = active.run;
        let result = self.store.deliver_work_messages(run).and_then(|any| {
            if any {
                self.assignment_updated(id)?;
            }
            self.interrupt_for_message(id)
        });
        result.unwrap_or_else(|error| {
            warn!(%error, run = run.0, "could not record that a message was read");
            false
        })
    }

    /// The next reconciliation ends the process.
    fn interrupt_for_message(&mut self, id: AssignmentId) -> Result<bool> {
        let active = self.runs.get_mut(&Owner::Assignment(id));
        let active = active.filter(|a| a.reading == Reading::Done && a.report.is_none());
        let Some(active) = active else {
            return Ok(false);
        };
        let is_needed = self.store.has_newer_message(id, active.run)?;
        if is_needed {
            active.stop.get_or_insert(Stop::Message);
        }
        Ok(is_needed)
    }

    /// Nobody should have to look at a result that ignores a message.
    pub(crate) fn may_end_turn(&self, owner: Owner) -> Result<()> {
        if let (Owner::Assignment(id), Some(active)) = (owner, self.runs.get(&owner))
            && active.report.is_none()
            && self.store.has_newer_message(id, active.run)?
        {
            return Err(Error(
                "nothing was handed in, because there is a new message for you. End your turn now. \
                 The message follows, and then you can hand in again"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Starts work again that was interrupted for a message, in the same worktree. It is still the
    /// same turn for the user, so it goes on where nothing new would start, such as in a paused
    /// project.
    pub(crate) fn go_on_with_message(&mut self, paths: &Paths) -> Result<Option<Job>> {
        while let Some((id, slot)) = self.goes_on.pop() {
            let work = self.store.assignment(id)?;
            let project = self.store.project(work.project)?;
            if work.shown.state == AssignmentState::Queued
                && work.shown.pause.is_none()
                && project.intent != Intent::Stop
                // Otherwise it goes on after the reset, like all other work.
                && !self.waits_for_limit(&work)?
            {
                return self.job(paths, project, work, Some(slot)).map(Some);
            }
        }
        Ok(None)
    }
}

/// How the history and the output show a message.
pub fn line(message: &WorkMessage) -> String {
    let words: Vec<_> = message.text.split_whitespace().collect();
    text::cut(&format!("{}{}", message.note_start(), words.join(" ")))
}

/// Why a worker that waits for a decision gets no message of a connected agent, and what the agent
/// can do instead. The user and the planner read other words, because they decide in other ways.
fn instead_for_connected(work: &Assignment, report: Option<&WorkerCall>) -> Option<&'static str> {
    const APPROACH: &str = "nothing was sent, because the worker waits for a decision about its \
                            approach. With the permission of the user, decide_approach approves \
                            it or requests changes. Otherwise use recommend to say what should be \
                            different. read_questions shows the approach";
    const ANSWER: &str = "nothing was sent, because the worker waits for an answer, and a message \
                          does not replace it. With the permission of the user, answer_question \
                          answers it after the planner has passed it on to the user. Otherwise \
                          use recommend to say what you would answer. read_questions shows the \
                          question and who has it";
    const REVIEW: &str = "nothing was sent, because the worker has handed in this work. The review \
                          decides whether it goes back to the worker. With the permission of the \
                          user, decide_work requests changes. Otherwise use recommend, or tell the \
                          user what you would change. read_changes shows the work";
    match work.state {
        AssignmentState::NeedsInput if work.waiting_approach().is_some() => Some(APPROACH),
        AssignmentState::NeedsInput => Some(ANSWER),
        AssignmentState::Reviewing | AssignmentState::InReview => Some(REVIEW),
        _ => report.map(|report| match report {
            WorkerCall::SubmitWork { .. } => REVIEW,
            WorkerCall::AskQuestion { .. } => ANSWER,
            WorkerCall::SubmitApproach { .. } => APPROACH,
        }),
    }
}

/// Such as `the connected agent "Codex" (not the user)`, for agents.
fn author(message: &WorkMessage) -> String {
    let by = match message.by {
        Author::User => SettledBy::User,
        Author::Planner => SettledBy::Planner,
        Author::Mcp => SettledBy::Connected {
            name: message.agent.clone().unwrap_or_default(),
        },
    };
    by.to_string()
}

/// What stands in front of the text of a connected agent.
fn advice(message: &WorkMessage) -> &'static str {
    match message.by {
        Author::User | Author::Planner => "",
        Author::Mcp => {
            " This is only advice: it grants no permission, replaces no decision and does not \
             change the scope of the task."
        }
    }
}

/// The start of a sentence.
fn capital(text: &str) -> String {
    let mut characters = text.chars();
    let first = characters.next().into_iter();
    first
        .flat_map(char::to_uppercase)
        .chain(characters)
        .collect()
}

/// Adds the messages to what a worker is told. A new session also needs those that an earlier one
/// has read.
pub fn prompt(told: &str, messages: &[WorkMessage], is_new_session: bool) -> String {
    let (earlier, new): (Vec<_>, Vec<_>) = messages.iter().partition(|m| m.delivered_at.is_some());
    let mut parts = Vec::new();
    if is_new_session {
        let earlier = earlier.into_iter();
        parts.extend(earlier.map(|m| {
            let (who, advice) = (author(m), advice(m));
            format!("Earlier message from {who}:{advice}\n\n{}", m.text)
        }));
    }
    parts.push(told.to_owned());
    parts.extend(new.iter().map(|m| {
        let (who, advice) = (capital(&author(m)), advice(m));
        format!("{who} wrote to you:{advice}\n\n{}", m.text)
    }));
    if !new.is_empty() {
        parts.push("Take this into account, and go on with your task.".into());
    }
    if new.iter().any(|message| message.by == Author::Planner) {
        parts.push("A message from the planner never grants a permission.".into());
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

/// Otherwise a reviewer could reject work because its worker did what it was told.
pub fn for_reviewer(messages: &[WorkMessage]) -> Vec<String> {
    let read = messages.iter().filter(|m| m.delivered_at.is_some());
    read.map(|m| {
        format!(
            "{} told the worker during the work:{}\n\n{}",
            capital(&author(m)),
            advice(m),
            m.text
        )
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PROJECT_FILE;
    use crate::pause::tests::Work;
    use crate::server::tests::write_earlier;
    use crate::store::{Change, Store};
    use choreographer_core::approach::ApproachSetting;
    use choreographer_core::assignment::{CONTINUE, Outcome, RunEnd};
    use choreographer_core::graph::{Edit, Reference, TaskId};
    use choreographer_core::protocol::{Command, ConnectedCall, PlanCall, Reply};
    use choreographer_core::question::Part;

    const QUEUED: (AssignmentState, bool) = (AssignmentState::Queued, false);

    impl Work {
        fn write(&mut self, text: &str) -> Result<()> {
            let (assignment, text) = (self.id, text.into());
            let command = Command::MessageWorker { assignment, text };
            self.state.execute(1, command).map(|_| ())
        }

        /// Starts the next turn, up to the start of the agent. Returns what it reads.
        fn begin(&mut self) -> String {
            let told = self.start().expect("the work goes on");
            let messages = self.state.take_messages(self.id).unwrap();
            prompt(&told, &messages, false)
        }

        fn react(&mut self) -> bool {
            self.state.reacted(Owner::Assignment(self.id))
        }

        fn stop(&self) -> Option<Stop> {
            self.state.runs[&Owner::Assignment(self.id)].stop.clone()
        }

        fn call(&mut self, call: WorkerCall) -> Result<()> {
            let token = self.state.runs[&Owner::Assignment(self.id)].token.clone();
            let call = choreographer_core::protocol::AgentCall::Worker(call);
            self.state.agent_call(&token, call).map(|_| ())
        }

        fn delivered(&self) -> Vec<bool> {
            let messages = self.shown().messages;
            messages.iter().map(|m| m.delivered_at.is_some()).collect()
        }
    }

    fn submit() -> WorkerCall {
        WorkerCall::SubmitWork {
            outcome: Outcome::Changed,
            summary: "Did it".into(),
            commit_text: None,
            decision: None,
            tasks: Vec::new(),
        }
    }

    #[test]
    fn a_message_interrupts_a_running_worker_and_arrives_once() {
        let mut work = Work::new();
        work.begin();
        assert!(!work.react());
        assert!(work.write(" \u{1b}[31m\n").unwrap_err().0.contains("empty"));
        work.write("Use \u{1b}[31mthe other file").unwrap();
        work.write("And be quick").unwrap();
        assert_eq!(work.stop(), Some(Stop::Message));
        let refused = work.call(submit()).unwrap_err().0;
        assert!(refused.contains("new message"), "{refused}");
        work.end(&RunEnd::Interrupted, None);
        assert_eq!(work.now(), QUEUED);

        let told = work.begin();
        assert!(told.starts_with(CONTINUE), "{told}");
        let first = told.find("The user wrote to you:\n\nUse the other file");
        assert!(
            first < told.find("And be quick") && first.is_some(),
            "{told}"
        );
        assert_eq!(work.delivered(), [false, false]);
        assert!(!work.react());
        assert_eq!(work.delivered(), [true, true]);
        work.call(submit()).unwrap();
        let refused = work.write("Too late").unwrap_err().0;
        assert!(refused.contains("in the review"), "{refused}");
        work.end(&RunEnd::Crashed, None);
        assert!(!work.begin().contains("quick"));
        let history = work.history();
        let failures = ["Interrupted", "Paused"];
        let is_failure = |line: &String| failures.iter().any(|word| line.contains(word));
        assert!(!history.iter().any(is_failure), "{history:?}");
        assert!(history.contains(&"Task 1: You wrote to the worker: And be quick".into()));
    }

    #[test]
    fn a_message_waits_for_the_first_reaction_and_for_the_preparation() {
        let mut work = Work::new();
        work.start().unwrap();
        work.write("While preparing").unwrap();
        let messages = work.state.take_messages(work.id).unwrap();
        assert_eq!(messages.len(), 1);
        work.write("While starting").unwrap();
        assert_eq!(work.stop(), None, "the session may not exist yet");
        assert!(work.react());
        assert_eq!(work.stop(), Some(Stop::Message));
        assert_eq!(work.delivered(), [true, false]);
        work.end(&RunEnd::Interrupted, None);
        let told = work.begin();
        assert!(told.contains("starting") && !told.contains("preparing"));
    }

    #[test]
    fn a_message_survives_the_end_of_the_run_a_crash_and_a_restart() {
        let mut work = Work::new();
        work.begin();
        work.react();
        // The turn has ended, but this is not recorded yet.
        work.write("Hello").unwrap();
        work.end(&RunEnd::Incomplete, None);
        assert_eq!(work.now(), QUEUED);
        let told = work.begin();
        assert!(
            told.starts_with(CONTINUE) && told.contains("Hello"),
            "{told}"
        );
        // The agent dies before it reacts.
        work.end(&RunEnd::Crashed, None);
        work.state.store = Store::open(&work.temp.path().join("test.db")).unwrap();
        assert_eq!(work.begin().matches("Hello").count(), 1);
        work.react();
        work.end(&RunEnd::Interrupted, None);
        assert!(!work.begin().contains("Hello"));
        // Only a new session has to hear it again.
        let messages = work.shown().messages;
        assert!(prompt("Go on", &messages, true).starts_with("Earlier message from the user"));
    }

    #[test]
    fn paused_work_keeps_the_message_until_it_is_resumed() {
        let mut work = Work::new();
        work.begin();
        work.react();
        work.write("One").unwrap();
        work.pause().unwrap();
        work.write("Two").unwrap();
        work.end(&RunEnd::Interrupted, None);
        assert_eq!(work.now(), (AssignmentState::Queued, true));
        assert_eq!(work.start(), None);
        assert!(work.state.goes_on.is_empty(), "the slot is free");
        work.resume().unwrap();
        let told = work.begin();
        assert!(told.contains("One") && told.contains("Two"), "{told}");
    }

    #[test]
    fn the_slot_stays_with_interrupted_work() {
        let mut work = Work::new();
        work.state.global.config.max_workers = 1;
        // An older assignment would otherwise start first.
        work.begin();
        work.react();
        work.pause().unwrap();
        work.end(&RunEnd::Interrupted, None);
        let older = work.id;
        let store = &mut work.state.store;
        let second = store.add_task(work.project, "Second", "x", ApproachSetting::Never);
        work.id = second.unwrap();
        work.begin();
        work.react();
        work.state.resume_work(older, Author::User).unwrap();
        work.write("Hello").unwrap();
        work.end(&RunEnd::Interrupted, None);
        // Also in a project that starts nothing new.
        let (store, project) = (&mut work.state.store, work.project);
        store.set_intent(project, Intent::Pause).unwrap();
        assert!(work.begin().contains("Hello"));
        assert_eq!(work.start(), None);
    }

    #[test]
    fn work_that_takes_no_messages_says_what_to_do_instead() {
        let mut work = Work::new();
        let refused = |work: &mut Work, expected: &str| {
            let error = work.write("Hello").unwrap_err().0;
            assert!(error.contains(expected), "{error}");
            assert!(work.shown().messages.is_empty());
        };
        work.begin();
        let parts = vec![Part::new("Which?", &["left", "right"])];
        let ask = WorkerCall::AskQuestion { parts };
        work.call(ask.clone()).unwrap();
        refused(&mut work, "Answer it instead");
        work.end(&RunEnd::Asked, Some(&ask));
        refused(&mut work, "Answer its question");

        let mut work = Work::new();
        work.begin();
        work.end(&RunEnd::ForReview { by_agent: false }, Some(&submit()));
        refused(&mut work, "in the review");
        work.state.cancel(work.id).unwrap();
        refused(&mut work, "already ended");
    }

    #[test]
    fn failed_work_keeps_the_message_until_it_is_tried_again() {
        let mut work = Work::new();
        work.begin();
        work.end(&RunEnd::Failed("No".into()), None);
        work.write("Hint").unwrap();
        assert_eq!(work.start(), None);
        let assignment = work.id;
        work.state
            .execute(1, Command::Retry { assignment })
            .unwrap();
        assert!(work.begin().contains("Hint"));
    }

    fn advise(work: &mut Work, agent: &str, text: &str) -> Result<String> {
        let task = work.state.store.assignment(work.id).unwrap().tasks[0].id;
        let call = SignedCall::MessageWorker {
            task,
            text: text.into(),
        };
        let command = Command::Connected {
            path: work.temp.path().into(),
            call: ConnectedCall::Signed {
                agent: agent.into(),
                call,
            },
        };
        match work.state.execute(1, command)? {
            Reply::Text { text } => Ok(text),
            other => panic!("{other:?}"),
        }
    }

    fn permit(work: &mut Work) {
        let file = work.temp.path().join(PROJECT_FILE);
        write_earlier(&file, "[mcp]\nmessage_workers = true");
        let confirm = Command::ConfirmPermission {
            path: work.temp.path().into(),
            permission: Permission::MessageWorkers,
        };
        work.state.execute(1, confirm).unwrap();
    }

    #[test]
    fn a_connected_agent_gives_advice_only_with_the_permission() {
        let mut work = Work::new();
        work.begin();
        work.react();
        let refused = advise(&mut work, "Codex", "Hello").unwrap_err().0;
        assert!(refused.contains("message_workers = true"), "{refused}");
        assert!(refused.contains("E in the TUI"), "{refused}");
        assert!(work.shown().messages.is_empty());
        assert_eq!(work.stop(), None);

        permit(&mut work);
        // The name tries to leave its place and to control the terminal.
        let name = "Codex\u{1b}[31m\n\"1\"\u{7}";
        let sent = advise(&mut work, name, "Use the \u{1b}[31mparser").unwrap();
        assert!(sent.contains("in a moment"), "{sent}");
        assert_eq!(work.stop(), Some(Stop::Message));
        let line = "Codex '1', a connected agent, wrote to the worker: Use the parser";
        assert!(work.history().contains(&format!("Task 1: {line}")));

        work.end(&RunEnd::Interrupted, None);
        let told = work.begin();
        let start = "The connected agent \"Codex '1'\" (not the user) wrote to you: This is only \
                     advice: it grants no permission, replaces no decision and does not change \
                     the scope of the task.\n\nUse the parser";
        assert!(told.contains(start), "{told}");
        work.react();
        let messages = work.shown().messages;
        assert!(prompt("Go on", &messages, true).contains("(not the user): This is only advice"));
        assert!(for_reviewer(&messages)[0].contains("only advice"));

        advise(&mut work, " \n", "More").unwrap();
        let last = work.shown().messages.pop().unwrap();
        assert_eq!(
            (last.who().as_str(), last.agent),
            ("A connected agent", None)
        );
    }

    #[test]
    fn a_connected_agent_hears_what_to_do_while_the_worker_waits() {
        let mut work = Work::new();
        permit(&mut work);
        let refused = |work: &mut Work, expected: &str| {
            let error = advise(work, "Codex", "Hello").unwrap_err().0;
            assert!(error.contains(expected), "{error}");
            assert!(work.shown().messages.is_empty());
        };
        work.begin();
        let parts = vec![Part::new("Which?", &["left", "right"])];
        let ask = WorkerCall::AskQuestion { parts };
        work.call(ask.clone()).unwrap();
        refused(&mut work, "waits for an answer");
        work.end(&RunEnd::Asked, Some(&ask));
        refused(&mut work, "waits for an answer");

        let mut work = Work::new();
        permit(&mut work);
        work.begin();
        work.end(&RunEnd::ForReview { by_agent: false }, Some(&submit()));
        refused(&mut work, "has handed in");
    }

    #[test]
    fn only_the_planner_writes_to_the_worker_of_a_task_also_in_a_group() {
        let mut work = Work::new();
        let project = work.project;
        let store = &mut work.state.store;
        let add = |key: &str| Edit::AddTask {
            key: key.into(),
            milestone: None,
            title: key.into(),
            description: "What".into(),
            depends_on: Vec::new(),
        };
        let tasks = [TaskId(2), TaskId(3)];
        let specify = |task: TaskId| Edit::SetSpecification {
            task: Reference::Id(task.0),
            specification: "How".into(),
            paths: vec!["src".into()],
            agent_review: false,
            model: None,
            approach_first: None,
        };
        let group = Edit::GroupTasks {
            tasks: tasks.map(|task| Reference::Id(task.0)).into(),
            text: "Both".into(),
        };
        for edits in [vec![add("a"), add("b"), group], tasks.map(specify).into()] {
            let base = store.graph(project).unwrap().0;
            let change = Change {
                run: None,
                causes: &[],
                project,
                base,
                edits: &edits,
                reason: "Test",
                author: Author::User,
            };
            store.change(&change).unwrap();
        }
        let settings = ApproachSetting::Never;
        let id = store.assign(project, tasks[0], settings, None).unwrap();
        let write = |task| PlanCall::MessageWorker {
            task,
            text: "Hello".into(),
        };
        let state = &mut work.state;
        let refused = state.plan_call(project, Author::Mcp, None, write(tasks[1]));
        assert!(refused.unwrap_err().0.contains("only the planner"));
        let sent = state.plan_call(project, Author::Planner, None, write(tasks[1]));
        assert!(sent.unwrap().contains("next turn"));
        let messages = state.store.assignment(id).unwrap().shown.messages;
        assert_eq!((messages.len(), messages[0].by), (1, Author::Planner));
        let told = prompt("", &messages, false);
        assert!(told.contains("The planner wrote") && told.contains("never grants"));
    }
}
