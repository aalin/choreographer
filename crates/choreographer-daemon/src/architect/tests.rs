use super::*;
use crate::agent::AgentEvent;
use crate::config::PROJECT_FILE;
use crate::idea::IdeaJob;
use crate::planner::PlannerJob;
use crate::server::tests::{connect, state, write_earlier};
use crate::store::{Change, Wanted};
use choreographer_core::activity::What;
use choreographer_core::approach::ApproachSetting;
use choreographer_core::asked::{AskedId, Origin};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Question, Respondent};
use choreographer_core::graph::{Author, Edit, HandedOverState, Proposal};
use choreographer_core::model::Provider;
use choreographer_core::protocol::{
    AgentCall, Command, Event, LogEntry, PlanCall, ProposalCall, ProposalDecision, QuestionCall,
    QuestionDecision, ServerMessage, Speaker, WorkerCall,
};
use choreographer_core::question::{Answer, Part, QuestionId};
use choreographer_core::reached::{Stops, Waits};
use choreographer_core::settled::SettledBy;
use choreographer_core::spent::UsageKind;
use choreographer_core::usage::{Purpose, RunKind};
use std::path::PathBuf;

const SETTINGS: &str =
    "min_free_disk_gb = 0\nroles.architect = { provider = 'codex', model = 'm' }";

struct Talks {
    state: State,
    project: ProjectId,
    path: PathBuf,
    _temp: tempfile::TempDir,
}

impl Talks {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        let (_, mut state) = state(&path);
        state.global.config = toml::from_str(SETTINGS).unwrap();
        let project = state.store.project_at(&path).unwrap().id;
        let _ = connect(&mut state, project);
        state.store.tell(project, "Plan trains", &[]).unwrap();
        Self {
            state,
            project,
            path,
            _temp: temp,
        }
    }

    fn planner_turn(&mut self) -> Option<PlannerJob> {
        let paths = self.state.paths.clone();
        self.state.start_planner(&paths).unwrap()
    }

    fn idea_turn(&mut self) -> Option<IdeaJob> {
        let paths = self.state.paths.clone();
        self.state.start_idea_turn(&paths).unwrap()
    }

    fn architect(&mut self) -> Option<ArchitectJob> {
        let paths = self.state.paths.clone();
        self.state.start_architect(&paths).unwrap()
    }

    fn ask(&mut self, context: &Context, question: &str) -> Result<String> {
        let question = question.into();
        let call = AgentCall::AskArchitect { question };
        match self.state.agent_call(&context.token, call)? {
            Reply::Text { text } => Ok(text),
            other => panic!("unexpected reply: {other:?}"),
        }
    }

    /// Ends the turn of the planner, as if it had read everything.
    fn end_planner(&mut self, job: &PlannerJob) {
        let (run, project) = (job.context.run, self.project);
        let last = self.state.store.chat(project, 99).unwrap();
        let last = last.iter().map(|message| message.id).max();
        self.state.runs.remove(&job.context.owner);
        let store = &mut self.state.store;
        store
            .end_planner_run(run, project, &RunEnd::Incomplete, last, None)
            .unwrap();
    }

    /// Lets the architect begin a session and write these messages.
    fn writes(&mut self, job: &ArchitectJob, session: &str, messages: &[&str]) {
        let (owner, provider) = (job.context.owner, job.context.agent.provider);
        let store = &mut self.state.store;
        store.set_session(owner, provider, Some(session)).unwrap();
        store
            .set_run_session(job.context.run, Some(session))
            .unwrap();
        for text in messages {
            let text = (*text).into();
            let entry = job.context.reader.lock().unwrap();
            let entry = { entry }.ours(What::Message { text }, 0);
            self.state.happened(&job.context, &AgentEvent::Did(entry));
        }
    }

    fn end(&mut self, job: &ArchitectJob, end: &RunEnd) -> Option<ArchitectJob> {
        self.state.end_architect(job, end, Some(0.5)).unwrap()
    }

    fn chat(&self) -> Vec<ChatMessage> {
        self.state.store.chat(self.project, 99).unwrap()
    }

    /// Asks as the planner, and lets the question end like this.
    fn asks_and_ends(&mut self, end: &RunEnd) {
        let turn = self.planner_turn().unwrap();
        self.ask(&turn.context, "Good?").unwrap();
        self.end_planner(&turn);
        let job = self.architect().unwrap();
        assert!(self.end(&job, end).is_none());
    }
}

