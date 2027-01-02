//! What clients do with ideas, what they hear about them, and the turns of their agents.
//!
//! Each idea has an agent with a session of its own. The daemon wakes it when the idea has
//! something that it has not read.

use crate::agent::{Reader, Role};
use crate::images::{self, Attached};
use crate::planner::{
    MAX_CONTEXT, WITHDRAWN, about_exchange, asked, earlier, exchanged, news, not_withdrawn,
};
use crate::reading::cannot_start;
use crate::server::{Server, State};
use crate::store::{By, Owner, StoredProject, Talk, list_questions};
use crate::supervise::{Active, Context, Stop, mark};
use crate::{Error, Result, text};
use choreographer_client::Paths;
use choreographer_core::assignment::RunEnd;
use choreographer_core::graph::{Author, Edit, Graph, listed};
use choreographer_core::idea::{Draft, Idea, IdeaId, IdeaState};
use choreographer_core::image::NewImage;
use choreographer_core::permission::Permission;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Event, IdeaCall, PlanCall, Reply};
use choreographer_core::question::{Answer, QuestionId};
use choreographer_core::settled::SettledBy;
use choreographer_core::to_architect;
use std::sync::Mutex;
use tracing::{info, warn};

pub(crate) struct IdeaJob {
    pub(crate) context: Context,
    idea: IdeaId,
    session: Option<String>,
    pub(crate) prompt: String,
    /// The newest message that the prompt contains.
    pub(crate) last: Option<i64>,
}

/// Whether the agent of an idea, or the architect, may make this call. They only read the plan.
pub(crate) fn may_call(call: &PlanCall) -> bool {
    matches!(
        call,
        PlanCall::ReadPlan { .. }
            | PlanCall::ReadTask { .. }
            | PlanCall::ReadHistory { .. }
            | PlanCall::Search { .. }
            | PlanCall::ReadDocumentation { .. }
            | PlanCall::ReadSettings
    )
}

impl Server {
    /// Runs one turn of the agent of an idea.
    pub(crate) fn run_idea_turn(&self, job: &IdeaJob) {
        let (idea, run) = (job.idea.0, job.context.run.0);
        info!(idea, run, "turn of an idea started");
        let mut cost = None;
        let session = job.session.as_deref();
        let end = self.converse_on_integration(&job.context, session, &job.prompt, &mut cost);
        info!(idea, run, ?end, "turn of an idea ended");
        if let Err(error) = self.state().end_idea_turn(job, &end, cost) {
            warn!(%error, idea, "could not record the end of a turn of an idea");
        }
        self.reconcile();
    }
}

impl State {
    pub(crate) fn start_idea(
        &mut self,
        project: ProjectId,
        text: &str,
        images: &[NewImage],
    ) -> Result<Reply> {
        if let Some(question) = to_architect::question(text) {
            return self.start_idea_with_architect(project, question, images);
        }
        let images = self.keep_images(project, images)?;
        let id = self.store.start_idea(project, text, &images)?;
        self.idea_changed(project, id)?;
        self.read_idea(project, id)
    }

