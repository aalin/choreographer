use super::*;
use crate::app::tests::{event, nothing_yet, opened, press, respond, says};
use crate::app::{Connection, Message};
use crate::view::tests::{cells, click_at, sized};
use choreographer_core::idea::Draft as Tasks;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Reply};

const SIZE: (u16, u16) = (120, 40);
const NARROW: (u16, u16) = (80, 24);

fn summary(id: i64, title: &str) -> IdeaSummary {
    IdeaSummary {
        id: IdeaId(id),
        title: title.into(),
        state: IdeaState::Open,
        was_planned: false,
        created_at: 0,
        changed_at: 0,
        open_questions: 0,
        is_working: false,
        problem: None,
    }
}

fn message(id: i64, speaker: Speaker, text: &str) -> ChatMessage {
    ChatMessage {
        id,
        speaker,
        text: text.into(),
        at: 0,
        is_unfinished: false,
        asks: Vec::new(),
        closes: None,
        images: Vec::new(),
    }
}

fn whole(summary: IdeaSummary, messages: Vec<ChatMessage>) -> Reply {
    Reply::Idea(Box::new(Whole {
        summary,
        messages,
        questions: Vec::new(),
        decisions: Vec::new(),
        draft: Tasks::default(),
        agent_now: None,
        agent_text: String::new(),
    }))
}

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

fn shown(app: &App) -> String {
    sized(app, SIZE.0, SIZE.1)
}

/// Answers the request for a conversation, if there is one.
fn answer(app: &mut App, actions: &[Action]) {
    for action in actions {
        if let Action::Send(Command::ReadIdea { idea, .. }) = action {
            app.ideas.requested(Some(100));
            let summary = app.ideas.find(*idea).unwrap().summary.clone();
            let text = format!("About {}", summary.title);
            let messages = vec![message(1, Speaker::User, &text)];
            respond(app, 100, whole(summary, messages));
        }
    }
}

fn act(app: &mut App, code: KeyCode) {
    let actions = key(app, code);
    answer(app, &actions);
}

fn tap(app: &mut App, text: &str) {
    let actions = click(app, text);
    answer(app, &actions);
}

/// Clicks on a text in a large window.
fn click(app: &mut App, text: &str) -> Vec<Action> {
    let rows = cells(app, SIZE.0, SIZE.1);
    let rows = rows
        .iter()
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>());
    let place = (0..).zip(rows).find_map(|(y, row)| {
        let start = row.find(text)?;
        Some((row[..start].chars().count() as u16, y))
    });
    let (x, y) = place.unwrap_or_else(|| panic!("no {text:?} in\n{}", shown(app)));
    click_at(app, x, y)
}

/// Two open ideas and a closed one. The view is not open.
fn ideas() -> App {
    let mut app = opened(ProjectState::Active, &[]);
    for (id, title) in [(1, "Coupons"), (2, "Export"), (3, "Gift cards")] {
        let mut idea = summary(id, title);
        if id == 3 {
            idea.state = IdeaState::Closed;
        }
        event(&mut app, Event::IdeaChanged { idea });
    }
    app
}

fn idea_says(app: &mut App, idea: i64, id: i64, text: &str) {
    let message = message(id, Speaker::Planner, text);
    let idea = IdeaId(idea);
    event(app, Event::IdeaMessage { idea, message });
}

#[test]
fn plan_begins_an_idea_apart_from_the_chat() {
    for text in ["/planning is hard", "see /plan"] {
        assert_eq!(planned(text), None, "{text}");
    }
    assert_eq!(planned(" /plan \n a\nb "), Some("a\nb"));

    let mut app = opened(ProjectState::Active, &[]);
    says(&mut app, 1, Speaker::Planner, "From the planner");
    press(&mut app, 'm');
    app.update(Message::PastedText("/plan Sell coupons".into(), None));
    let actions = key(&mut app, KeyCode::Enter);
    let [Action::Send(Command::StartIdea { text, .. })] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!(text, "Sell coupons");
    app.requested(Some(7));
    let screen = shown(&app);
    assert!(
        screen.contains("Sell coupons") && screen.contains("Sending"),
        "{screen}"
    );
    assert!(!screen.contains("From the planner"), "{screen}");

    let idea = summary(4, "Sell coupons");
    event(&mut app, Event::IdeaChanged { idea: idea.clone() });
    let messages = vec![message(1, Speaker::User, "Sell coupons")];
    respond(&mut app, 7, whole(idea, messages));
    assert_eq!(app.ideas.chosen_id(), Some(IdeaId(4)));
    // The numbers of the messages are the same as in the chat.
    idea_says(&mut app, 4, 2, "From the agent");
    says(&mut app, 2, Speaker::Planner, "Planner again");
    let screen = shown(&app);
    assert!(screen.contains("From the agent") && !screen.contains("Planner again"));
    assert!(!screen.contains("Sending"), "{screen}");
    press(&mut app, 'i');
    let screen = shown(&app);
    assert!(screen.contains("Planner again") && screen.contains("From the planner"));
    assert!(!screen.contains("From the agent") && !screen.contains("Sell coupons"));
}