#[test]
fn a_question_of_the_planner_is_answered_and_starts_its_next_turn() {
    let mut talks = Talks::new();
    let turn = talks.planner_turn().unwrap();
    talks.ask(&turn.context, "Rails\u{1b}[31m first?").unwrap();
    assert!(talks.ask(&turn.context, "And now?").is_err(), "one at once");

    // It works beside the planner and takes no slot.
    let job = talks.architect().unwrap();
    assert_eq!(job.context.agent.provider, Provider::Codex);
    assert!(job.prompt.ends_with("The planner asks:\n\nRails first?"));
    let stored = talks.state.store.project(talks.project).unwrap();
    let view = talks.state.view(&stored).unwrap();
    assert!(view.planning && view.architect_since.is_some());
    assert_eq!(view.runs, 0);
    talks.end_planner(&turn);
    assert!(talks.planner_turn().is_none(), "nothing wakes it yet");

    // It reads the plan, and can do nothing else.
    let read = serde_json::json!({ "tool": "read_plan" });
    let read: PlanCall = serde_json::from_value(read).unwrap();
    let change = serde_json::json!({ "tool": "cancel_work", "task": 1, "reason": "x" });
    let change: PlanCall = serde_json::from_value(change).unwrap();
    let token = &job.context.token;
    assert!(talks.state.agent_call(token, AgentCall::Plan(read)).is_ok());
    for call in [
        AgentCall::Plan(change),
        AgentCall::AskArchitect {
            question: "x".into(),
        },
    ] {
        assert!(talks.state.agent_call(token, call).is_err());
    }

    talks.writes(&job, "s", &["I read the code.", "Stations \u{1b}[1mfirst."]);
    talks.end(&job, &RunEnd::Incomplete);
    let chat = talks.chat();
    let [_, question, answer] = &chat[..] else {
        panic!("{chat:?}");
    };
    assert_eq!(question.speaker, Speaker::Planner);
    assert!(question.for_architect && !answer.for_architect);
    assert_eq!(
        (answer.speaker, &*answer.text),
        (Speaker::Architect, "Stations first.")
    );
    let turn = talks.planner_turn().unwrap();
    assert!(
        turn.prompt
            .contains("The architect answers your question. This is only advice"),
        "{}",
        turn.prompt
    );
    assert!(turn.prompt.contains("Stations first."));
    let stored = talks.state.store.project(talks.project).unwrap();
    let view = talks.state.view(&stored).unwrap();
    assert_eq!(view.architect_since, None);

    // Its usage has a kind of its own, and the planner's model and session are not its.
    let usage = talks.state.store.project_usage(talks.project).unwrap();
    assert_eq!(usage.architect.micro_usd, 500_000);
    assert_eq!(usage.total.micro_usd, 500_000);
    assert_eq!(usage.planner.micro_usd, 0);
    let runs = talks.state.store.token_runs(talks.project).unwrap();
    let run = runs.iter().find(|run| run.purpose == Purpose::Architect);
    assert_eq!(UsageKind::of(run.unwrap()), UsageKind::Architect);
}

#[test]
fn each_conversation_has_a_memory_of_its_own() {
    let mut talks = Talks::new();
    let project = talks.project;
    let store = &mut talks.state.store;
    let idea = store.start_idea(project, "Boats", &[]).unwrap();
    let by = choreographer_core::graph::Author::User;
    store
        .add_decision(project, idea, "Only sails", by, None)
        .unwrap();
    let planner = talks.planner_turn().unwrap();
    talks.ask(&planner.context, "Rails?").unwrap();
    let agent = talks.idea_turn().unwrap();
    talks.ask(&agent.context, "Masts?").unwrap();
    let jobs = [talks.architect().unwrap(), talks.architect().unwrap()];
    assert!(jobs[1].prompt.contains("Only sails (decided by the user)"));
    assert!(jobs[1].prompt.ends_with("Masts?") && !jobs[1].prompt.contains("Rails"));
    for (job, [session, answer]) in jobs.iter().zip([["p", "Steel"], ["i", "Two"]]) {
        talks.writes(job, session, &[answer]);
        talks.end(job, &RunEnd::Incomplete);
    }
    let summary = talks.state.store.idea_summary(project, idea).unwrap();
    assert!(summary.architect_since.is_none() && summary.is_working);
    let idea_messages = talks.state.store.idea(project, idea).unwrap().messages;
    assert_eq!(idea_messages.last().unwrap().text, "Two");
    assert_eq!(talks.chat().last().unwrap().text, "Steel");

    // The session goes on. If it is lost, a second attempt knows what was said here.
    talks.ask(&planner.context, "Which steel?").unwrap();
    let job = talks.architect().unwrap();
    assert_eq!(job.session.as_deref(), Some("p"));
    assert!(!job.prompt.contains("Rails?"));
    let owner = job.context.owner;
    let store = &mut talks.state.store;
    store.set_session(owner, Provider::Codex, None).unwrap();
    let again = talks.end(&job, &RunEnd::Crashed).unwrap();
    assert_eq!(again.session, None);
    let known = "You were asked:\n\nRails?\n\nYou answered:\n\nSteel";
    assert!(again.prompt.contains(known), "{}", again.prompt);
    assert!(!again.prompt.contains("Masts"), "{}", again.prompt);

    // A stop of the project keeps the question.
    talks.end(&again, &RunEnd::Interrupted);
    let job = talks.architect().unwrap();
    talks.state.global.config.roles.architect = None;
    talks.end(&job, &RunEnd::Interrupted);
    assert!(talks.architect().is_none());
    let last = talks.chat().pop().unwrap();
    assert_eq!(last.speaker, Speaker::Event);
    assert!(last.text.contains("not in your settings any more"));
}

#[test]
fn every_failure_lets_the_planner_go_on() {
    for (end, why) in [
        (
            RunEnd::Failed("no such model.".into()),
            "no such model. The",
        ),
        (RunEnd::Crashed, "it crashed"),
        (RunEnd::Incomplete, "it ended without an answer"),
        (RunEnd::Cancelled, "it was stopped"),
        (RunEnd::LimitReached, "the usage limit is reached"),
    ] {
        let mut talks = Talks::new();
        talks.asks_and_ends(&end);
        let turn = talks.planner_turn().unwrap();
        let expected = format!("The architect gave no advice: {why}");
        assert!(turn.prompt.contains(&expected), "{}", turn.prompt);
        assert!(talks.architect().is_none());
    }

    // The limit of its provider is known, so it does not even start, and the planner has another.
    let mut talks = Talks::new();
    let turn = talks.planner_turn().unwrap();
    talks.ask(&turn.context, "Good?").unwrap();
    talks.end_planner(&turn);
    let mut waits = Waits::default();
    let now = (talks.state.clock)();
    waits.add(Stops::Everything, Some(now + 3600), now);
    let store = &mut talks.state.store;
    store.set_limit_waits(Provider::Codex, &waits).unwrap();
    assert!(talks.architect().is_none());
    let turn = talks.planner_turn().unwrap();
    assert!(
        turn.prompt.contains("Codex limit reached"),
        "{}",
        turn.prompt
    );
}

