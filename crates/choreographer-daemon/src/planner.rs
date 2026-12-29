//! Turns of the planner. The daemon wakes it when somebody wrote to it, when something happened
//! to the work, or when a task can start but has no specification.

use crate::agent::{Reader, Role};
use crate::config::Workspace;
use crate::images::{self, Attached};
use crate::server::{Server, State};
use crate::store::{Change, Decision, Owner, StoredAssignment, StoredProject, list_questions};
use crate::supervise::{Active, Context, mark};
use crate::worktree::Slot;
use crate::{Error, Result};
use choreographer_client::Paths;
use choreographer_core::activity::{CallState, Log};
use choreographer_core::assignment::{AssignmentId, RunEnd};
use choreographer_core::graph::{Author, Graph, Progress, Readiness, Task, TaskId};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{
    ChatMessage, Event, Plan, PlanCall, Speaker, TalkCall, TaskState,
};
use choreographer_core::question;
use choreographer_core::scheduler;
use choreographer_core::search::Hit;
use jiff::{Timestamp, tz::TimeZone};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use tracing::{info, warn};

/// How much of the conversation a new session is told.
const REMEMBERED: usize = 30;

/// How much an agent reads of what a worker did: the newest lines, and characters of each.
const ACTIVITY_LINES: usize = 500;
const ACTIVITY_LINE: usize = 2_000;

const ONLY_ANSWERED_BY: &str = "only the planner and the user can deal with questions";

pub struct PlannerJob {
    pub context: Context,
    session: Option<String>,
    pub(crate) prompt: String,
    /// The newest message that the prompt contains.
    last: Option<i64>,
}

impl Server {
    pub(crate) fn run_planner(&self, job: &PlannerJob) {
        let (project, run) = (job.context.project, job.context.run);
        info!(project = project.0, run = run.0, "planner turn started");
        let slot = Slot {
            project: &job.context.path,
            directory: self
                .paths
                .worktrees()
                .join(project.0.to_string())
                .join("planner"),
        };
        let mut cost = None;
        let end = slot
            .show_integration(&Workspace::default(), u64::MAX)
            .and_then(|_| {
                let session = job.session.as_deref();
                self.converse(
                    &job.context,
                    session,
                    &slot.directory,
                    &job.prompt,
                    &mut cost,
                )
            });
        let end = end.unwrap_or_else(|error| RunEnd::Failed(error.0));
        let end = self.stopped(&job.context).unwrap_or(end);
        info!(project = project.0, run = run.0, ?end, "planner turn ended");
        if let Err(error) = self.state().end_planner(job, &end, cost) {
            warn!(%error, project = project.0, "could not record the end of a planner turn");
        }
        self.reconcile();
    }
}

impl State {
    /// Prepares the planner's next turn, if there is a reason for one.
    pub(crate) fn start_planner(&mut self, paths: &Paths) -> Result<Option<PlannerJob>> {
        if self.closing {
            return Ok(None);
        }
        for id in self.open_projects() {
            let owner = Owner::Planner(id);
            let Some(planner) = self.store.planner(id)? else {
                continue;
            };
            let project = self.store.project(id)?;
            let view = self.view(&project)?;
            if planner.stuck
                || self.runs.contains_key(&owner)
                || !view.state.may_start_runs()
                || view.problem.is_some()
            {
                continue;
            }
            let unread = self.store.unread(id)?;
            let wanted = self.wanted_specifications(id, view.max_workers)?;
            let mut asked = Vec::new();
            for task in &wanted {
                if !self.store.specification_requested(*task)? {
                    asked.push(*task);
                }
            }
            if unread.is_empty() && asked.is_empty() {
                continue;
            }
            let provider = self.global.config.provider;
            let is_forgotten = self.store.forget_other_session(owner, provider)?;
            let session = planner.session.filter(|_| !is_forgotten);
            return self.prepare_turn(paths, project, session, &wanted, &asked);
        }
        Ok(None)
    }