#[test]
fn an_idea_that_was_refused_keeps_its_text() {
    let mut app = opened(ProjectState::Active, &[]);
    press(&mut app, 'i');
    press(&mut app, 'n');
    app.update(Message::Paste("Sell coupons".into()));
    key(&mut app, KeyCode::Enter);
    app.requested(Some(7));
    let message = "disk full".into();
    respond(&mut app, 7, Reply::Error { message });
    assert!(shown(&app).contains("Not sent: disk full"));
    press(&mut app, 'm');
    assert_eq!(app.form.as_ref().unwrap().text(), "Sell coupons");
    assert_eq!(app.form.as_ref().unwrap().purpose, Purpose::Idea(None));

    // It began, although the connection was lost before the answer.
    key(&mut app, KeyCode::Enter);
    app.update(Message::Disconnected);
    assert!(app.has_unsent());
    app.update(Message::Connected);
    let mut idea = summary(5, "Sell coupons");
    idea.created_at = i64::MAX;
    let mut reply = nothing_yet(app.project.clone().unwrap());
    reply.ideas.push(idea);
    respond(&mut app, 1, Reply::Opened(Box::new(reply)));
    assert!(!app.has_unsent());
}

#[test]
fn ideas_keep_what_belongs_to_them() {
    let mut app = ideas();
    act(&mut app, KeyCode::Char('i'));
    assert_eq!(app.ideas.chosen_id(), Some(IdeaId(2)), "the newest one");
    for id in 2..60 {
        idea_says(&mut app, 2, id, &format!("Export says {id}\n\nmore"));
    }
    let mut busy = summary(2, "Export");
    busy.is_working = true;
    event(&mut app, Event::IdeaChanged { idea: busy });
    let text = "I write about exports".into();
    let from = 0;
    let idea = IdeaId(2);
    event(&mut app, Event::IdeaText { idea, from, text });
    assert!(shown(&app).contains("I write about exports"));
    key(&mut app, KeyCode::PageUp);
    key(&mut app, KeyCode::PageUp);
    let before = shown(&app);
    press(&mut app, 'm');
    app.update(Message::Paste("Draft for exports".into()));
    key(&mut app, KeyCode::Esc);

    act(&mut app, KeyCode::Down);
    let screen = shown(&app);
    assert!(screen.contains("About Coupons"), "{screen}");
    assert!(!screen.contains("Draft for exports") && !screen.contains("Export says"));
    press(&mut app, 'm');
    app.update(Message::Paste("Draft for coupons".into()));
    // This one is not on the screen, and says something.
    idea_says(&mut app, 2, 60, "The end");
    key(&mut app, KeyCode::Esc);
    assert!(shown(&app).contains("new answer") || app.ideas.waiting() == 1);

    act(&mut app, KeyCode::Up);
    assert_eq!(app.ideas.waiting(), 0);
    let screen = shown(&app);
    assert!(screen.contains("Draft for exports") && !screen.contains("Draft for coupons"));
    // The position is the same as before.
    let line = before.lines().find(|line| line.contains("Export says"));
    let line = line.unwrap().split('"').nth(1).unwrap();
    let text: Vec<_> = line.split("Export says ").collect();
    let number = text[1].split_whitespace().next().unwrap();
    assert!(
        screen.contains(&format!("Export says {number}")),
        "{screen}"
    );
    assert!(!screen.contains("The end"));
}