#[test]
fn a_question_ends_with_a_crash_of_the_daemon_and_when_the_user_stops_it() {
    let mut talks = Talks::new();
    let turn = talks.planner_turn().unwrap();
    talks.ask(&turn.context, "Good?").unwrap();
    talks.end_planner(&turn);
    let job = talks.architect().unwrap();
    // The next daemon finds the run like this.
    talks.state.runs.clear();
    let [(run, owner, _)] = talks.state.store.unfinished_runs().unwrap()[..] else {
        panic!("one run has not ended");
    };
    assert_eq!((run, owner), (job.context.run, job.context.owner));
    recover(&mut talks.state.store, run, job.talk).unwrap();
    assert!(talks.architect().is_none());
    let turn = talks.planner_turn().unwrap();
    assert!(turn.prompt.contains("Choreographer ended unexpectedly"));

    let stop = Command::StopArchitect {
        path: talks.path.clone(),
        idea: None,
    };
    assert!(talks.state.execute(1, stop.clone()).is_err());
    talks.ask(&turn.context, "Good now?").unwrap();
    let job = talks.architect().unwrap();
    talks.state.execute(1, stop.clone()).unwrap();
    let active = &talks.state.runs[&job.context.owner];
    assert_eq!(active.stop, Some(Stop::Cancel));
    talks.end(&job, &RunEnd::Cancelled);
    // Also before it has started.
    talks.ask(&turn.context, "And now?").unwrap();
    talks.state.execute(1, stop).unwrap();
    assert!(talks.architect().is_none());
    let stopped = talks.chat().into_iter();
    let stopped = stopped.filter(|message| message.text.contains("it was stopped"));
    assert_eq!(stopped.count(), 2);
}

#[test]
fn a_closed_idea_needs_no_answer() {
    let mut talks = Talks::new();
    let project = talks.project;
    let idea = talks.state.store.start_idea(project, "Boats", &[]).unwrap();
    let agent = talks.idea_turn().unwrap();
    talks.ask(&agent.context, "Masts?").unwrap();
    let job = talks.architect().unwrap();
    talks.state.close_idea(project, idea).unwrap();
    talks.writes(&job, "s", &["Two"]);
    talks.end(&job, &RunEnd::Cancelled);
    let idea = talks.state.store.idea(project, idea).unwrap();
    assert_eq!(idea.messages.last().unwrap().text, "Masts?");
    assert_eq!(idea.summary.architect_since, None);
}

#[test]
fn the_fourth_question_in_a_row_waits_for_the_user() {
    let mut talks = Talks::new();
    for _ in 0..IN_A_ROW {
        talks.asks_and_ends(&RunEnd::Crashed);
    }
    let turn = talks.planner_turn().unwrap();
    let refused = talks.ask(&turn.context, "Again?").unwrap_err();
    assert!(refused.0.contains("at most 3 times in a row"), "{refused}");
    let project = talks.project;
    talks.state.store.tell(project, "Go on", &[]).unwrap();
    talks.ask(&turn.context, "Again?").unwrap();
}

#[test]
fn without_the_setting_the_agent_learns_how_to_get_an_architect() {
    let mut talks = Talks::new();
    talks.state.global.config.roles.architect = None;
    let turn = talks.planner_turn().unwrap();
    let refused = talks.ask(&turn.context, "Good?").unwrap_err();
    assert!(refused.0.contains("[roles.architect]"), "{refused}");
    assert_eq!(talks.chat().len(), 1);
}

#[test]
fn only_the_project_that_names_an_architect_has_one_and_its_clients_hear_of_it() {
    let mut talks = Talks::new();
    talks.state.global.config.roles.architect = None;
    let (one, path) = (talks.project, talks.path.join("two"));
    std::fs::create_dir(&path).unwrap();
    let two = talks.state.store.project_at(&path).unwrap().id;
    let told = |events: &std::sync::mpsc::Receiver<ServerMessage>| {
        let events = events.try_iter().filter_map(|message| match message {
            ServerMessage::Event(event) => match *event {
                Event::ProjectChanged { project } => project.has_architect,
                _ => None,
            },
            ServerMessage::Response { .. } => None,
        });
        events.last()
    };
    let events = connect(&mut talks.state, one);
    talks.state.announce_changes();
    assert_eq!(told(&events), Some(false));

    let section = "[roles.architect]\nprovider = 'codex'\nmodel = 'm'\neffort = 'high'";
    write_earlier(&talks.path.join(PROJECT_FILE), section);
    talks.state.announce_changes();
    assert_eq!(told(&events), Some(true));
    let agent = talks.state.architect_agent(one).unwrap().unwrap();
    assert_eq!(
        (agent.provider, agent.model.as_deref()),
        (Provider::Codex, Some("m"))
    );
    write(&mut talks, None, "@architect Good?").unwrap();
    assert!(talks.architect().is_some());

    let events = connect(&mut talks.state, two);
    talks.state.announce_changes();
    assert_eq!(told(&events), Some(false));
    talks.path = path;
    assert!(write(&mut talks, None, "@architect Good?").is_err());
}

fn write(talks: &mut Talks, idea: Option<IdeaId>, text: &str) -> Result<Reply> {
    let (path, text, images) = (talks.path.clone(), text.into(), Vec::new());
    let command = match idea {
        Some(idea) => Command::TellIdea {
            path,
            idea,
            text,
            images,
        },
        None => Command::Tell { path, text, images },
    };
    talks.state.execute(1, command)
}