    pub(crate) fn prepare_turn(
        &mut self,
        paths: &Paths,
        project: StoredProject,
        session: Option<String>,
        wanted: &[TaskId],
        asked: &[TaskId],
    ) -> Result<Option<PlannerJob>> {
        let id = project.id;
        let unread = self.store.unread(id)?;
        let mut parts = Vec::new();
        let mut shown = Vec::new();
        // The text of a message, and the images that belong to it.
        let mut whole = |message: &ChatMessage| {
            shown.extend(message.images.iter().cloned());
            let images = images::list(paths, id, &message.images);
            let parts = [message.text.as_str(), &images];
            let parts = parts.into_iter().filter(|part| !part.is_empty());
            parts.collect::<Vec<_>>().join("\n\n")
        };
        if session.is_none() {
            let first = unread.first().map_or(i64::MAX, |message| message.id);
            let chat = self.store.chat(id, REMEMBERED + unread.len())?;
            let earlier: Vec<_> = chat
                .iter()
                .filter(|message| {
                    // How a question ended belongs to it.
                    let is_said = message.speaker != Speaker::Event || message.closes.is_some();
                    message.id < first && is_said
                })
                .map(|message| {
                    let end = match message.is_unfinished {
                        true => " (interrupted before the end)",
                        false => "",
                    };
                    format!("{}{end}: {}", message.speaker.as_str(), whole(message))
                })
                .collect();
            if !earlier.is_empty() {
                let earlier = earlier.join("\n\n");
                parts.push(format!(
                    "The conversation so far:\n\n{earlier}\n\nEnd of the earlier conversation."
                ));
            }
        }
        for message in &unread {
            let from = match (message.speaker, message.closes) {
                (Speaker::User, Some(question)) => {
                    let title = question::title(&self.store.asked(question)?);
                    format!("The user answers your question {}, {title}", question.0)
                }
                (Speaker::User, None) => "The user writes".into(),
                (Speaker::Mcp, _) => "An agent that the user connected writes".into(),
                (Speaker::Event | Speaker::Planner, _) => "Event".into(),
            };
            parts.push(format!("{from}:\n\n{}", whole(message)));
        }
        if !shown.is_empty() {
            parts.push(images::DATA.into());
        }
        let choices = self.store.unread_choices(id)?;
        if !choices.is_empty() {
            let choices = choices.join("\n- ");
            parts.push(format!(
                "The user changed this about tasks. Keep it like this:\n\n\
                 - {choices}"
            ));
        }
        let open = self.store.open_questions(id)?;
        if !open.is_empty() {
            parts.push(format!(
                "These questions of yours still wait for the user. Take back with \
                 withdraw_question what is settled by now:\n\n{}",
                list_questions(&open)
            ));
        }
        let view = self.view(&project)?;
        let (revision, _) = self.store.graph(id)?;
        let free = view.max_workers.saturating_sub(view.runs);
        let mut status = format!(
            "Status: the graph is at revision {revision}. {free} of {} workers are free.",
            view.max_workers
        );
        if !wanted.is_empty() {
            let numbers: Vec<_> = wanted.iter().map(|task| task.0.to_string()).collect();
            let numbers = numbers.join(", ");
            status += &format!(" These tasks can start and need a specification: {numbers}.");
        }
        parts.push(status);

        let mut config = self.projects.load(&project.path)?.config;
        // The planner also works without trust, but then the file must not choose its program.
        if !config.untrusted(&project.trusted_commands).is_empty() {
            config.workspace.env.clear();
        }
        let run = self.store.start_planner_run(id, asked)?;
        let token = uuid::Uuid::new_v4().to_string();
        let owner = Owner::Planner(id);
        let last = unread.last().map(|message| message.id);
        let mut active = Active::new(run, id, None, token.clone());
        active.read = last;
        self.runs.insert(owner, active);
        if let Some(message) = last {
            self.store.set_planner_read(id, message)?;
            self.publish(id, Event::PlannerRead { message });
        }
        self.announce(id)?;
        self.planner_does(id);
        Ok(Some(PlannerJob {
            context: Context {
                reader: Mutex::new(Reader::new(run.0).with_whole_messages()),
                owner,
                role: Role::Planner,
                run,
                project: id,
                path: project.path,
                config,
                agent: self.global.config.agent(),
                mark: mark(paths, run),
                token,
                images: Attached {
                    all_in: Some(images::directory(paths, id)),
                    ..Attached::new(paths, id, &shown)
                },
            },
            session,
            prompt: parts.join("\n\n"),
            last,
        }))
    }

    /// Tasks that the planner should specify now, in the order of the graph: only those that can start, and only as many as
    /// there are workers, so that specifications reflect the work that was done before them.
    /// Specified tasks that still have to wait do not count, because they fill no slot.
    fn wanted_specifications(&self, project: ProjectId, workers: usize) -> Result<Vec<TaskId>> {
        let (_, graph) = self.store.graph(project)?;
        let work = self.store.work_states(project)?;
        let of = |id: TaskId| Progress::of(work.get(&id).copied());
        let prepared = scheduler::startable(&graph, &work).len();
        let waiting = |task: &&Task| graph.readiness(task, &of) == Readiness::NeedsSpecification;
        let wanted = graph.tasks.iter().filter(waiting).map(|task| task.id);
        Ok(wanted.take(workers.saturating_sub(prepared)).collect())
    }

