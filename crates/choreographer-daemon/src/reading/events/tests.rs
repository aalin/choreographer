use super::*;
use crate::server::tests::{connect, state};
use crate::store::StoredProject;
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::RunEnd;
use choreographer_core::graph::{Edit, TaskId};
use choreographer_core::project::Intent;
use choreographer_core::protocol::ReadCall;
use choreographer_core::usage::RunKind;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

/// The number that `connect` gives to its connection.
const CLIENT: u64 = 1;

struct Setup {
    _temp: tempfile::TempDir,
    server: Server,
    project: StoredProject,
    received: Receiver<ServerMessage>,
}

impl Setup {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let (paths, mut state) = state(&path);
        let project = state.store.project_at(&path).unwrap();
        let received = connect(&mut state, project.id);
        let server = Server {
            state: Arc::new(Mutex::new(state)),
            paths: Arc::new(paths),
            stop: channel().0,
        };
        Self {
            _temp: temp,
            server,
            project,
            received,
        }
    }

    /// Work on a new task fails.
    fn fails(&self) {
        let mut state = self.server.state();
        let store = &mut state.store;
        let id = store.add_task(self.project.id, "Task", "x", ApproachSetting::Never);
        let run = store.start_run(id.unwrap(), RunKind::Work).unwrap();
        let end = RunEnd::Failed("x".into());
        store.end_run(run, &end, None, None).unwrap();
    }

    /// The planner asks something and takes it back.
    fn asks_and_withdraws(&self) {
        let mut state = self.server.state();
        let parts = [choreographer_core::question::Part::new("Which?", &["a"])];
        let asked = state.store.ask_user(self.project.id, &parts).unwrap().id;
        let id = choreographer_core::question::QuestionId(asked);
        state.store.withdraw(self.project.id, id).unwrap();
    }

    fn wait(&self, call: WaitCall) -> Result<String> {
        self.server
            .wait_for_events(CLIENT, &self.project.path, call)
    }

    fn begin(&self, call: WaitCall) {
        let path = self.project.path.clone();
        self.server.begin_wait(CLIENT, 7, path, call);
    }

    fn read(&self, cursor: Option<Cursor>, kinds: &[EventKind]) -> Result<String> {
        let call = ReadCall::ReadEvents {
            cursor,
            kinds: kinds.to_vec(),
            task: None,
            idea: None,
        };
        match self.server.read_call(&self.project.path, call)? {
            Reply::Text { text } => Ok(text),
            other => panic!("{other:?}"),
        }
    }

    /// The answer to a wait that was begun.
    fn answer(&self) -> Reply {
        match self.received.recv().unwrap() {
            ServerMessage::Response { id: 7, result } => result,
            other => panic!("{other:?}"),
        }
    }
}

fn after(cursor: Option<Cursor>, seconds: u64) -> WaitCall {
    WaitCall {
        cursor,
        kinds: Vec::new(),
        task: None,
        idea: None,
        seconds: Some(seconds),
    }
}

fn cursor_in(text: &str) -> Cursor {
    let cursor = text.trim_end_matches(']').rsplit(' ').next().unwrap();
    cursor.parse().unwrap()
}

#[test]
fn a_wait_ends_at_its_limit_and_misses_nothing_until_the_next_one() {
    let setup = Setup::new();
    setup.fails();
    let text = setup.wait(after(None, 0)).unwrap();
    assert!(
        text.contains("within 0 seconds"),
        "earlier events do not count: {text}"
    );
    let cursor = cursor_in(&text);

    setup.fails();
    let text = setup.wait(after(Some(cursor), MAX_WAIT)).unwrap();
    assert!(
        text.contains("[failed] the work has failed. Task 2, assignment 2: Task"),
        "{text}"
    );
    assert!(!text.contains("Task 1"), "{text}");
    let last = cursor_in(&text);
    let text = setup.wait(after(Some(last), 0)).unwrap();
    assert_eq!(cursor_in(&text), last);
    assert!(setup.wait(after(Some(last), MAX_WAIT + 1)).is_err());
}

#[test]
fn only_relevant_events_end_a_wait_unless_others_are_named() {
    let setup = Setup::new();
    let start = Cursor {
        project: setup.project.id,
        event: 0,
    };
    setup.asks_and_withdraws();
    let settled = WaitCall {
        kinds: vec![EventKind::Settled],
        ..after(Some(start), MAX_WAIT)
    };
    let text = setup.wait(settled).unwrap();
    assert!(
        text.contains("[settled]") && !text.contains("[question]"),
        "{text}"
    );
    let text = setup.wait(after(Some(start), MAX_WAIT)).unwrap();
    assert!(
        text.contains("[question]") && !text.contains("[settled]"),
        "{text}"
    );
    assert!(text.contains("Now: withdrawn"), "{text}");
    // The end of the question is left out, and still behind the cursor.
    let text = setup.wait(after(Some(cursor_in(&text)), 0)).unwrap();
    assert!(text.contains("Nothing that you wait for"), "{text}");
    assert_eq!(cursor_in(&text).event, 2);

    let other_task = WaitCall {
        task: Some(TaskId(9)),
        ..after(Some(start), 0)
    };
    assert!(setup.wait(other_task).unwrap().contains("Nothing that you"));
    let text = setup.read(None, &[]).unwrap();
    assert!(
        text.contains("[question]") && text.contains("[settled]"),
        "{text}"
    );
    let text = setup.read(Some(start), &[EventKind::Merged]).unwrap();
    assert!(text.contains("Nothing that fits"), "{text}");
    assert_eq!(cursor_in(&text).event, 2);
}