/// The prompt of the next turn of the planner or of an idea's agent, which then completes.
fn next_turn(talks: &mut Talks, idea: Option<IdeaId>) -> Option<String> {
    let Some(id) = idea else {
        let turn = talks.planner_turn()?;
        talks.state.runs.remove(&turn.context.owner);
        let (run, project, store) = (turn.context.run, talks.project, &mut talks.state.store);
        store
            .end_planner_run(run, project, &RunEnd::Incomplete, turn.last, None)
            .unwrap();
        return Some(turn.prompt);
    };
    let turn = talks.idea_turn()?;
    talks.state.runs.remove(&turn.context.owner);
    let (run, project, store) = (turn.context.run, talks.project, &mut talks.state.store);
    store
        .set_idea_delivered(project, id, turn.last.unwrap())
        .unwrap();
    store
        .end_idea_run(run, id, &RunEnd::Incomplete, None, None)
        .unwrap();
    Some(turn.prompt)
}

#[test]
fn what_the_user_discusses_with_the_architect_reaches_the_agent_with_the_next_message() {
    for is_idea in [false, true] {
        let mut talks = Talks::new();
        let project = talks.project;
        let idea = is_idea.then(|| {
            let store = &mut talks.state.store;
            store.start_idea(project, "Boats", &[]).unwrap()
        });
        next_turn(&mut talks, idea).unwrap();

        write(&mut talks, idea, "@Architect Rails first?").unwrap();
        let busy = write(&mut talks, idea, "@architect And now?").unwrap_err();
        assert_eq!(busy.0, to_architect::STILL_ASKED);
        let job = talks.architect().unwrap();
        assert!(job.prompt.contains("The user asks you directly"));
        assert!(job.prompt.ends_with(":\n\nRails first?"), "{}", job.prompt);
        talks.writes(&job, "s", &["Stations first."]);
        talks.end(&job, &RunEnd::Incomplete);
        write(&mut talks, idea, "@architect Sure?").unwrap();
        let job = talks.architect().unwrap();
        assert_eq!(job.session.as_deref(), Some("s"), "the same memory");
        talks.end(&job, &RunEnd::Crashed);
        assert!(next_turn(&mut talks, idea).is_none(), "nothing wakes it");

        // Something else does, also in a new session.
        let store = &mut talks.state.store;
        match idea {
            Some(id) => drop(store.advise_idea(project, id, "Codex", None, "@architect News")),
            None => drop(store.say(project, Speaker::Mcp, "@architect News")),
        }
        assert!(talks.architect().is_none(), "only the user can write so");
        let prompt = next_turn(&mut talks, idea).unwrap();
        assert!(prompt.contains("@architect News"), "{prompt}");
        assert!(!prompt.contains("Rails") && !prompt.contains("Stations"));
        assert!(next_turn(&mut talks, idea).is_none());

        write(&mut talks, idea, "Do it").unwrap();
        let prompt = next_turn(&mut talks, idea).unwrap();
        let mut rest = prompt.as_str();
        for part in [
            "It was not for you",
            "The user wrote to the architect:\n\nRails first?",
            "The architect answered the user:\n\nStations first.",
            "The user wrote to the architect:\n\nSure?",
            "The user got no answer:\n\nThe architect gave no answer: it crashed.",
            "The user writes:\n\nDo it",
        ] {
            let place = rest.find(part);
            rest = &rest[place.unwrap_or_else(|| panic!("no {part:?} in {prompt}"))..];
        }
        assert_eq!(prompt.matches("Stations first.").count(), 1);
        write(&mut talks, idea, "And then?").unwrap();
        let prompt = next_turn(&mut talks, idea).unwrap();
        // This session is new, so it knows the exchange as a part of the earlier conversation.
        assert!(prompt.contains("user, to the architect: Rails first?"));
        assert!(!prompt.contains("It was not for you"), "{prompt}");
    }
}

#[test]
fn a_turn_that_began_without_the_exchange_does_not_count_as_having_read_it() {
    let mut talks = Talks::new();
    next_turn(&mut talks, None).unwrap();
    write(&mut talks, None, "@architect Rails first?").unwrap();
    let project = talks.project;
    talks
        .state
        .store
        .say(project, Speaker::Event, "Merged")
        .unwrap();
    let turn = talks.planner_turn().unwrap();
    let refused = talks.ask(&turn.context, "Good?").unwrap_err();
    assert!(refused.0.contains("a question of the user"), "{refused}");
    write(&mut talks, None, "Go on").unwrap();
    talks.state.runs.remove(&turn.context.owner);
    let (run, store) = (turn.context.run, &mut talks.state.store);
    store
        .end_planner_run(run, project, &RunEnd::Incomplete, turn.last, None)
        .unwrap();
    let prompt = next_turn(&mut talks, None).unwrap();
    assert!(prompt.contains("Rails first?") && prompt.contains("Go on"));
}

#[test]
fn an_idea_can_begin_with_a_question_to_the_architect() {
    let mut talks = Talks::new();
    let start = |text: &str| Command::StartIdea {
        path: talks.path.clone(),
        text: text.into(),
        images: Vec::new(),
    };
    let (question, empty) = (start("@architect Boats or trains?"), start("@architect"));
    let Reply::Idea(idea) = talks.state.execute(1, question.clone()).unwrap() else {
        panic!("unexpected reply");
    };
    assert_eq!(idea.summary.title, "Boats or trains?");
    let id = Some(idea.summary.id);
    assert!(next_turn(&mut talks, id).is_none());
    let job = talks.architect().unwrap();
    talks.writes(&job, "s", &["Boats."]);
    talks.end(&job, &RunEnd::Incomplete);
    assert!(next_turn(&mut talks, id).is_none());
    write(&mut talks, id, "Fine").unwrap();
    assert!(next_turn(&mut talks, id).unwrap().contains("Boats."));

    // Nothing is stored if it cannot be asked.
    let refused = talks.state.execute(1, empty).unwrap_err();
    assert_eq!(refused.0, to_architect::NO_QUESTION);
    talks.state.global.config.roles.architect = None;
    let refused = talks.state.execute(1, question).unwrap_err();
    assert_eq!(refused.0, to_architect::NOT_SET_UP);
    assert!(write(&mut talks, None, "@architect Good?").is_err());
    assert_eq!(talks.state.store.ideas(talks.project).unwrap().len(), 1);
    assert_eq!(talks.chat().len(), 1);
}