    /// The first task that a worker can take.
    pub(crate) fn ready_task(&self, project: ProjectId) -> Result<Option<TaskId>> {
        let (_, graph) = self.store.graph(project)?;
        let work = self.store.work_states(project)?;
        Ok(scheduler::startable(&graph, &work).first().copied())
    }

    fn end_planner(&mut self, job: &PlannerJob, end: &RunEnd, cost: Option<f64>) -> Result<()> {
        let project = job.context.project;
        if let Err(error) = self.keep_unfinished(project) {
            warn!(%error, project = project.0, "could not keep an unfinished message");
        }
        self.runs.remove(&job.context.owner);
        let run = job.context.run;
        let ended = self
            .store
            .end_planner_run(run, project, end, job.last, cost)?;
        if ended.stuck {
            let reason = match end {
                RunEnd::Failed(reason) => reason.as_str(),
                _ => "it crashed several times",
            };
            self.log(
                project,
                &format!("The planner stopped: {reason}. Write to it to try again."),
            )?;
        }
        for id in ended.left_to_user {
            self.assignment_changed(id, "The planner did not answer, so the question is yours")?;
        }
        self.announce(project)
    }

    /// Adds a message to the conversation with the planner.
    pub(crate) fn say(&mut self, project: ProjectId, speaker: Speaker, text: &str) -> Result<()> {
        let message = self.store.say(project, speaker, text)?;
        self.publish(project, Event::Chat { message });
        Ok(())
    }

    /// Tells the clients that the planner asked something, or that a question was closed.
    pub(crate) fn questions_changed(
        &mut self,
        project: ProjectId,
        message: ChatMessage,
    ) -> Result<()> {
        self.publish(project, Event::Chat { message });
        let questions = self.store.open_questions(project)?;
        self.publish(project, Event::QuestionsChanged { questions });
        Ok(())
    }

    /// Tells the planner about something that happened. Without a planner, nobody listens.
    pub(crate) fn tell_planner(&mut self, project: ProjectId, text: &str) -> Result<()> {
        if self.store.planner(project)?.is_some() {
            self.say(project, Speaker::Event, text)?;
        }
        Ok(())
    }

    /// The work whose question the planner deals with in its current turn.
    fn asking(&self, project: ProjectId, task: TaskId) -> Result<AssignmentId> {
        let active = self.runs.get(&Owner::Planner(project));
        let read = active.and_then(|active| active.read);
        self.store.question_of(project, task, read)
    }

    pub(crate) fn plan(&mut self, project: ProjectId) -> Result<Plan> {
        let (revision, graph) = self.store.graph(project)?;
        let states = self.task_states(project, &graph)?;
        Ok(Plan {
            revision,
            graph,
            states,
            proposals: self.store.proposals(project)?,
        })
    }

    fn task_states(&self, project: ProjectId, graph: &Graph) -> Result<Vec<TaskState>> {
        let work = self.store.work_states(project)?;
        let of = |id: TaskId| Progress::of(work.get(&id).copied());
        let assignments: HashMap<_, _> = self.store.task_assignments(project)?;
        let states = graph.tasks.iter().map(|task| TaskState {
            task: task.id,
            progress: of(task.id),
            readiness: graph.readiness(task, &of),
            held_back_by: scheduler::held_back_by(graph, task, &work),
            assignment: assignments.get(&task.id).copied(),
        });
        Ok(states.collect())
    }

    pub(crate) fn plan_changed(&mut self, project: ProjectId) -> Result<()> {
        let plan = self.plan(project)?;
        self.has_old_images = true;
        self.publish(project, Event::PlanChanged { plan });
        Ok(())
    }

