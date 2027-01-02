use super::*;
use crate::app::tests::{NOW, press, respond};
use crate::app::usage::tests::sample;
use crate::app::{Action, Message};
use crate::view::tests::{button, click_at, sized};
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::{Command, Reply};
use choreographer_core::usage::{ContextOf, Purpose};

const SIZES: [(u16, u16); 2] = [(120, 40), (80, 24)];

fn session(index: usize) -> SessionContext {
    let item = |kind, name: &str, tokens, times| ContextItem {
        kind,
        name: name.into(),
        tokens,
        times,
    };
    let path = "crates/choreographer-tui/src/a/very/long/path/that/does/not/fit/anywhere/view.rs";
    SessionContext {
        index,
        count: 3,
        purpose: Purpose::Work,
        started_at: NOW,
        model: Some("claude-opus-5-6".into()),
        is_running: false,
        measured: Some(100_000),
        parts: vec![
            (ContextKind::Instructions, 20_000),
            (ContextKind::Files, 30_000),
            (ContextKind::Commands, 10_000),
            (ContextKind::NotVisible, 40_000),
        ],
        items: vec![
            item(ContextKind::Files, path, 25_000, 3),
            item(ContextKind::Commands, "cargo test", 10_000, 1),
        ],
        compactions: 1,
        is_incomplete: false,
    }
}

fn request(actions: &[Action]) -> Option<usize> {
    let [Action::Send(Command::ReadContext { of, session, .. })] = actions else {
        panic!("unexpected: {actions:?}");
    };
    assert_eq!(*of, ContextOf::Tasks(vec![TaskId(1)]));
    *session
}

fn answer(app: &mut App, id: u64, index: usize) {
    let session = Some(Box::new(session(index)));
    respond(app, id, Reply::Context { session });
}

fn sent(app: &mut App, id: u64) {
    app.spent.context.as_mut().unwrap().requested(Some(id));
}

fn has(app: &App, (width, height): (u16, u16), texts: &[&str]) {
    let shown = sized(app, width, height);
    for text in texts {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}

/// The runs of a task.
fn details() -> App {
    let mut app = sample();
    app.spent.details = Some(Of::Tasks(vec![TaskId(1)]));
    app
}

#[test]
fn it_shows_the_parts_and_the_largest_items_of_a_session() {
    let mut app = details();
    assert_eq!(request(&press(&mut app, 'f')), None);
    sent(&mut app, 60);
    has(&app, SIZES[0], &["Loading what the agent did"]);
    answer(&mut app, 60, 2);
    for size in SIZES {
        let texts = [
            "Work, 15 Jan 08:00, 3 of 3, Opus 5.6",
            "100k tokens at the end, measured",
            "Compacted once",
            "~ estimated from",
            "Instructions",
            " 20k  20%",
            "~30k  30%",
            "Not visible",
            "~40k  40%",
            "/view.rs",
            "read 3 times",
            "run once",
        ];
        has(&app, size, &texts);
    }
    // Without a measured size there is nothing to compare with.
    let mut codex = session(2);
    codex.measured = None;
    codex.parts = vec![(ContextKind::Commands, 10_000)];
    app.spent.context.as_mut().unwrap().session = Some(codex);
    has(&app, SIZES[0], &["did not report the size", "~10k"]);
    let shown = sized(&app, 120, 40);
    assert!(
        !shown.contains('%') && !shown.contains("measured"),
        "{shown}"
    );
}

#[test]
fn sessions_change_with_keys_and_buttons_and_late_answers_are_ignored() {
    for size in SIZES {
        let mut app = details();
        let click = |app: &mut App, text: &str| {
            let (column, _, row) = button(app, size, text);
            click_at(app, column, row)
        };
        assert_eq!(
            request(&click(&mut app, " f What fills the context ")),
            None
        );
        sent(&mut app, 60);
        answer(&mut app, 60, 2);
        assert_eq!(press(&mut app, ']'), [], "it is the last one");
        assert_eq!(request(&click(&mut app, " [ Earlier ")), Some(1));
        sent(&mut app, 61);
        assert_eq!(request(&press(&mut app, '[')), Some(0));
        sent(&mut app, 62);
        answer(&mut app, 61, 1);
        has(&app, size, &["Loading what the agent did"]);
        answer(&mut app, 62, 0);
        has(&app, size, &["1 of 3"]);
        assert_eq!(request(&click(&mut app, " ] Later ")), Some(1));
        sent(&mut app, 63);

        app.update(Message::Key(KeyCode::Esc.into()));
        has(&app, size, &["Started"]);
        answer(&mut app, 63, 1);
        assert!(app.spent.context.is_none());
        press(&mut app, 'f');
        press(&mut app, 'u');
        assert!(!app.covers_panes());
    }
}