impl Talks {
    /// The planner proposes a task, and has read everything so far.
    fn propose(&mut self, title: &str) -> Proposal {
        let edit = Edit::AddTask {
            key: "a".into(),
            milestone: None,
            title: title.into(),
            description: String::new(),
            depends_on: Vec::new(),
        };
        self.change(Author::Planner, edit);
        next_turn(self, None);
        let mut open = self.state.store.proposals(self.project).unwrap();
        open.pop().unwrap()
    }

    fn change(&mut self, author: Author, edit: Edit) {
        let change = Change {
            project: self.project,
            base: self.revision(),
            edits: &[edit],
            reason: "Needed",
            author,
            run: None,
            causes: &[],
        };
        self.state.store.change(&change).unwrap();
    }

    fn revision(&self) -> i64 {
        self.state.store.graph(self.project).unwrap().0
    }

    fn hand_over(&mut self, proposal: &Proposal) -> Result<Reply> {
        let (proposal, revision) = (proposal.id, proposal.revision);
        let command = Command::HandOver { proposal, revision };
        self.state.execute(1, command)
    }

    fn decide(
        &mut self,
        job: &ArchitectJob,
        proposal: &Proposal,
        decision: ProposalDecision,
    ) -> Result<Reply> {
        let call = ProposalCall {
            proposal: proposal.id,
            revision: proposal.revision,
            decision,
            reason: "It is simple".into(),
            comment: match decision {
                ProposalDecision::Reject => "Use steel".into(),
                _ => String::new(),
            },
        };
        let call = AgentCall::DecideProposal(call);
        self.state.agent_call(&job.context.token, call)
    }

    fn with_architect(&mut self, proposal: &Proposal) -> Option<HandedOverState> {
        let plan = self.state.plan(self.project).unwrap();
        plan.with_architect(proposal.id).cloned()
    }
}

#[test]
fn the_architect_accepts_what_the_user_left_to_it() {
    let mut talks = Talks::new();
    let proposal = talks.propose("Rails");
    talks.hand_over(&proposal).unwrap();
    let again = talks.hand_over(&proposal).unwrap_err();
    assert!(again.0.contains("already has"), "{again}");
    assert!(next_turn(&mut talks, None).is_none(), "nothing wakes it");

    let job = talks.architect().unwrap();
    for part in [
        "proposal 1",
        "revision 0",
        "Needed",
        "Rails",
        "leave_to_user",
    ] {
        assert!(job.prompt.contains(part), "{part}: {}", job.prompt);
    }
    let state = talks.with_architect(&proposal);
    assert!(matches!(state, Some(HandedOverState::Deciding { .. })));
    let accept = ProposalDecision::Accept;
    talks.decide(&job, &proposal, accept).unwrap();
    assert!(talks.decide(&job, &proposal, accept).is_err(), "only once");
    talks.writes(&job, "s", &["Done."]);
    talks.end(&job, &RunEnd::Incomplete);

    let (project, store) = (talks.project, &talks.state.store);
    assert_eq!(store.graph(project).unwrap().1.tasks[0].title, "Rails");
    let history = store.revisions(project).unwrap();
    assert_eq!(history[0].author, Author::Planner);
    let why = history[0].accepted_by_architect.as_deref();
    assert_eq!(why, Some("It is simple"));
    let read = crate::history::read(store, project, Wanted::default()).unwrap();
    assert!(read.contains("architect, because the user"), "{read}");
    let log = store.history(project, 9).unwrap();
    let is_named = |entry: &LogEntry| entry.message.starts_with("The architect accepted");
    assert!(log.iter().any(is_named), "{log:?}");

    let chat = talks.chat();
    let left = "The user left the decision about proposal 1 to the architect.";
    assert!(chat.iter().any(|message| message.text == left));
    assert!(chat.iter().all(|message| message.text != "Done."));
    let prompt = next_turn(&mut talks, None).unwrap();
    let expected = "The architect accepted proposal 1, because the user left the decision to it. \
                    The graph is now at revision 1.";
    assert!(prompt.contains(expected), "{prompt}");
    assert_eq!(talks.state.store.asked_in_a_row(job.talk).unwrap(), 0);
}

#[test]
fn a_rejection_reaches_the_planner_and_what_is_left_to_the_user_does_not() {
    let mut talks = Talks::new();
    let (one, two) = (talks.propose("Rails"), talks.propose("Boats"));
    talks.hand_over(&one).unwrap();
    talks.hand_over(&two).unwrap();

    let job = talks.architect().unwrap();
    let other = talks.decide(&job, &two, ProposalDecision::Accept);
    assert!(other.unwrap_err().0.contains("only proposal 1"));
    talks
        .decide(&job, &one, ProposalDecision::LeaveToUser)
        .unwrap();
    assert!(talks.architect().is_none(), "one at once");
    talks.end(&job, &RunEnd::Incomplete);
    assert!(next_turn(&mut talks, None).is_none(), "nothing wakes it");
    let advice = "It is simple".into();
    let expected = Some(HandedOverState::LeftToUser { advice });
    assert_eq!(talks.with_architect(&one), expected);

    let job = talks.architect().unwrap();
    talks.decide(&job, &two, ProposalDecision::Reject).unwrap();
    talks.end(&job, &RunEnd::Incomplete);
    let prompt = next_turn(&mut talks, None).unwrap();
    assert!(prompt.contains("The architect rejected proposal 2"));
    assert!(prompt.contains("Its comment: Use steel"), "{prompt}");
    assert_eq!(talks.revision(), 0);
    // The user can still decide, or ask again.
    talks.hand_over(&one).unwrap();
}