#[test]
fn a_new_draft_ends_only_a_wait_that_asks_for_it() {
    let setup = Setup::new();
    let start = Cursor {
        project: setup.project.id,
        event: 0,
    };
    let (trains, ships) = {
        let mut state = setup.server.state();
        let (store, project) = (&mut state.store, setup.project.id);
        let trains = store.start_idea(project, "Trains", &[]).unwrap();
        let ships = store.start_idea(project, "Ships", &[]).unwrap();
        let draft = [Edit::AddMilestone {
            key: "a".into(),
            title: "Rails".into(),
            goal: String::new(),
        }];
        store.set_idea_draft(project, trains, &draft).unwrap();
        store.set_idea_draft(project, trains, &[]).unwrap();
        (trains, ships)
    };
    let text = setup.wait(after(Some(start), 0)).unwrap();
    assert!(
        text.contains("Nothing that you") && text.contains("2 other"),
        "{text}"
    );
    let drafts = |idea, seconds| WaitCall {
        kinds: vec![EventKind::Draft],
        idea: Some(idea),
        ..after(Some(start), seconds)
    };
    let text = setup.wait(drafts(ships, 0)).unwrap();
    assert!(text.contains("Nothing that you"), "{text}");
    let text = setup.wait(drafts(trains, MAX_WAIT)).unwrap();
    for expected in [
        "[draft] there is a new draft, revision 1. Idea 1: Trains. Now: revision 2 is the newest",
        "[draft] the draft was removed, which is revision 2. Idea 1: Trains\n",
        "read it with read_idea",
    ] {
        assert!(text.contains(expected), "{expected:?} is missing:\n{text}");
    }
    assert!(setup.read(None, &[]).unwrap().contains("[draft]"));
}

#[test]
fn a_wait_leaves_the_state_to_others_and_ends_with_an_event_or_its_connection() {
    let setup = Setup::new();
    setup.begin(after(None, MAX_WAIT));
    // Whether the wait began before or after it, this only works if the state is not locked. The
    // next event ends it in any case.
    let ends = loop {
        setup.fails();
        match setup.received.try_recv() {
            Ok(ServerMessage::Response { result, .. }) => break result,
            Ok(other) => panic!("{other:?}"),
            Err(_) => std::thread::yield_now(),
        }
    };
    assert!(matches!(ends, Reply::Text { text } if text.contains("[failed]")));

    let last = setup.server.state().store.last_event(setup.project.id);
    let cursor = Cursor {
        project: setup.project.id,
        event: last.unwrap(),
    };
    let (server, path) = (setup.server.clone(), setup.project.path.clone());
    let waiting = std::thread::spawn(move || {
        server.wait_for_events(CLIENT, &path, after(Some(cursor), MAX_WAIT))
    });
    setup.server.state().disconnect(CLIENT);
    assert!(waiting.join().unwrap().is_err());
}

#[test]
fn both_answers_say_that_no_work_can_start_and_refuse_a_wrong_cursor() {
    let setup = Setup::new();
    let mut state = setup.server.state();
    state
        .store
        .set_intent(setup.project.id, Intent::Pause)
        .unwrap();
    drop(state);
    let says = "New work cannot start now, only after the project is resumed";
    assert!(setup.read(None, &[]).unwrap().contains(says));
    setup.begin(after(None, 0));
    assert!(matches!(setup.answer(), Reply::Text { text } if text.contains(says)));

    let other = choreographer_core::project::ProjectId(setup.project.id.0 + 1);
    for (project, event, why) in [
        (other, 0, "belongs to another project"),
        (setup.project.id, 5, "is newer than everything"),
    ] {
        let wrong = Some(Cursor { project, event });
        let refused = [setup.read(wrong, &[]), setup.wait(after(wrong, 0))];
        for error in refused.map(Result::unwrap_err) {
            assert!(error.0.contains(why), "{}", error.0);
        }
    }
    for wrong in ["", "7", "1--2", "1-+2", "a-b"] {
        assert!(wrong.parse::<Cursor>().unwrap_err().contains("no cursor"));
    }
}