    /// Answers a call that is only for agents which the user connected.
    pub(crate) fn talk_call(&mut self, project: ProjectId, call: TalkCall) -> Result<String> {
        match call {
            TalkCall::TellPlanner { text } => {
                let text = text.trim();
                if text.is_empty() {
                    return Err(Error("the message is empty".into()));
                }
                if self.store.planner(project)?.is_none() {
                    let message = "this project has no planner yet. The user has to write to it \
                                   once in the TUI, or you can change the plan yourself";
                    return Err(Error(message.into()));
                }
                self.say(project, Speaker::Mcp, text)?;
                let project = self.store.project(project)?;
                let when = if self.view(&project)?.state.may_start_runs() {
                    "The planner answers in the conversation, which can take a minute."
                } else {
                    "The planner reads it when the user has opened the project in the TUI."
                };
                Ok(format!("Sent. {when}"))
            }
            TalkCall::ReadConversation => {
                let mut chat = self.store.chat(project, REMEMBERED)?;
                // The text has the same.
                chat.iter_mut().for_each(|message| message.asks.clear());
                Ok(json!({ "messages": chat }).to_string())
            }
            TalkCall::ReadWork { assignment } => {
                let found = self.assignment_of(project, assignment)?;
                let activity = readable(&self.activity(assignment)?);
                Ok(json!({ "work": found.shown, "activity": activity }).to_string())
            }
        }
    }

    /// Finds an assignment for a connected agent, which may only reach the project it named.
    pub(crate) fn assignment_of(
        &self,
        project: ProjectId,
        id: AssignmentId,
    ) -> Result<StoredAssignment> {
        let found = self.store.assignment(id)?;
        if found.project != project {
            return Err(Error(format!("this project has no assignment {}", id.0)));
        }
        Ok(found)
    }

    /// Answers a call to one of the planning tools.
    pub(crate) fn plan_call(
        &mut self,
        project: ProjectId,
        author: Author,
        run: Option<crate::store::RunId>,
        call: PlanCall,
    ) -> Result<String> {
        match call {
            PlanCall::ReadPlan { revision: None } => {
                let plan = self.plan(project)?;
                let tasks: Vec<_> = plan
                    .graph
                    .tasks
                    .iter()
                    .zip(&plan.states)
                    .map(|(task, state)| {
                        json!({
                            "id": task.id,
                            "title": task.title,
                            "milestone": task.milestone,
                            "depends_on": task.depends_on,
                            "has_specification": task.specification.is_some(),
                            "paths": task.paths,
                            "progress": state.progress,
                            "readiness": state.readiness,
                            "held_back_by": state.held_back_by,
                            "on_hold": task.on_hold,
                        })
                    })
                    .collect();
                let open: Vec<_> = plan
                    .proposals
                    .iter()
                    .map(|p| json!({ "id": p.id, "reason": p.reason, "edits": p.edits }))
                    .collect();
                Ok(json!({
                    "revision": plan.revision,
                    "milestones": plan.graph.milestones,
                    "tasks": tasks,
                    "proposals_waiting_for_the_user": open,
                })
                .to_string())
            }
            PlanCall::ReadPlan {
                revision: Some(revision),
            } => {
                let graph = self.store.graph_at(project, revision)?;
                Ok(json!({ "revision": revision, "graph": graph }).to_string())
            }
            PlanCall::ReadTask { task } => {
                let (_, graph) = self.store.graph(project)?;
                let found = graph.task(task);
                let found = found.ok_or_else(|| Error(format!("there is no task {}", task.0)))?;
                let assignment = self.store.task_assignments(project)?.remove(&task);
                let work = assignment.map(|id| self.store.assignment(id)).transpose()?;
                let mut answer = json!({ "task": found, "work": work.map(|work| work.shown) });
                let directory = images::directory(&self.paths, project);
                let images = found.images.iter().map(|image| {
                    let path = directory.join(&image.file);
                    json!({ "id": image.id, "name": image.name, "path": path })
                });
                answer["task"]["images"] = images.collect();
                Ok(answer.to_string())
            }
            PlanCall::ReadHistory => {
                let revisions = self.store.revisions(project)?;
                Ok(json!({ "revisions": revisions }).to_string())
            }
            PlanCall::Search { text } => Ok(listed(&self.store.search(project, &text)?)),
            PlanCall::CancelWork { task, reason } => {
                only_planner(author, "only the planner can cancel work by its task")?;
                let assignment = self.store.task_assignments(project)?.remove(&task);
                let assignment =
                    assignment.ok_or_else(|| Error(format!("nobody works on task {}", task.0)))?;
                self.cancel(assignment)?;
                let reason = reason.trim();
                self.log(
                    project,
                    &format!("The planner cancelled task {}: {reason}", task.0),
                )?;
                Ok("The work is being stopped. You are woken when the task is open again.".into())
            }
            PlanCall::AnswerQuestion {
                task,
                answer,
                answers,
            } => {
                only_planner(author, ONLY_ANSWERED_BY)?;
                let id = self.asking(project, task)?;
                let question = self.store.assignment(id)?.shown.question;
                let question = question.ok_or_else(|| Error("nobody asks anything".into()))?;
                let answers = question::from_planner(&question.parts, &answer, answers);
                let answers = answers.map_err(Error)?;
                let answer = self.store.answer(id, question.id, &answers)?;
                self.assignment_changed(id, &format!("The planner answered: {answer}"))?;
                Ok("The worker continues with your answer.".into())
            }
            PlanCall::PassOnQuestion {
                task,
                recommendation,
                options,
            } => {
                only_planner(author, ONLY_ANSWERED_BY)?;
                let recommendation = recommendation.trim();
                if recommendation.is_empty() {
                    return Err(Error("the recommendation is empty".into()));
                }
                let id = self.asking(project, task)?;
                self.store.pass_on(id, recommendation, &options)?;
                self.assignment_changed(id, "The planner left the question to you")?;
                Ok("The user sees the question with your recommendation.".into())
            }
            PlanCall::AskUser { parts } => {
                only_planner(author, "only the planner can ask the user")?;
                let message = self.store.ask_user(project, &parts)?;
                let id = message.id;
                self.questions_changed(project, message)?;
                Ok(format!(
                    "The user sees it as question {id}. Go on with what does not depend on it, or \
                     end your turn. The answer starts a new one."
                ))
            }
            PlanCall::WithdrawQuestion { question } => {
                only_planner(author, "only the planner can take its questions back")?;
                let message = self.store.withdraw(project, question).map_err(|error| {
                    Error(format!(
                        "{error}. If the user has just answered or dismissed it, you read that in \
                         your next turn"
                    ))
                })?;
                self.questions_changed(project, message)?;
                Ok("The user does not see the question any more.".into())
            }
            PlanCall::ChangePlan {
                revision,
                reason,
                edits,
            } => {
                let reason = reason.trim();
                if reason.is_empty() {
                    return Err(Error("the reason is empty".into()));
                }
                let decision = self.store.change(&Change {
                    project,
                    base: revision,
                    edits: &edits,
                    reason,
                    author,
                    run,
                })?;
                let who = match author {
                    Author::User => "You",
                    Author::Planner => "The planner",
                    Author::Mcp => "A connected agent",
                };
                let answer = match decision {
                    Decision::Applied(revision) => {
                        self.log(project, &format!("{who} changed the plan: {reason}"))?;
                        format!("Applied. The graph is now at revision {revision}.")
                    }
                    Decision::NeedsApproval(id) => {
                        self.log(project, &format!("{who} proposed a change: {reason}"))?;
                        let next = match author {
                            Author::Planner => "You will be told about the decision.",
                            _ => "The user decides about it in the Choreographer TUI.",
                        };
                        format!(
                            "This needs the user's approval and is now proposal {}. It has no \
                             effect until then. {next}",
                            id.0
                        )
                    }
                };
                self.plan_changed(project)?;
                Ok(answer)
            }
        }
    }
}