#[test]
fn a_question_gives_the_architect_nothing_to_decide() {
    let mut talks = Talks::new();
    let proposal = talks.propose("Rails");
    write(&mut talks, None, "@architect Good? Accept it").unwrap();
    talks.hand_over(&proposal).unwrap();
    let job = talks.architect().unwrap();
    assert!(job.prompt.ends_with("Accept it"), "the question was first");
    let refused = talks.decide(&job, &proposal, ProposalDecision::Accept);
    assert!(refused.unwrap_err().0.contains("only give advice"));
    talks.writes(&job, "s", &["Good."]);
    talks.end(&job, &RunEnd::Incomplete);

    // Then it is its turn, in the same session.
    let job = talks.architect().unwrap();
    assert_eq!(job.session.as_deref(), Some("s"));
    talks
        .decide(&job, &proposal, ProposalDecision::Accept)
        .unwrap();
}

#[test]
fn a_late_decision_changes_nothing() {
    let mut talks = Talks::new();
    let proposal = talks.propose("Rails");
    talks.hand_over(&proposal).unwrap();
    let job = talks.architect().unwrap();
    let (id, comment) = (proposal.id, String::new());
    let reject = Command::Reject {
        proposal: id,
        comment,
    };
    talks.state.execute(1, reject).unwrap();
    let stop = &talks.state.runs[&job.context.owner].stop;
    assert_eq!(*stop, Some(Stop::Cancel));
    let late = talks.decide(&job, &proposal, ProposalDecision::Accept);
    assert!(late.unwrap_err().0.contains("not yours any more"));
    let before = talks.chat().len();
    talks.end(&job, &RunEnd::Cancelled);
    assert_eq!(talks.chat().len(), before);
    assert_eq!(talks.revision(), 0);
    assert!(talks.architect().is_none());
}

#[test]
fn without_a_decision_the_proposal_waits_for_the_user_again() {
    let mut talks = Talks::new();
    let proposal = talks.propose("Rails");
    let failed = |talks: &mut Talks, expected: &str| {
        let why = format!("The architect did not decide: {expected}.");
        let state = talks.with_architect(&proposal);
        assert_eq!(state, Some(HandedOverState::Failed { why }));
        assert!(
            next_turn(talks, None).is_none(),
            "nothing wakes the planner"
        );
        assert!(talks.architect().is_none());
    };
    for (end, why) in [
        (RunEnd::Crashed, "it crashed"),
        (RunEnd::Incomplete, "it ended its turn without a decision"),
        (RunEnd::LimitReached, "the usage limit is reached"),
    ] {
        talks.hand_over(&proposal).unwrap();
        let job = talks.architect().unwrap();
        // An orderly stop of the project keeps it.
        talks.end(&job, &RunEnd::Interrupted);
        let job = talks.architect().unwrap();
        talks.writes(&job, "s", &["I would accept it."]);
        talks.end(&job, &end);
        failed(&mut talks, why);
    }

    talks.hand_over(&proposal).unwrap();
    let job = talks.architect().unwrap();
    talks.state.runs.clear();
    // A question that waits meanwhile is not lost with the daemon.
    write(&mut talks, None, "@architect Good?").unwrap();
    recover(&mut talks.state.store, job.context.run, job.talk).unwrap();
    let job = talks.architect().unwrap();
    assert!(job.prompt.ends_with("Good?"));
    talks.hand_over(&proposal).unwrap();
    let stop = Command::StopArchitect {
        path: talks.path.clone(),
        idea: None,
    };
    talks.state.execute(1, stop).unwrap();
    talks.end(&job, &RunEnd::Cancelled);
    failed(&mut talks, "it was stopped");

    talks.hand_over(&proposal).unwrap();
    talks.state.global.config.roles.architect = None;
    assert!(talks.architect().is_none());
    failed(
        &mut talks,
        "[roles.architect] is not in your settings any more",
    );
    assert!(talks.hand_over(&proposal).is_err());
}

#[test]
fn a_changed_graph_needs_a_new_look() {
    let mut talks = Talks::new();
    let mut proposal = talks.propose("Rails");
    talks.hand_over(&proposal).unwrap();
    let job = talks.architect().unwrap();
    let edit = Edit::AddMilestone {
        key: "m".into(),
        title: "First".into(),
        goal: String::new(),
    };
    talks.change(Author::User, edit);
    for decision in [
        ProposalDecision::Accept,
        ProposalDecision::Reject,
        ProposalDecision::LeaveToUser,
    ] {
        let refused = talks.decide(&job, &proposal, decision).unwrap_err();
        assert!(refused.0.contains("Read the plan again"), "{refused}");
    }
    assert_eq!(talks.revision(), 1);
    proposal.revision = 1;
    talks
        .decide(&job, &proposal, ProposalDecision::Accept)
        .unwrap();
    assert_eq!(talks.revision(), 2);
}

impl Talks {
    /// One question that waits for the user, of each kind. Nobody has anything unread afterwards.
    fn asked(&mut self, origin: Origin) -> AskedId {
        let parts = [Part::new("Which one?", &["left", "right"])];
        let (project, store) = (self.project, &mut self.state.store);
        let (id, idea) = match origin {
            Origin::Worker => {
                let work = store
                    .add_task(project, "Task", "x", ApproachSetting::Never)
                    .unwrap();
                let run = store.start_run(work, RunKind::Work).unwrap();
                let parts = parts.to_vec();
                let call = WorkerCall::AskQuestion { parts };
                store
                    .end_run(run, &RunEnd::Asked, Some(&call), None)
                    .unwrap();
                let question = store.assignment(work).unwrap().shown.question.unwrap();
                (AskedId::Worker(question.id), None)
            }
            Origin::Planner => {
                let message = store.ask_user(project, &parts).unwrap();
                (AskedId::Planner(QuestionId(message.id)), None)
            }
            _ => {
                let idea = store.start_idea(project, "Boats", &[]).unwrap();
                let message = store.ask_in_idea(project, idea, &parts).unwrap();
                (AskedId::Idea(QuestionId(message.id)), Some(idea))
            }
        };
        if origin == Origin::Worker {
            let refused = self.hand_over_question(id).unwrap_err();
            assert!(refused.0.contains("the planner has this"), "{refused}");
        }
        // The planner passes a question of a worker on when it ends its turn without an answer.
        next_turn(self, None);
        if idea.is_some() {
            next_turn(self, idea);
        }
        id
    }

