use super::*;
use crate::agent::AgentEvent;
use crate::config::PROJECT_FILE;
use crate::idea::IdeaJob;
use crate::planner::PlannerJob;
use crate::server::tests::{connect, state, write_earlier};
use choreographer_core::activity::What;
use choreographer_core::model::Provider;
use choreographer_core::protocol::{AgentCall, Command, Event, PlanCall, ServerMessage, Speaker};
use choreographer_core::reached::{Stops, Waits};
use choreographer_core::spent::UsageKind;
use choreographer_core::usage::Purpose;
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