/// What a worker did, in one text for each entry and without results.
fn readable(log: &Log) -> Vec<String> {
    let entries = log.entries();
    let newest = &entries[entries.len().saturating_sub(ACTIVITY_LINES)..];
    let lines = newest.iter().map(|entry| {
        let mut line = entry.line();
        if let Some((end, _)) = line.char_indices().nth(ACTIVITY_LINE) {
            line.truncate(end);
            line.push('\u{2026}');
        }
        line + match entry.state() {
            Some(CallState::Running) => " (running)",
            Some(CallState::Failed) => " (failed)",
            Some(CallState::Unfinished) => " (not finished)",
            Some(CallState::Worked) | None => "",
        }
    });
    lines.collect()
}

/// What was found, for an agent: one line for each.
fn listed(hits: &[Hit]) -> String {
    if hits.is_empty() {
        return "Nothing has all of these words. Try fewer or shorter ones.".into();
    }
    let lines = hits.iter().map(|hit| {
        let time = Timestamp::from_millisecond(hit.at).unwrap_or_default();
        let date = time.to_zoned(TimeZone::system()).strftime("%Y-%m-%d %H:%M");
        let task = hit
            .task
            .map_or(String::new(), |task| format!(", task {}", task.0));
        format!("{:?}{task}, {date}: {}", hit.kind, hit.passage)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Refuses what connected agents must not do, although they share the planning tools.
fn only_planner(author: Author, refusal: &str) -> Result<()> {
    match author {
        Author::Planner => Ok(()),
        _ => Err(Error(refusal.into())),
    }
}