    fn about(&self, id: AskedId) -> crate::store::About {
        let asked = self.state.store.asked_as(self.project, id).unwrap();
        asked.unwrap().about
    }

    fn work(&self, id: AskedId) -> Option<AssignmentId> {
        match self.about(id) {
            crate::store::About::Work(work) => Some(work.assignment),
            _ => None,
        }
    }

    fn idea(&self, id: AskedId) -> Option<IdeaId> {
        match self.about(id) {
            crate::store::About::Idea { id, .. } => Some(id),
            _ => None,
        }
    }

    /// The question as the clients get it, if it is still open.
    fn open(&self, id: AskedId) -> Option<Question> {
        let store = &self.state.store;
        let open = match (self.work(id), self.idea(id)) {
            (Some(work), _) => store.assignment(work).unwrap().shown.question,
            (_, Some(idea)) => store.open_idea_questions(self.project, idea).unwrap().pop(),
            _ => store.open_questions(self.project).unwrap().pop(),
        };
        open.filter(|question| question.waits_for == Respondent::User)
    }

    fn hand_over_question(&mut self, question: AskedId) -> Result<Reply> {
        let path = self.path.clone();
        let command = Command::HandOverQuestion { path, question };
        self.state.execute(1, command)
    }

    fn settle(
        &mut self,
        job: &ArchitectJob,
        question: AskedId,
        answers: &[Answer],
    ) -> Result<Reply> {
        let call = AgentCall::DecideQuestion(QuestionCall {
            question,
            decision: match answers {
                [] => QuestionDecision::LeaveToUser,
                _ => QuestionDecision::Answer,
            },
            answers: answers.to_vec(),
            reason: "It is simple".into(),
        });
        self.state.agent_call(&job.context.token, call)
    }

    /// The conversation that shows what came of it.
    fn said_about(&mut self, id: AskedId) -> String {
        let messages = match self.idea(id) {
            Some(idea) => self.state.store.idea(self.project, idea).unwrap().messages,
            None => self.chat(),
        };
        let texts: Vec<_> = messages.into_iter().map(|one| one.text).collect();
        texts.join("\n")
    }

    /// The user answers it.
    fn user_answers(&mut self, id: AskedId) {
        let (path, answers) = (self.path.clone(), vec![Answer::option(1)]);
        let command = match (id, self.work(id), self.idea(id)) {
            (AskedId::Worker(question), Some(assignment), _) => Command::Answer {
                assignment,
                question,
                answers,
            },
            (AskedId::Idea(question), _, Some(idea)) => Command::AnswerIdea {
                path,
                idea,
                question,
                answers,
            },
            (AskedId::Planner(question), ..) => Command::AnswerPlanner {
                path,
                question,
                answers,
            },
            other => panic!("{other:?}"),
        };
        self.state.execute(1, command).unwrap();
    }
}

const ORIGINS: [Origin; 3] = [Origin::Worker, Origin::Planner, Origin::Idea];

#[test]
fn the_architect_answers_a_question_of_each_kind() {
    for origin in ORIGINS {
        let mut talks = Talks::new();
        let id = talks.asked(origin);
        let idea = talks.idea(id);
        talks.hand_over_question(id).unwrap();
        let again = talks.hand_over_question(id).unwrap_err();
        assert!(again.0.contains("already has"), "{again}");
        assert!(next_turn(&mut talks, None).is_none(), "nothing wakes it");
        assert!(idea.is_none() || next_turn(&mut talks, idea).is_none());

        let job = talks.architect().unwrap();
        assert_eq!(
            job.talk,
            idea.map_or(Talk::Planner(talks.project), Talk::Idea)
        );
        let name = id.to_string();
        for part in [&*name, "Which one?", "2. right", "grant no permission"] {
            assert!(job.prompt.contains(part), "{part}: {}", job.prompt);
        }
        let state = talks.open(id).unwrap().handed_over;
        assert!(matches!(state, Some(HandedOverState::Deciding { .. })));
        let wrong = talks.settle(&job, id, &[Answer::option(3)]).unwrap_err();
        assert!(wrong.0.contains("no option 3"), "{wrong}");
        talks.settle(&job, id, &[Answer::option(2)]).unwrap();
        assert!(talks.settle(&job, id, &[Answer::option(2)]).is_err());
        assert_eq!(talks.state.runs[&job.context.owner].stop, None);
        talks.end(&job, &RunEnd::Incomplete);

        assert_eq!(talks.open(id), None);
        let (by, _) = talks.state.store.settled_with(id).unwrap().unwrap();
        let reason = "It is simple".into();
        assert_eq!(by, SettledBy::Architect { reason });
        assert_eq!(talks.state.store.unread_settled(talks.project).unwrap(), 0);
        let said = talks.said_about(id);
        assert!(said.contains("Its reason: It is simple"), "{said}");

        // Whoever asked goes on, and the agent of the conversation has no second turn.
        let told = match talks.work(id) {
            Some(work) => {
                let work = talks.state.store.assignment(work).unwrap();
                assert_eq!(work.shown.state, AssignmentState::Queued);
                assert_eq!(work.shown.answered[0].reason, "It is simple");
                work.prompt
            }
            None => next_turn(&mut talks, idea).unwrap(),
        };
        for part in ["architect", "right", "It is simple", "grants no permission"] {
            assert!(told.contains(part), "{part}: {told}");
        }
        assert!(next_turn(&mut talks, None).is_none());

        if let (Some(idea), AskedId::Idea(question)) = (idea, id) {
            let (project, store) = (talks.project, &mut talks.state.store);
            let by = Author::User;
            store
                .add_decision(project, idea, "Go right", by, Some(question))
                .unwrap();
            let known = settled(&store.idea(project, idea).unwrap(), true).unwrap();
            assert!(known.contains("decided by the architect"), "{known}");
        }
    }
}