#[test]
fn keys_alone_and_the_mouse_alone_are_enough() {
    for size in [SIZE, NARROW] {
        let is_narrow = size == NARROW;
        let draw = |app: &App| sized(app, size.0, size.1);
        let mut app = ideas();
        draw(&app);
        act(&mut app, KeyCode::Char('i'));
        draw(&app);
        act(&mut app, KeyCode::Down);
        if is_narrow {
            assert!(!draw(&app).contains("About Coupons"));
            act(&mut app, KeyCode::Enter);
        }
        let screen = draw(&app);
        assert!(screen.contains("About Coupons"), "{screen}");
        key(&mut app, KeyCode::Enter);
        app.update(Message::Paste("a thought".into()));
        for _ in 0..if is_narrow { 3 } else { 2 } {
            draw(&app);
            key(&mut app, KeyCode::Esc);
        }
        assert!(!app.ideas.is_open());
        draw(&app);
        press(&mut app, 'i');
        if is_narrow {
            draw(&app);
            key(&mut app, KeyCode::Enter);
        }
        let screen = draw(&app);
        assert!(screen.contains("About Coupons") && screen.contains("a thought"));
    }

    let mut app = ideas();
    tap(&mut app, "i ideas");
    tap(&mut app, "Coupons");
    tap(&mut app, "Write about this idea");
    app.update(Message::Paste("a thought".into()));
    tap(&mut app, "Export");
    assert!(app.form.is_none() && shown(&app).contains("About Export"));
    tap(&mut app, "i Back");
    assert!(!app.ideas.is_open());
    tap(&mut app, "i ideas");
    tap(&mut app, "Coupons");
    assert!(shown(&app).contains("a thought"));
    tap(&mut app, "New idea");
    assert_eq!(app.form.as_ref().unwrap().purpose, Purpose::Idea(None));
}

#[test]
fn a_closed_idea_takes_no_text_until_it_is_open_again() {
    let mut app = ideas();
    act(&mut app, KeyCode::Char('i'));
    tap(&mut app, "Gift cards");
    let screen = shown(&app);
    assert!(screen.contains("This idea is closed."), "{screen}");
    press(&mut app, 'm');
    assert!(app.form.is_none() && app.notice.is_some());
    assert_eq!(app.image_place(), None);
    let idea = IdeaId(3);
    let path = app.path.clone();
    let reopen = Command::ReopenIdea { path, idea };
    assert_eq!(click(&mut app, "Open again"), [Action::Send(reopen)]);
    let open = summary(3, "Gift cards");
    event(&mut app, Event::IdeaChanged { idea: open.clone() });
    press(&mut app, 'm');
    app.update(Message::Paste("Once more".into()));

    // Somebody else closes it while the user writes.
    let mut closed = open;
    closed.state = IdeaState::Closed;
    event(&mut app, Event::IdeaChanged { idea: closed });
    assert!(app.form.is_none());
    assert_eq!(app.idea_draft(Some(idea)).unwrap().text(), "Once more");

    tap(&mut app, "Export");
    press(&mut app, 'x');
    let path = app.path.clone();
    let idea = IdeaId(2);
    let close = Command::CloseIdea { path, idea };
    assert_eq!(press(&mut app, 'y'), [Action::Send(close)]);
}

#[test]
fn an_idea_is_read_again_after_the_connection_was_lost() {
    let mut app = ideas();
    act(&mut app, KeyCode::Char('i'));
    let summaries: Vec<_> = app
        .ideas
        .all
        .iter()
        .map(|one| one.summary.clone())
        .collect();
    app.update(Message::Disconnected);
    assert_eq!(app.connection, Connection::Reconnecting);
    app.update(Message::Connected);
    let mut reply = nothing_yet(app.project.clone().unwrap());
    reply.ideas = summaries;
    let problem = "no such model";
    reply.ideas[1].problem = Some(problem.into());
    let failed = reply.ideas[1].clone();
    let actions = respond(&mut app, 1, Reply::Opened(Box::new(reply)));
    let path = app.path.clone();
    let idea = IdeaId(2);
    let read = Action::Send(Command::ReadIdea { path, idea });
    assert!(actions.contains(&read), "{actions:?}");
    app.ideas.requested(Some(9));
    let messages = vec![
        message(1, Speaker::User, "About Export"),
        message(2, Speaker::Planner, "Said meanwhile"),
    ];
    respond(&mut app, 9, whole(failed, messages));
    let screen = shown(&app);
    assert!(screen.contains("Said meanwhile"), "{screen}");
    assert!(
        screen.contains("The agent failed: no such model."),
        "{screen}"
    );
    assert!(screen.contains("tries once more"), "{screen}");
}