    pub(crate) fn read_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        let mut idea = self.store.idea(project, id)?;
        if let Some(active) = self.runs.get(&Owner::Idea(id)) {
            idea.agent_now = active.writing.now();
            idea.agent_text = active.writing.text().into();
        }
        Ok(Reply::Idea(Box::new(idea)))
    }

    pub(crate) fn tell_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
        images: &[NewImage],
    ) -> Result<Reply> {
        if let Some(question) = to_architect::question(text) {
            return self.user_asks_architect(project, Talk::Idea(id), question, images);
        }
        let images = self.keep_images(project, images)?;
        // If the idea refuses the message, nothing needs the images that were just stored.
        self.has_old_images |= !images.is_empty();
        let message = self.store.tell_idea(project, id, text, &images)?;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Gives the agent of an idea a message of a connected agent, if it may write one, and tells
    /// it when that is read. `agent` is its clean name, and `revision` the draft that it is about.
    pub(crate) fn advise_idea(
        &mut self,
        project: ProjectId,
        agent: &str,
        id: IdeaId,
        revision: Option<i64>,
        message: &str,
    ) -> Result<String> {
        self.require_permission(project, Permission::MessageIdeas)?;
        let refused = |why: String| Error(format!("nothing was sent, because {why}"));
        let state = match self.store.idea_summary(project, id)?.state {
            IdeaState::Open => None,
            IdeaState::Planned => Some("became tasks"),
            IdeaState::Closed => Some("is closed"),
        };
        if let Some(state) = state {
            return Err(refused(format!(
                "idea {} {state}. Only the user can open it again",
                id.0
            )));
        }
        if let Some(revision) = revision
            && let Some(why) = self.why_no_feedback(project, id, revision)?
        {
            return Err(refused(why));
        }
        let message = text::clean(message);
        if message.trim().is_empty() {
            return Err(refused("the text is empty".into()));
        }
        let most = self.global.config.max_idea_messages;
        if self.store.advice_in_a_row(project, id)? >= most {
            return Err(refused(format!(
                "connected agents may write at most {most} messages in a row in an idea. This \
                 counts those of all agents and of both tools. More are possible after the user \
                 has written or answered in idea {}. Tell the user what you would say",
                id.0
            )));
        }
        let message = (self.store).advise_idea(project, id, agent, revision, &message)?;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        self.idea_changed(project, id)?;
        let when = match self.why_idea_waits(project, id)? {
            Some(why) => format!("The message is saved, but not read yet. {why}"),
            None => "The agent of the idea reads this in its next turn.".into(),
        };
        Ok(format!(
            "{when} It is told that this is only advice from you, and not from the user."
        ))
    }

    /// Why nobody can give feedback on this revision of the draft now.
    fn why_no_feedback(
        &self,
        project: ProjectId,
        id: IdeaId,
        revision: i64,
    ) -> Result<Option<String>> {
        let what = match self.store.current_draft(project, id)? {
            None => "has no draft yet".into(),
            Some(newest) if newest.planned_at.is_some() => format!(
                "has no draft that waits: the newest one, revision {}, became tasks",
                newest.number
            ),
            Some(newest) if newest.edits.is_empty() => {
                format!(
                    "has no draft any more: revision {} removed it",
                    newest.number
                )
            }
            Some(newest) if newest.number != revision => {
                return Ok(Some(format!(
                    "revision {revision} is not the newest draft of idea {}. That is revision {}. \
                     Read it with read_idea first, and then say what should still change",
                    id.0, newest.number
                )));
            }
            Some(_) => return Ok(None),
        };
        Ok(Some(format!(
            "idea {} {what}. Use tell_idea to write to its agent without a draft",
            id.0
        )))
    }

    /// Why the agent of an idea does not read a new message soon. Nothing if it does.
    fn why_idea_waits(&self, project: ProjectId, id: IdeaId) -> Result<Option<String>> {
        if let Some(problem) = self.store.idea_summary(project, id)?.problem {
            return Ok(Some(format!(
                "The agent of the idea has failed, and goes on only after the user has written or \
                 answered in the idea: {problem}"
            )));
        }
        let view = self.view(&self.store.project(project)?)?;
        if let Some(why) = cannot_start(view.state) {
            return Ok(Some(why.into()));
        }
        let why = view.limit_of_idea(id).or(view.problem.as_deref());
        Ok(why.map(|why| format!("The agent of the idea cannot start now: {why}")))
    }

    pub(crate) fn answer_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
        answers: &[Answer],
        by: By<'_>,
    ) -> Result<Reply> {
        let store = &mut self.store;
        let message = store.answer_idea(project, id, question, answers, by)?;
        self.idea_questions_changed(project, id, message)
    }

    pub(crate) fn dismiss_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
    ) -> Result<Reply> {
        let message = self.store.dismiss_in_idea(project, id, question)?;
        self.idea_questions_changed(project, id, message)
    }

    pub(crate) fn close_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        self.store.idea_summary(project, id)?;
        self.stop_idea(id);
        self.store.close_idea(project, id)?;
        self.stop_taken_back()?;
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Puts the draft that the user saw into the plan, and ends the discussion.
    pub(crate) fn plan_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        draft: &[Edit],
    ) -> Result<Reply> {
        // The agent only stops if nothing speaks against it.
        self.store.check_idea_plan(project, id, draft)?;
        self.stop_idea(id);
        let planned = self.store.plan_idea(project, id, draft)?;
        self.stop_taken_back()?;
        if !planned.closed.is_empty() {
            for message in planned.closed {
                self.publish(project, Event::IdeaMessage { idea: id, message });
            }
            let questions = Vec::new();
            let event = Event::IdeaQuestionsChanged {
                idea: id,
                questions,
            };
            self.publish(project, event);
        }
        let draft = Draft::default();
        self.publish(project, Event::IdeaDraftChanged { idea: id, draft });
        self.idea_changed(project, id)?;
        let tasks = match &*planned.tasks {
            [] => String::new(),
            [task] => format!(" as task {}", task.0),
            tasks => format!(" as tasks {}", listed(tasks)),
        };
        let line = format!(
            "You put the idea \"{}\" into the plan{tasks}",
            planned.title
        );
        self.log(project, &line)?;
        let message = planned.told;
        self.publish(project, Event::Chat { message });
        self.plan_changed(project)?;
        Ok(Reply::Done)
    }

    /// Ends the turn of an idea's agent before the idea is closed.
    fn stop_idea(&mut self, id: IdeaId) {
        if let Err(error) = self.drop_architect(id) {
            warn!(%error, idea = id.0, "could not take back a question to the architect");
        }
        let owner = Owner::Idea(id);
        // The idea takes no message after it is closed.
        if let Err(error) = self.keep_unfinished(owner) {
            warn!(%error, idea = id.0, "could not keep an unfinished message");
        }
        if let Some(active) = self.runs.get_mut(&owner) {
            // The next reconciliation ends the process.
            active.stop = Some(Stop::Cancel);
        }
    }

    pub(crate) fn reopen_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        self.store.reopen_idea(project, id)?;
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Tells the clients that a message asked something, or closed a question.
    fn idea_questions_changed(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        message: ChatMessage,
    ) -> Result<Reply> {
        self.stop_taken_back()?;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        let questions = self.store.open_idea_questions(project, id)?;
        let event = Event::IdeaQuestionsChanged {
            idea: id,
            questions,
        };
        self.publish(project, event);
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Does what the agent of an idea wants in it, and returns what the agent reads about that.
    pub(crate) fn idea_call(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        call: IdeaCall,
    ) -> Result<String> {
        let active = self.runs.get(&Owner::Idea(id));
        if active.is_some_and(|active| active.stop.is_some()) {
            // The idea can be open again before the process has ended.
            return Err(Error(
                "the idea was closed or put into the plan, or the project was stopped, so this \
                 turn ends"
                    .into(),
            ));
        }
        match call {
            IdeaCall::AskUser { parts } => {
                let message = self.store.ask_in_idea(project, id, &parts)?;
                let number = message.id;
                self.idea_questions_changed(project, id, message)?;
                Ok(asked(number))
            }
            IdeaCall::WithdrawQuestion { question } => {
                let message = self.store.withdraw_in_idea(project, id, question);
                self.idea_questions_changed(project, id, message.map_err(not_withdrawn)?)?;
                Ok(WITHDRAWN.into())
            }
            IdeaCall::RecordDecision { text, by, question } => {
                let store = &mut self.store;
                let decision = store.add_decision(project, id, &text, by.into(), question)?;
                let other = match question {
                    Some(question) => store.who_answered_idea(question)?,
                    None => None,
                };
                self.idea_decisions_changed(project, id)?;
                let mut told = format!(
                    "This is decision {}. The user sees it in the list of decisions.",
                    decision.0
                );
                if let Some(by @ (SettledBy::Connected { .. } | SettledBy::Architect { .. })) =
                    other
                {
                    told += &format!(
                        " It counts as decided by {by}, who answered the question. If the user \
                         decides about it later, remove it, and record it again without the \
                         question."
                    );
                }
                Ok(told)
            }
            IdeaCall::ChangeDecision { decision, text, by } => {
                let store = &mut self.store;
                store.change_decision(project, id, decision, &text, by.into())?;
                self.idea_decisions_changed(project, id)?;
                Ok(format!("Decision {} is changed.", decision.0))
            }
            IdeaCall::RemoveDecision { decision } => {
                self.store.remove_decision(project, id, decision)?;
                self.idea_decisions_changed(project, id)?;
                Ok(format!("Decision {} is removed.", decision.0))
            }
            IdeaCall::SetDraft { edits } => {
                self.store.set_idea_draft(project, id, &edits)?;
                let draft = self.store.idea_draft(project, id)?;
                self.publish(project, Event::IdeaDraftChanged { idea: id, draft });
                self.idea_changed(project, id)?;
                Ok(match edits.is_empty() {
                    true => "There is no draft any more.".into(),
                    false => "The draft fits the plan and is saved. Nothing of it is in the plan \
                              until the user accepts it."
                        .into(),
                })
            }
        }
    }

    fn idea_decisions_changed(&mut self, project: ProjectId, id: IdeaId) -> Result<()> {
        let decisions = self.store.idea_decisions(project, id)?;
        let event = Event::IdeaDecisionsChanged {
            idea: id,
            decisions,
        };
        self.publish(project, event);
        self.idea_changed(project, id)
    }

    /// Adds a message of the agent, and returns its ID.
    pub(crate) fn say_in_idea(
        &mut self,
        id: IdeaId,
        text: &str,
        is_unfinished: bool,
    ) -> Result<i64> {
        let active = self.runs.get(&Owner::Idea(id));
        let project = active.map(|active| active.project);
        let project = project.ok_or_else(|| Error("nobody works on this idea".into()))?;
        let message = self.store.say_in_idea(project, id, text, is_unfinished)?;
        let number = message.id;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        self.idea_changed(project, id)?;
        Ok(number)
    }

    /// The agent could not finish a message that was stored already.
    pub(crate) fn cut_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        message: i64,
    ) -> Result<()> {
        let message = self.store.mark_idea_unfinished(id, message)?;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        self.idea_changed(project, id)
    }

    /// Prepares the next turn of an idea's agent, if one has something to read.
    pub(crate) fn start_idea_turn(&mut self, paths: &Paths) -> Result<Option<IdeaJob>> {
        if self.closing {
            return Ok(None);
        }
        for id in self.open_projects() {
            let waiting = self.store.waiting_ideas(id)?.into_iter();
            let mut waiting = waiting.filter(|idea| !self.runs.contains_key(&Owner::Idea(*idea)));
            let Some(idea) = waiting.next() else {
                continue;
            };
            let project = self.store.project(id)?;
            let view = self.view(&project)?;
            // All ideas have the same agent.
            if view.limit_of_idea(idea).is_some() {
                continue;
            }
            if view.state.may_start_runs() && view.problem.is_none() {
                return self.prepare_idea_turn(paths, project, idea).map(Some);
            }
        }
        Ok(None)
    }

    fn prepare_idea_turn(
        &mut self,
        paths: &Paths,
        project: StoredProject,
        id: IdeaId,
    ) -> Result<IdeaJob> {
        let owner = Owner::Idea(id);
        let agent = self.agent(project.id, Role::Idea, None)?;
        let config = self.config_for_reading(&project)?;
        self.store.forget_other_session(owner, agent.provider)?;
        let (session, size) = self.store.idea_session(id)?;
        let session = session.filter(|_| size.is_none_or(|size| size <= MAX_CONTEXT));

        let idea = self.store.idea(project.id, id)?;
        let unread = self.store.unread_of_idea(project.id, id)?;
        let exchange = self.store.unread_with_architect(Talk::Idea(id))?;
        let mut parts = Vec::new();
        let mut shown = Vec::new();
        if session.is_none() {
            let mut messages = idea.messages.clone();
            messages.retain(|message| !exchange.contains(&message.id));
            parts.extend(earlier(paths, project.id, &messages, &unread, &mut shown));
            parts.extend(settled(&idea, true));
        }
        parts.extend(about_exchange(&unread, &exchange));
        for message in &unread {
            if exchange.contains(&message.id) {
                parts.push(exchanged(paths, project.id, message, &mut shown));
                continue;
            }
            let mut messages = idea.messages.iter();
            let asked = messages.find(|one| message.closes == Some(QuestionId(one.id)));
            let asked = asked.map_or(&[][..], |one| &one.asks);
            let by = message.closes.map(|one| self.store.who_answered_idea(one));
            let by = by.transpose()?.flatten();
            parts.push(news(
                paths,
                project.id,
                message,
                asked,
                by.as_ref(),
                &mut shown,
            ));
        }
        if session.is_some() {
            parts.extend(misfit(&idea));
        }
        if idea.summary.was_planned {
            let (_, graph) = self.store.graph(project.id)?;
            parts.push(planned(id, &graph));
        }
        if !shown.is_empty() {
            parts.push(images::DATA.into());
        }
        if !idea.questions.is_empty() {
            parts.push(format!(
                "These questions of yours still wait for the user. Take back with \
                 withdraw_question what is settled by now:\n\n{}",
                list_questions(&idea.questions)
            ));
        }

        parts.extend(self.about_architect(Talk::Idea(id))?);

        let run = (self.store).start_idea_run(project.id, id, session.is_some())?;
        let token = uuid::Uuid::new_v4().to_string();
        let mut active = Active::new(run, project.id, None, token.clone());
        active.role = Role::Idea;
        self.runs.insert(owner, active);
        self.idea_changed(project.id, id)?;
        self.announce(project.id)?;
        self.does(owner);
        Ok(IdeaJob {
            context: Context {
                reader: Mutex::new(Reader::new(run.0).with_whole_messages()),
                owner,
                role: Role::Idea,
                run,
                project: project.id,
                path: project.path,
                config,
                agent,
                mark: mark(paths, run),
                token,
                images: Attached {
                    all_in: Some(images::directory(paths, project.id)),
                    ..Attached::new(paths, project.id, &shown)
                },
            },
            idea: id,
            session,
            prompt: parts.join("\n\n"),
            last: unread.last().map(|message| message.id),
        })
    }

    /// Records the end of a turn. Unless it completed, the next one gets the same messages again.
    fn end_idea_turn(&mut self, job: &IdeaJob, end: &RunEnd, cost: Option<f64>) -> Result<()> {
        let (project, id, owner) = (job.context.project, job.idea, job.context.owner);
        if let Err(error) = self.keep_unfinished(owner) {
            warn!(%error, idea = id.0, "could not keep an unfinished message");
        }
        let active = self.runs.remove(&owner);
        let size = active.and_then(|active| active.context_size);
        if let (RunEnd::Incomplete, Some(last)) = (end, job.last) {
            self.store.set_idea_delivered(project, id, last)?;
        }
        self.store
            .end_idea_run(job.context.run, id, end, size, cost)?;
        self.idea_changed(project, id)?;
        self.announce(project)
    }

    /// Tells the clients the short form of an idea. Every change of an idea ends with this.
    pub(crate) fn idea_changed(&mut self, project: ProjectId, id: IdeaId) -> Result<()> {
        let idea = self.store.idea_summary(project, id)?;
        self.publish(project, Event::IdeaChanged { idea });
        Ok(())
    }
}