#[test]
fn the_architect_answers_only_the_question_that_was_left_to_it() {
    let mut talks = Talks::new();
    let (id, other) = (talks.asked(Origin::Planner), talks.asked(Origin::Idea));
    let answer = [Answer::option(1)];
    write(&mut talks, None, "@architect Good?").unwrap();
    talks.hand_over_question(id).unwrap();
    let job = talks.architect().unwrap();
    let refused = talks.settle(&job, id, &answer).unwrap_err();
    assert!(refused.0.contains("only give advice"), "{refused}");
    talks.end(&job, &RunEnd::Incomplete);

    let job = talks.architect().unwrap();
    let refused = talks.settle(&job, other, &answer).unwrap_err();
    assert!(refused.0.contains("only question planner-"), "{refused}");
    talks.settle(&job, id, &answer).unwrap();
    talks.end(&job, &RunEnd::Incomplete);

    let proposal = talks.propose("Rails");
    talks.hand_over(&proposal).unwrap();
    let job = talks.architect().unwrap();
    let refused = talks.settle(&job, other, &answer).unwrap_err();
    assert!(refused.0.contains("only proposal"), "{refused}");
    assert!(talks.open(other).is_some());

    let closed = talks.hand_over_question(id).unwrap_err();
    assert!(closed.0.contains("not open any more"), "{closed}");
    let approach = AskedId::Approach {
        assignment: AssignmentId(1),
        version: 1,
    };
    let refused = talks.hand_over_question(approach).unwrap_err();
    assert!(refused.0.contains("an approach"), "{refused}");
    talks.state.global.config.roles.architect = None;
    assert!(talks.hand_over_question(other).is_err());
}

#[test]
fn a_question_that_is_answered_or_gone_ends_its_hand_over() {
    let answers: fn(&mut Talks, AskedId) = |talks, id| talks.user_answers(id);
    let disappears: fn(&mut Talks, AskedId) = |talks, id| {
        let path = talks.path.clone();
        let command = match (id, talks.work(id), talks.idea(id)) {
            (_, Some(assignment), _) => Command::Cancel { assignment },
            (_, _, Some(idea)) => Command::CloseIdea { path, idea },
            (AskedId::Planner(question), ..) => Command::DismissQuestion { path, question },
            other => panic!("{other:?}"),
        };
        talks.state.execute(1, command).unwrap();
    };
    for origin in ORIGINS {
        for ends in [answers, disappears] {
            let mut talks = Talks::new();
            let id = talks.asked(origin);
            talks.hand_over_question(id).unwrap();
            let job = talks.architect().unwrap();
            ends(&mut talks, id);
            let stop = &talks.state.runs[&job.context.owner].stop;
            assert_eq!(*stop, Some(Stop::Cancel), "{id}");
            let before = (talks.said_about(id), talks.state.store.settled_with(id));
            for late in [&[Answer::option(2)][..], &[]] {
                let late = talks.settle(&job, id, late).unwrap_err();
                assert!(late.0.contains("not yours any more"), "{late}");
            }
            talks.end(&job, &RunEnd::Cancelled);
            let after = (talks.said_about(id), talks.state.store.settled_with(id));
            assert_eq!(after.0, before.0);
            assert_eq!(after.1.unwrap(), before.1.unwrap());
            assert!(talks.architect().is_none());
            if let Some(idea) = talks.idea(id).filter(|_| talks.open(id).is_some()) {
                // The question waits again with the idea, and nobody has it.
                let project = talks.project;
                talks.state.reopen_idea(project, idea).unwrap();
                assert_eq!(talks.open(id).unwrap().handed_over, None);
            }
        }
    }
}

#[test]
fn without_an_answer_the_question_waits_for_the_user_again() {
    for origin in ORIGINS {
        let mut talks = Talks::new();
        let id = talks.asked(origin);
        let idea = talks.idea(id);
        talks.hand_over_question(id).unwrap();
        let job = talks.architect().unwrap();
        talks.settle(&job, id, &[]).unwrap();
        talks.end(&job, &RunEnd::Incomplete);
        let advice = "It is simple".into();
        let expected = Some(HandedOverState::LeftToUser { advice });
        assert_eq!(talks.open(id).unwrap().handed_over, expected);
        assert!(talks.said_about(id).contains("Its advice: It is simple"));

        talks.hand_over_question(id).unwrap();
        let job = talks.architect().unwrap();
        // An orderly stop of the project keeps it.
        talks.end(&job, &RunEnd::Interrupted);
        let job = talks.architect().unwrap();
        talks.state.runs.clear();
        recover(&mut talks.state.store, job.context.run, job.talk).unwrap();
        let state = talks.open(id).unwrap().handed_over;
        assert!(matches!(state, Some(HandedOverState::Failed { .. })));
        let said = talks.said_about(id);
        assert!(said.contains("waits for the user again"), "{said}");
        assert!(next_turn(&mut talks, None).is_none(), "nothing wakes it");
        assert!(idea.is_none() || next_turn(&mut talks, idea).is_none());
        talks.user_answers(id);
        assert_eq!(talks.open(id), None);
    }
}