/// The decisions and the draft of an idea, for a new session of its agent or for the architect.
pub(crate) fn settled(idea: &Idea, is_for_agent: bool) -> Option<String> {
    let (agent, newest) = match is_for_agent {
        true => ("you", "Your newest draft"),
        false => ("the agent of the idea", "The newest draft"),
    };
    let mut parts = Vec::new();
    if !idea.decisions.is_empty() {
        let decisions = idea.decisions.iter().map(|decision| {
            let mut messages = idea.messages.iter();
            let answer = decision
                .question
                .and_then(|asked| messages.find(|message| message.closes == Some(asked)));
            let by = match (
                answer.and_then(|answer| answer.settled_by.as_ref()),
                decision.by,
            ) {
                (Some(by @ (SettledBy::Connected { .. } | SettledBy::Architect { .. })), _) => {
                    by.to_string()
                }
                (_, Author::User) => "the user".into(),
                (_, Author::Planner | Author::Mcp) => agent.into(),
            };
            let from = decision.question;
            let from = from.map(|question| format!(", from question {}", question.0));
            format!(
                "- {}: {} (decided by {by}{})",
                decision.id.0,
                decision.text,
                from.unwrap_or_default()
            )
        });
        let decisions = decisions.collect::<Vec<_>>().join("\n");
        parts.push(format!("The decisions so far:\n\n{decisions}"));
    }
    if !idea.draft.edits.is_empty() {
        let edits = serde_json::to_string(&idea.draft.edits).expect("edits are valid JSON");
        parts.push(format!("{newest}, as edits of the plan:\n\n{edits}"));
        parts.extend(misfit(idea));
    }
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// What the agent has to know if the idea was opened again after its draft became tasks.
fn planned(id: IdeaId, graph: &Graph) -> String {
    let tasks = graph.tasks.iter().filter(|task| task.idea == Some(id));
    let tasks: Vec<_> = tasks.map(|task| task.id).collect();
    let tasks = match tasks.is_empty() {
        true => "none of its tasks is there any more".into(),
        false => format!("these tasks come from it: {}", listed(&tasks)),
    };
    format!(
        "The user has put an earlier draft of this idea into the plan, and {tasks}. Questions that \
         were open then are closed. A new draft must only have what is still missing. The \
         decisions also count for the tasks in the plan."
    )
}

/// The plan can change after the draft was made, and the agent hears about that only here.
fn misfit(idea: &Idea) -> Option<String> {
    let misfit = idea.draft.misfit.as_ref()?;
    Some(format!(
        "The draft does not fit the plan any more: {misfit}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::AgentEvent;
    use crate::config::PROJECT_FILE;
    use crate::server::tests::{connect, state, write_earlier};
    use crate::store::RunId;
    use crate::writing::Step;
    use choreographer_core::activity::What;
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::graph::{Reference, TaskId};
    use choreographer_core::protocol::{AgentCall, Command, ServerMessage, SignedCall, Speaker};
    use choreographer_core::question::Part;
    use choreographer_core::usage::{ContextOf, Purpose};
    use serde_json::json;
    use std::path::Path;
    use std::sync::mpsc::Receiver;

    #[test]
    fn a_client_hears_of_every_change_of_an_idea() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let received = connect(&mut state, project);
        let path = temp.path().to_owned();
        let start = Command::StartIdea {
            path: path.clone(),
            text: "Offline mode".into(),
            images: Vec::new(),
        };
        let Reply::Idea(idea) = state.execute(1, start).unwrap() else {
            panic!("unexpected reply");
        };
        let id = idea.summary.id;
        let parts = [Part::new("Which one?", &["left"])];
        let asked = state.store.ask_in_idea(project, id, &parts).unwrap();
        let answer = Command::AnswerIdea {
            path: path.clone(),
            idea: id,
            question: QuestionId(asked.id),
            answers: vec![Answer::option(1)],
        };
        state.execute(1, answer).unwrap();
        state
            .execute(1, Command::CloseIdea { path, idea: id })
            .unwrap();

        let events = received.try_iter().map(|message| match message {
            ServerMessage::Event(event) => match *event {
                Event::IdeaChanged { idea } => format!("{:?}", idea.state),
                Event::IdeaMessage { message, .. } => message.text,
                Event::IdeaQuestionsChanged { questions, .. } => {
                    format!("{} open", questions.len())
                }
                other => panic!("unexpected event: {other:?}"),
            },
            other => panic!("unexpected message: {other:?}"),
        });
        let events: Vec<_> = events.collect();
        assert_eq!(events, ["Open", "left", "0 open", "Open", "Closed"]);
    }

    struct Ideas {
        state: State,
        paths: Paths,
        project: ProjectId,
        received: Receiver<ServerMessage>,
    }

    impl Ideas {
        fn new(temp: &Path) -> Self {
            let (paths, mut state) = state(temp);
            // The tests must not depend on the disk.
            state.global.config.min_free_disk_gb = 0;
            let project = state.store.project_at(temp).unwrap().id;
            let received = connect(&mut state, project);
            Self {
                state,
                paths,
                project,
                received,
            }
        }

        fn idea(&mut self, text: &str) -> IdeaId {
            self.state
                .store
                .start_idea(self.project, text, &[])
                .unwrap()
        }

        fn start(&mut self) -> Option<IdeaJob> {
            self.state.start_idea_turn(&self.paths).unwrap()
        }

        fn end(&mut self, job: &IdeaJob, end: &RunEnd) {
            self.state.end_idea_turn(job, end, None).unwrap();
        }

        /// Lets the agent begin a session and do something.
        fn works(&mut self, job: &IdeaJob, session: &str, events: &[AgentEvent]) {
            let provider = job.context.agent.provider;
            let (store, run) = (&mut self.state.store, job.context.run);
            store
                .set_session(job.context.owner, provider, Some(session))
                .unwrap();
            store.set_run_session(run, Some(session)).unwrap();
            for event in events {
                self.state.happened(&job.context, event);
            }
        }

        fn call(&mut self, job: &IdeaJob, call: serde_json::Value) -> Result<String> {
            let call = AgentCall::Idea(serde_json::from_value(call).unwrap());
            match self.state.agent_call(&job.context.token, call)? {
                Reply::Text { text } => Ok(text),
                other => panic!("unexpected reply: {other:?}"),
            }
        }

        /// What the client heard since the last time, in short.
        fn events(&self) -> Vec<String> {
            let events = self.received.try_iter().map(|message| match message {
                ServerMessage::Event(event) => match *event {
                    Event::IdeaChanged { idea } if idea.has_draft => "idea with draft".into(),
                    Event::IdeaChanged { .. } => "idea".into(),
                    Event::IdeaMessage { .. } => "message".into(),
                    Event::IdeaQuestionsChanged { questions, .. } => {
                        format!("{} open", questions.len())
                    }
                    Event::IdeaDecisionsChanged { decisions, .. } => {
                        let [decision] = decisions.as_slice() else {
                            panic!("unexpected decisions: {decisions:?}");
                        };
                        format!("{} by {}", decision.text, decision.by.as_str())
                    }
                    Event::IdeaDraftChanged { draft, .. } => {
                        format!("draft of {}", draft.edits.len())
                    }
                    other => panic!("unexpected event: {other:?}"),
                },
                other => panic!("unexpected message: {other:?}"),
            });
            events.collect()
        }

        fn texts(&mut self, id: IdeaId) -> Vec<(String, bool)> {
            let idea = self.state.store.idea(self.project, id).unwrap();
            let messages = idea.messages.into_iter();
            messages.map(|one| (one.text, one.is_unfinished)).collect()
        }
    }

    fn task(depends_on: &[i64]) -> Edit {
        Edit::AddTask {
            key: "a".into(),
            milestone: None,
            title: "Rails".into(),
            description: "x".into(),
            depends_on: depends_on.iter().copied().map(Reference::Id).collect(),
        }
    }

    fn draft(depends_on: &[i64]) -> serde_json::Value {
        json!({ "tool": "set_draft", "edits": [task(depends_on)] })
    }

    fn piece(text: &str) -> AgentEvent {
        AgentEvent::Writes(Step::Piece(text.into()))
    }

    fn message(job: &IdeaJob, text: &str) -> AgentEvent {
        let mut reader = job.context.reader.lock().unwrap();
        AgentEvent::Did(reader.ours(What::Message { text: text.into() }, 0))
    }

    #[test]
    fn two_ideas_and_the_planner_only_get_their_own_messages() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let [one, two] = ["Trains", "Boats"].map(|text| ideas.idea(text));
        ideas
            .state
            .say(project, Speaker::User, "Hello planner")
            .unwrap();
        let planner = ideas.state.start_planner(&ideas.paths).unwrap().unwrap();
        let jobs = [ideas.start().unwrap(), ideas.start().unwrap()];
        assert!(ideas.start().is_none(), "each has one turn at a time");
        assert_eq!(jobs[0].prompt, "The user writes:\n\nTrains");
        assert_eq!(jobs[1].prompt, "The user writes:\n\nBoats");
        assert!(planner.prompt.contains("Hello planner"));
        assert!(!planner.prompt.contains("Trains"), "{}", planner.prompt);

        let _ = ideas.received.try_iter().count();
        ideas.works(&jobs[0], "a", &[AgentEvent::Model("big".into())]);
        ideas.works(&jobs[1], "b", &[piece("Which bo")]);
        ideas.state.show_text(jobs[1].context.owner);
        let Reply::Idea(read) = ideas.state.read_idea(project, two).unwrap() else {
            panic!("unexpected reply");
        };
        assert_eq!(read.agent_text, "Which bo");
        assert!(read.agent_now.is_some() && read.summary.is_working);
        let answer = message(&jobs[0], "Which trains?");
        ideas.works(&jobs[0], "a", &[answer]);
        for received in ideas.received.try_iter() {
            let ServerMessage::Event(event) = received else {
                panic!("unexpected message");
            };
            let (Event::IdeaChanged { .. }
            | Event::IdeaMessage {
                idea: IdeaId(1), ..
            }
            | Event::IdeaText {
                idea: IdeaId(2), ..
            }
            | Event::IdeaNow { .. }) = *event
            else {
                panic!("unexpected event: {event:?}");
            };
        }
        assert_eq!(ideas.state.store.chat(project, 9).unwrap().len(), 1);

        // What arrives now is for the next turn, which goes on with the same session.
        let store = &mut ideas.state.store;
        store.tell_idea(project, one, "Fast ones", &[]).unwrap();
        for job in &jobs {
            ideas.end(job, &RunEnd::Incomplete);
        }
        let next = ideas.start().unwrap();
        assert_eq!((next.idea, next.session.as_deref()), (one, Some("a")));
        assert_eq!(next.prompt, "The user writes:\n\nFast ones");
        assert!(ideas.start().is_none());
    }

    #[test]
    fn an_unfinished_turn_delivers_again_and_failures_wait_for_the_user() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let id = ideas.idea("Trains");
        let job = ideas.start().unwrap();
        ideas.works(&job, "a", &[piece("Let us")]);
        ideas.end(&job, &RunEnd::Interrupted);
        let expected = [("Trains".into(), false), ("Let us".into(), true)];
        assert_eq!(ideas.texts(id), expected);

        let failed = RunEnd::Failed("no such model".into());
        for (count, end) in [(1, failed), (3, RunEnd::Crashed)] {
            for _ in 0..count {
                let job = ideas.start().unwrap();
                assert!(job.prompt.contains("The user writes:\n\nTrains"));
                ideas.end(&job, &end);
            }
            assert!(ideas.start().is_none());
            let summary = ideas.state.store.idea_summary(project, id).unwrap();
            assert!(summary.problem.is_some() && !summary.is_working);
            let store = &mut ideas.state.store;
            store.tell_idea(project, id, "Try again", &[]).unwrap();
        }
        assert!(ideas.start().is_some());
    }

    #[test]
    fn closing_an_idea_ends_its_turn_and_reopening_goes_on() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let id = ideas.idea("Trains");
        let job = ideas.start().unwrap();
        ideas.works(&job, "a", &[piece("Let us")]);
        ideas.state.close_idea(project, id).unwrap();
        let stop = ideas.state.runs[&job.context.owner].stop.clone();
        assert_eq!(stop, Some(Stop::Cancel));
        // Claude reports what it had as a whole message, and the user can be faster than that.
        ideas.state.reopen_idea(project, id).unwrap();
        let late = message(&job, "Let us");
        ideas.works(&job, "a", &[late]);
        assert!(ideas.start().is_none(), "the old turn has not ended");
        ideas.end(&job, &RunEnd::Cancelled);
        let expected = [("Trains".into(), false), ("Let us".into(), true)];
        assert_eq!(ideas.texts(id), expected);

        let next = ideas.start().unwrap();
        assert_eq!(next.session.as_deref(), Some("a"));
        assert_eq!(next.prompt, "The user writes:\n\nTrains");
    }

    #[test]
    fn a_session_that_is_too_large_is_followed_by_one_with_the_whole_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let id = ideas.idea("Trains");
        for number in 0..40 {
            let store = &mut ideas.state.store;
            let text = format!("Wish {number}.");
            store.tell_idea(project, id, &text, &[]).unwrap();
        }
        let job = ideas.start().unwrap();
        let parts = [Part::new("Which one?", &["left"])];
        let store = &mut ideas.state.store;
        let asked = QuestionId(store.ask_in_idea(project, id, &parts).unwrap().id);
        store
            .add_decision(project, id, "Only fast ones", Author::User, None)
            .unwrap();
        let draft = [Edit::AddMilestone {
            key: "a".into(),
            title: "Rails".into(),
            goal: String::new(),
        }];
        store.set_idea_draft(project, id, &draft).unwrap();
        let size = |size| [AgentEvent::ContextSize(size)];
        ideas.works(&job, "a", &size(MAX_CONTEXT));
        ideas.end(&job, &RunEnd::Incomplete);

        let answer = [Answer::option(1)];
        let store = &mut ideas.state.store;
        store
            .answer_idea(project, id, asked, &answer, By::User)
            .unwrap();
        let job = ideas.start().unwrap();
        assert_eq!(job.session.as_deref(), Some("a"), "it is not too large");
        assert!(!job.prompt.contains("Wish"), "{}", job.prompt);
        ideas.works(&job, "a", &size(MAX_CONTEXT + 1));
        ideas.end(&job, &RunEnd::Incomplete);

        let store = &mut ideas.state.store;
        store.tell_idea(project, id, "Go on", &[]).unwrap();
        let job = ideas.start().unwrap();
        assert_eq!(job.session, None);
        for text in [
            "user: Trains",
            "user: Wish 0.",
            "user: Wish 39.",
            "Which one?",
            "user: left",
            "Only fast ones (decided by the user)",
            "\"Rails\"",
            "The user writes:\n\nGo on",
        ] {
            assert_eq!(
                job.prompt.matches(text).count(),
                1,
                "{text}: {}",
                job.prompt
            );
        }
        // The size was that of the old session.
        ideas.works(&job, "b", &[]);
        ideas.end(&job, &RunEnd::Interrupted);
        assert_eq!(ideas.start().unwrap().session.as_deref(), Some("b"));
    }

    #[test]
    fn an_answer_of_a_connected_agent_is_not_taken_for_the_users() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let (project, id) = (ideas.project, ideas.idea("Trains"));
        let job = ideas.start().unwrap();
        let store = &mut ideas.state.store;
        let parts = [Part::new("Which one?", &["left"])];
        let asked = QuestionId(store.ask_in_idea(project, id, &parts).unwrap().id);
        ideas.works(&job, "a", &[]);
        ideas.end(&job, &RunEnd::Incomplete);
        let codex = By::Connected {
            name: "Codex",
            reason: "Faster",
        };
        let answer = [Answer::option(1)];
        ideas
            .state
            .answer_idea(project, id, asked, &answer, codex)
            .unwrap();
        let job = ideas.start().unwrap();
        let expected = format!(
            "The connected agent \"Codex\" (not the user) answers your question {}, Which one?:\
             \n\nleft",
            asked.0
        );
        assert_eq!(job.prompt, expected);
        ideas.end(&job, &RunEnd::Incomplete);

        let idea = ideas.state.store.idea(project, id).unwrap();
        let earlier = earlier(&ideas.paths, project, &idea.messages, &[], &mut Vec::new());
        let earlier = earlier.unwrap();
        let expected = "connected agent (not the user): left";
        assert!(earlier.contains(expected), "{earlier}");
    }

    /// Writes as Codex, with a revision for feedback on a draft.
    fn advise(ideas: &mut Ideas, idea: IdeaId, revision: Option<i64>) -> Result<String> {
        let text = "Use \u{1b}[31msteel".into();
        let call = match revision {
            Some(revision) => SignedCall::SuggestIdeaChanges {
                idea,
                revision,
                text,
            },
            None => SignedCall::TellIdea { idea, text },
        };
        ideas.state.signed_call(ideas.project, "Codex", call)
    }

    fn permit(temp: &Path, state: &mut State) {
        write_earlier(&temp.join(PROJECT_FILE), "[mcp]\nmessage_ideas = true");
        let permission = Permission::MessageIdeas;
        state.confirm_permission(temp, permission).unwrap();
    }

    #[test]
    fn feedback_needs_the_permission_and_the_draft_that_waits() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let (project, id) = (ideas.project, ideas.idea("Trains"));
        let refused = |ideas: &mut Ideas, revision, expected: &str| {
            let error = advise(ideas, id, revision).unwrap_err().0;
            assert!(error.contains(expected), "{error}");
        };
        refused(&mut ideas, None, "message_ideas = true");
        permit(temp.path(), &mut ideas.state);
        refused(&mut ideas, Some(1), "no draft yet. Use tell_idea");

        let job = ideas.start().unwrap();
        ideas.works(&job, "a", &[]);
        ideas.call(&job, draft(&[])).unwrap();
        let mut other = task(&[]);
        if let Edit::AddTask { title, .. } = &mut other {
            *title = "Steel".into();
        }
        let store = &mut ideas.state.store;
        store.set_idea_draft(project, id, &[other.clone()]).unwrap();
        ideas.end(&job, &RunEnd::Incomplete);
        refused(
            &mut ideas,
            Some(1),
            "That is revision 2. Read it with read_idea",
        );
        let told = advise(&mut ideas, id, Some(2)).unwrap();
        assert!(told.contains("in its next turn"), "{told}");
        let prompt = ideas.start().unwrap().prompt;
        let start = "The connected agent \"Codex\" (not the user) writes about revision 2 of the \
                     draft. This is only advice: it is not from the user";
        assert!(prompt.starts_with(start), "{prompt}");
        assert!(prompt.ends_with(":\n\nUse steel"), "{prompt}");
        let idea = ideas.state.store.idea(project, id).unwrap();
        let earlier = earlier(&ideas.paths, project, &idea.messages, &[], &mut Vec::new());
        let expected = "the connected agent \"Codex\" (not the user) about revision 2 of the \
                        draft, only advice: Use steel";
        assert!(earlier.unwrap().contains(expected));

        let store = &mut ideas.state.store;
        store.set_idea_draft(project, id, &[]).unwrap();
        refused(&mut ideas, Some(2), "revision 3 removed it. Use tell_idea");
        let store = &mut ideas.state.store;
        store.set_idea_draft(project, id, &[other.clone()]).unwrap();
        store.plan_idea(project, id, &[other]).unwrap();
        refused(&mut ideas, Some(4), "Only the user can open it again");
        refused(&mut ideas, None, "Only the user can open it again");
        ideas.state.reopen_idea(project, id).unwrap();
        refused(&mut ideas, Some(4), "became tasks. Use tell_idea");
    }

    #[test]
    fn connected_agents_write_only_a_few_times_until_the_user_does() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let (project, id) = (ideas.project, ideas.idea("Trains"));
        permit(temp.path(), &mut ideas.state);
        let store = &mut ideas.state.store;
        store.set_idea_draft(project, id, &[task(&[])]).unwrap();
        for revision in [None, Some(1), None] {
            advise(&mut ideas, id, revision).unwrap();
        }
        let refused = |ideas: &mut Ideas, revision| {
            let error = advise(ideas, id, revision).unwrap_err().0;
            assert!(error.contains("at most 3 messages in a row"), "{error}");
        };
        refused(&mut ideas, None);
        let parts = [Part::new("Which one?", &["left"])];
        let ask = |ideas: &mut Ideas| {
            let store = &mut ideas.state.store;
            QuestionId(store.ask_in_idea(project, id, &parts).unwrap().id)
        };
        let answer = [Answer::option(1)];
        let codex = By::Connected {
            name: "Codex",
            reason: "Faster",
        };
        let asked = ask(&mut ideas);
        let state = &mut ideas.state;
        state
            .answer_idea(project, id, asked, &answer, codex)
            .unwrap();
        refused(&mut ideas, Some(1));
        let asked = ask(&mut ideas);
        let state = &mut ideas.state;
        state
            .answer_idea(project, id, asked, &answer, By::User)
            .unwrap();
        advise(&mut ideas, id, None).unwrap();
        ideas.state.global.config.max_idea_messages = 1;
        let error = advise(&mut ideas, id, None).unwrap_err().0;
        assert!(error.contains("at most 1 messages"), "{error}");

        ideas.state.tell_idea(project, id, "Go on", &[]).unwrap();
        for _ in 0..3 {
            if let Some(job) = ideas.start() {
                ideas.end(&job, &RunEnd::Failed("No model".into()));
            }
        }
        let told = advise(&mut ideas, id, None).unwrap();
        assert!(
            told.contains("has failed, and goes on only after"),
            "{told}"
        );
        assert!(ideas.start().is_none());
    }

    #[test]
    fn the_agent_of_an_idea_only_reads_the_plan() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        ideas.idea("Trains");
        let job = ideas.start().unwrap();
        let mut call = |call: serde_json::Value| {
            let call = AgentCall::Plan(serde_json::from_value(call).unwrap());
            ideas.state.agent_call(&job.context.token, call)
        };
        call(json!({ "tool": "read_plan" })).unwrap();
        call(json!({ "tool": "search", "text": "x" })).unwrap();
        call(json!({ "tool": "read_documentation", "words": "max_workers" })).unwrap();
        call(json!({ "tool": "read_settings" })).unwrap();
        for refused in [
            json!({ "tool": "change_plan", "revision": 0, "reason": "x", "edits": [] }),
            json!({ "tool": "cancel_work", "task": 1, "reason": "x" }),
            json!({ "tool": "pause_work", "task": 1, "reason": "x" }),
        ] {
            let error = call(refused).unwrap_err();
            assert_eq!(error.0, "this tool is not for you");
        }
    }

    #[test]
    fn the_agent_of_an_idea_asks_decides_and_drafts() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let id = ideas.idea("Trains");
        let job = ideas.start().unwrap();
        let revision = ideas.state.store.graph(project).unwrap().0;
        let _ = ideas.received.try_iter().count();

        let ask = json!({ "tool": "ask_user", "parts": [Part::new("Which one?", &["left"])] });
        let asked = ideas.call(&job, ask).unwrap();
        let question = ideas.state.store.open_idea_questions(project, id).unwrap()[0].id;
        assert!(asked.contains(&format!("question {}", question.0)));
        let record = json!({
            "tool": "record_decision", "text": "Fast ones", "by": "user", "question": question
        });
        let recorded = ideas.call(&job, record).unwrap();
        let decision = ideas.state.store.idea_decisions(project, id).unwrap()[0].id;
        assert!(recorded.contains(&format!("decision {}", decision.0)));
        for call in [
            json!({ "tool": "withdraw_question", "question": question }),
            json!({ "tool": "change_decision", "decision": decision, "text": "All", "by": "agent" }),
            draft(&[]),
        ] {
            ideas.call(&job, call).unwrap();
        }
        // The refused draft changes nothing, so the clients hear nothing of it.
        let error = ideas.call(&job, draft(&[7])).unwrap_err();
        assert!(error.0.contains("task 7, which does not exist"), "{error}");
        assert_eq!(
            ideas.events(),
            [
                "message",
                "1 open",
                "idea",
                "Fast ones by user",
                "idea",
                "message",
                "0 open",
                "idea",
                "All by planner",
                "idea",
                "draft of 1",
                "idea with draft",
            ]
        );
        assert!(ideas.state.store.chat(project, 9).unwrap().is_empty());
        assert_eq!(ideas.state.store.graph(project).unwrap().0, revision);

        // A new session knows what was settled.
        ideas.end(&job, &RunEnd::Incomplete);
        let store = &mut ideas.state.store;
        store.tell_idea(project, id, "Go on", &[]).unwrap();
        let job = ideas.start().unwrap();
        let from = format!("All (decided by you, from question {})", question.0);
        assert!(job.prompt.contains(&from), "{}", job.prompt);
        assert!(job.prompt.contains("\"Rails\""), "{}", job.prompt);

        ideas
            .call(
                &job,
                json!({ "tool": "remove_decision", "decision": decision }),
            )
            .unwrap();
        let _ = ideas.received.try_iter().count();
        ideas
            .call(&job, json!({ "tool": "set_draft", "edits": [] }))
            .unwrap();
        let idea = ideas.state.store.idea(project, id).unwrap();
        assert!(idea.decisions.is_empty() && idea.draft.edits.is_empty());
        let events = ideas.events();
        assert_eq!(events, ["draft of 0", "idea"]);

        ideas.state.close_idea(project, id).unwrap();
        let error = ideas.call(&job, draft(&[])).unwrap_err();
        assert!(error.0.contains("closed"), "{error}");
    }

    #[test]
    fn putting_an_idea_into_the_plan_ends_its_turn_and_its_questions() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let id = ideas.idea("Trains");
        let job = ideas.start().unwrap();
        let ask = json!({ "tool": "ask_user", "parts": [Part::new("Which one?", &["left"])] });
        let record = json!({ "tool": "record_decision", "text": "Fast ones", "by": "user" });
        for call in [ask, record, draft(&[])] {
            ideas.call(&job, call).unwrap();
        }
        ideas.works(&job, "a", &[piece("Let us")]);
        let accept = |edits: Vec<Edit>| Command::PlanIdea {
            path: temp.path().to_owned(),
            idea: id,
            draft: edits,
        };
        // A refusal does not disturb the agent.
        assert!(ideas.state.execute(1, accept(Vec::new())).is_err());
        assert_eq!(ideas.state.runs[&job.context.owner].stop, None);
        assert_eq!(ideas.texts(id).len(), 2);

        let _ = ideas.received.try_iter().count();
        ideas.state.execute(1, accept(vec![task(&[])])).unwrap();
        let stop = ideas.state.runs[&job.context.owner].stop.clone();
        assert_eq!(stop, Some(Stop::Cancel));
        let idea = ideas.state.store.idea(project, id).unwrap();
        assert!(idea.questions.is_empty() && idea.summary.open_questions == 0);
        let last = idea.messages.last().unwrap();
        assert!(last.text.contains("Which one?") && last.speaker == Speaker::Event);
        let mut events = Vec::new();
        for received in ideas.received.try_iter() {
            let ServerMessage::Event(event) = received else {
                panic!("unexpected message");
            };
            events.push(match *event {
                Event::IdeaQuestionsChanged { questions, .. } if questions.is_empty() => {
                    "questions"
                }
                Event::IdeaDraftChanged { draft, .. } if draft.edits.is_empty() => "draft",
                Event::IdeaChanged { idea } if !idea.has_draft => "idea",
                Event::Chat { .. } => "chat",
                Event::PlanChanged { plan } if plan.graph.tasks[0].idea == Some(id) => "plan",
                _ => continue,
            });
        }
        assert_eq!(events, ["questions", "draft", "idea", "chat", "plan"]);

        // The user never wrote to the planner, but it hears about the tasks.
        let planner = ideas.state.start_planner(&ideas.paths).unwrap().unwrap();
        assert!(planner.prompt.contains("the idea \"Trains\""));
        let mut read = |decisions| {
            let task = TaskId(1);
            let call = PlanCall::ReadTask { task, decisions };
            let read = ideas.state.plan_call(project, Author::Planner, None, call);
            read.unwrap()
        };
        let decision = r#""decided_by":"user","text":"Fast ones""#;
        assert!(read(true).contains(decision), "{}", read(true));
        let short = read(false);
        assert!(!short.contains("Fast ones"), "{short}");
        assert!(short.contains(r#""decisions":"1, which read_task returns"#));
        assert!(short.contains(r#""title":"Trains""#));

        // The turn has not ended yet, but it is too late for another draft.
        ideas.state.reopen_idea(project, id).unwrap();
        assert!(ideas.call(&job, draft(&[])).is_err());
        ideas.end(&job, &RunEnd::Cancelled);
        let job = ideas.start().unwrap();
        assert!(
            job.prompt.contains("these tasks come from it: 1."),
            "{}",
            job.prompt
        );
        // Only the planner has to ask for the decisions.
        let read = json!({ "tool": "read_task", "task": 1 });
        let read = AgentCall::Plan(serde_json::from_value(read).unwrap());
        let read = ideas.state.agent_call(&job.context.token, read);
        assert!(format!("{read:?}").contains("Fast ones"), "{read:?}");
    }

    #[test]
    fn the_agent_hears_that_its_draft_does_not_fit_any_more() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let change = |ideas: &mut Ideas, edit| {
            let call = PlanCall::ChangePlan {
                revision: ideas.state.store.graph(project).unwrap().0,
                reason: "Test".into(),
                because_of: Vec::new(),
                edits: vec![edit],
            };
            let changed = ideas.state.plan_call(project, Author::User, None, call);
            changed.unwrap();
        };
        change(&mut ideas, task(&[]));
        let id = ideas.idea("Trains");
        let job = ideas.start().unwrap();
        ideas.works(&job, "a", &[]);
        ideas.call(&job, draft(&[1])).unwrap();
        ideas.end(&job, &RunEnd::Incomplete);

        let task = Reference::Id(1);
        change(&mut ideas, Edit::RemoveTask { task });
        let store = &mut ideas.state.store;
        store.tell_idea(project, id, "Go on", &[]).unwrap();
        let job = ideas.start().unwrap();
        assert_eq!(job.session.as_deref(), Some("a"));
        let misfit = "The draft does not fit the plan any more";
        assert!(job.prompt.contains(misfit), "{}", job.prompt);
    }

    #[test]
    fn only_the_agent_of_an_idea_can_change_it() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        ideas.idea("Trains");
        let others = [
            (Owner::Planner(project), Role::Planner),
            (Owner::Assignment(AssignmentId(1)), Role::Worker),
            (Owner::Assignment(AssignmentId(2)), Role::Reviewer),
        ];
        for (number, (owner, role)) in (90..).zip(others) {
            let token = format!("token {number}");
            let mut active = Active::new(RunId(number), project, None, token.clone());
            active.role = role;
            ideas.state.runs.insert(owner, active);
            for call in [
                json!({ "tool": "ask_user", "parts": [Part::new("Which one?", &[])] }),
                json!({ "tool": "withdraw_question", "question": 1 }),
                json!({ "tool": "record_decision", "text": "x", "by": "user" }),
                draft(&[]),
            ] {
                let call = AgentCall::Idea(serde_json::from_value(call).unwrap());
                let error = ideas.state.agent_call(&token, call).unwrap_err();
                assert_eq!(error.0, "this tool is not for you", "{role:?}");
            }
        }
    }

    #[test]
    fn runs_of_ideas_are_not_those_of_the_planner() {
        let temp = tempfile::tempdir().unwrap();
        let mut ideas = Ideas::new(temp.path());
        let project = ideas.project;
        let add = PlanCall::ChangePlan {
            revision: 0,
            reason: "Test".into(),
            because_of: Vec::new(),
            edits: vec![Edit::AddTask {
                key: "a".into(),
                milestone: None,
                title: "Task".into(),
                description: "x".into(),
                depends_on: Vec::new(),
            }],
        };
        let added = ideas.state.plan_call(project, Author::User, None, add);
        added.unwrap();
        let store = &mut ideas.state.store;
        let run = store.start_planner_run(project, &[]).unwrap();
        store.set_run_model(run, "small").unwrap();
        store.set_run_session(run, Some("planner")).unwrap();
        store.say(project, Speaker::User, "Hello").unwrap();
        store
            .end_planner_run(run, project, &RunEnd::Incomplete, None, None)
            .unwrap();
        store.hold_task(project, TaskId(1), "later").unwrap();
        assert_eq!(store.unread_choices(project).unwrap().len(), 1);

        let idea = ideas.idea("Trains");
        // So that the turn would begin after the choice.
        std::thread::sleep(std::time::Duration::from_millis(2));
        let job = ideas.start().unwrap();
        ideas.works(&job, "a", &[AgentEvent::Model("big".into())]);
        let store = &ideas.state.store;
        let unfinished = store.unfinished_runs().unwrap();
        assert_eq!(unfinished[0].1, Owner::Idea(idea));
        let view = ideas.state.view(&store.project(project).unwrap()).unwrap();
        assert!(!view.planning);
        ideas.end(&job, &RunEnd::Incomplete);

        let store = &ideas.state.store;
        assert_eq!(store.unread_choices(project).unwrap().len(), 1);
        let model = store.planner_model(project).unwrap();
        assert_eq!(model.as_deref(), Some("small"));
        let sessions = store.sessions(project, &ContextOf::Planner).unwrap();
        assert_eq!(sessions.len(), 1);
        let runs = store.token_runs(project).unwrap();
        assert_eq!(runs.len(), 2, "its tokens belong to the project");
        assert_eq!(runs[1].purpose, Purpose::Planning);
    }
}
