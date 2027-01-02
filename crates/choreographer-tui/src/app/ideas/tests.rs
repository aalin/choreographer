use super::*;
use crate::app::tests::{event, nothing_yet, opened, press, question, respond, says};
use crate::app::{Connection, Message};
use crate::view::tests::{cells, click_at, click_text, sized};
use choreographer_core::graph::Author;
use choreographer_core::idea::{DecisionId, Draft as Tasks};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Reply};
use choreographer_core::question::{Answer, Part};
use std::time::Duration;

const SIZE: (u16, u16) = (120, 40);
const NARROW: (u16, u16) = (80, 24);

pub fn summary(id: i64, title: &str) -> IdeaSummary {
    IdeaSummary {
        id: IdeaId(id),
        title: title.into(),
        state: IdeaState::Open,
        was_planned: false,
        created_at: 0,
        changed_at: 0,
        open_questions: 0,
        questions_with_architect: 0,
        has_draft: false,
        is_working: false,
        problem: None,
        architect_since: None,
        asked_since: None,
        drafted_at: None,
        decisions: 0,
    }
}

pub fn message(id: i64, speaker: Speaker, text: &str) -> ChatMessage {
    ChatMessage {
        id,
        speaker,
        text: text.into(),
        at: 0,
        is_unfinished: false,
        for_architect: false,
        asks: Vec::new(),
        closes: None,
        settled_by: None,
        agent: None,
        revision: None,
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

pub fn shown(app: &App) -> String {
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

pub fn act(app: &mut App, code: KeyCode) {
    let actions = key(app, code);
    answer(app, &actions);
}

fn tap(app: &mut App, text: &str) {
    let actions = click(app, text);
    answer(app, &actions);
}

/// Clicks on a text in a large window.
pub fn click(app: &mut App, text: &str) -> Vec<Action> {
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
pub fn ideas() -> App {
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
fn a_message_of_a_connected_agent_names_it_and_the_draft() {
    let mut app = ideas();
    act(&mut app, KeyCode::Char('i'));
    for (id, name, revision) in [(2, "Codex", Some(2)), (3, "", None)] {
        let message = ChatMessage {
            agent: Some(name.into()),
            revision,
            ..message(id, Speaker::Mcp, "Use steel")
        };
        let idea = IdeaId(2);
        event(&mut app, Event::IdeaMessage { idea, message });
    }
    let screen = shown(&app);
    for title in [
        "Codex, a connected agent, on draft revision 2",
        "A connected agent  ",
    ] {
        assert!(screen.contains(title), "{title:?} is missing:\n{screen}");
    }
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
    assert!(screen.contains("Write a message to try again."), "{screen}");
}

const QUESTION: QuestionId = QuestionId(5);

fn one_question() -> Question {
    question(
        QUESTION.0,
        "Who is a regular customer?",
        &["Five orders", "One year"],
    )
}

/// Two ideas and the planner ask a question with the same number. Nothing was read yet.
fn asking() -> App {
    let mut app = ideas();
    for (id, title) in [(1, "Coupons"), (2, "Export")] {
        let mut idea = summary(id, title);
        idea.open_questions = 1;
        event(&mut app, Event::IdeaChanged { idea });
    }
    let questions = vec![question(
        QUESTION.0,
        "Which database?",
        &["SQLite", "Postgres"],
    )];
    event(&mut app, Event::QuestionsChanged { questions });
    app
}

/// Does what the daemon does when an idea with a question and decisions is read.
fn read(app: &mut App, actions: &[Action]) {
    for action in actions {
        if let Action::Send(Command::ReadIdea { idea, .. }) = action {
            app.ideas.requested(Some(100));
            let summary = app.ideas.find(*idea).unwrap().summary.clone();
            let mut asks = message(QUESTION.0, Speaker::Planner, "");
            asks.asks = one_question().parts;
            let Reply::Idea(mut whole) = whole(summary, vec![asks]) else {
                unreachable!();
            };
            whole.questions = vec![one_question()];
            whole.decisions = vec![decision(1, "One coupon for each order", Author::User)];
            respond(app, 100, Reply::Idea(whole));
        }
    }
}

fn decision(id: i64, text: &str, by: Author) -> Decision {
    Decision {
        id: DecisionId(id),
        text: text.into(),
        by,
        question: None,
    }
}

fn act_and_read(app: &mut App, code: KeyCode) {
    let actions = key(app, code);
    read(app, &actions);
}

#[test]
fn an_answer_goes_to_the_idea_that_asked() {
    let mut app = asking();
    shown(&app);
    act_and_read(&mut app, KeyCode::Char('i'));
    act_and_read(&mut app, KeyCode::Down);
    app.caution = Duration::ZERO;
    // The button in the conversation, which is the first one from the left.
    let screen = shown(&app);
    assert!(!screen.contains("Answer with a message"), "{screen}");
    click(&mut app, " Answer ");
    let screen = shown(&app);
    assert!(screen.contains("Write my own answer"), "{screen}");
    key(&mut app, KeyCode::Down);

    // What was chosen stays, also while another idea is on the screen.
    key(&mut app, KeyCode::Char('c'));
    app.update(Message::Paste("roughly".into()));
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Esc);
    assert!(shown(&app).contains("Your answer is not sent"));
    act_and_read(&mut app, KeyCode::Up);
    let screen = shown(&app);
    assert!(!screen.contains("Your answer is not sent"), "{screen}");
    key(&mut app, KeyCode::Char('i'));
    key(&mut app, KeyCode::Char('i'));
    act_and_read(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Char('a'));
    let screen = shown(&app);
    assert!(screen.contains("Your comment: roughly"), "{screen}");
    let path = app.path.clone();
    let answers = vec![Answer {
        question: 1,
        options: vec![2],
        own: String::new(),
        comment: "roughly".into(),
    }];
    let expected = Command::AnswerIdea {
        path,
        idea: IdeaId(1),
        question: QUESTION,
        answers,
    };
    assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(expected)]);

    key(&mut app, KeyCode::Char('X'));
    let path = app.path.clone();
    let dismiss = Command::DismissIdeaQuestion {
        path,
        idea: IdeaId(1),
        question: QUESTION,
    };
    assert_eq!(press(&mut app, 'y'), [Action::Send(dismiss)]);
}

#[test]
fn a_question_that_ends_closes_its_list_and_says_so() {
    let mut app = asking();
    act_and_read(&mut app, KeyCode::Char('i'));
    key(&mut app, KeyCode::Char('a'));
    assert!(app.choosing().is_some());
    let idea = IdeaId(1);
    let questions = Vec::new();
    event(&mut app, Event::IdeaQuestionsChanged { idea, questions });
    assert!(app.choosing().is_some(), "that was another idea");
    let idea = IdeaId(2);
    let questions = Vec::new();
    event(&mut app, Event::IdeaQuestionsChanged { idea, questions });
    assert!(app.choosing().is_none());
    assert!(app.notice.as_ref().unwrap().contains("does not wait"));
}

#[test]
fn decisions_say_who_made_them() {
    let mut app = asking();
    act_and_read(&mut app, KeyCode::Char('i'));
    let screen = shown(&app);
    assert!(
        screen.contains("One coupon for each order (you)"),
        "{screen}"
    );
    let decisions = vec![
        decision(1, "Two coupons", Author::User),
        decision(2, "Codes have 8 letters", Author::Planner),
    ];
    let idea = IdeaId(2);
    event(&mut app, Event::IdeaDecisionsChanged { idea, decisions });
    // They stay when the idea is planned, but its questions do not wait any more.
    let mut planned = summary(2, "Export");
    planned.state = IdeaState::Planned;
    event(&mut app, Event::IdeaChanged { idea: planned });
    let screen = shown(&app);
    for text in ["Decisions 2", "Two coupons (you)", "8 letters (agent)"] {
        assert!(screen.contains(text), "{text} in\n{screen}");
    }
    assert!(!screen.contains("each order") && !screen.contains("Open questions"));

    // In a small window, they are behind a switch.
    let draw = |app: &App| sized(app, NARROW.0, NARROW.1);
    draw(&app);
    key(&mut app, KeyCode::Enter);
    assert!(!draw(&app).contains("Two coupons"));
    key(&mut app, KeyCode::Char('v'));
    assert!(draw(&app).contains("Two coupons (you)"));
    click_text(&mut app, NARROW, "v Conversation");
    assert!(!draw(&app).contains("Two coupons"));
}

#[test]
fn needs_you_leads_to_the_question_of_an_idea() {
    for size in [SIZE, NARROW] {
        for uses_mouse in [false, true] {
            let mut app = asking();
            event(
                &mut app,
                Event::QuestionsChanged {
                    questions: Vec::new(),
                },
            );
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("NEEDS YOU 2"), "{screen}");
            let actions = match uses_mouse {
                true => click_text(&mut app, size, "? Idea: Coupons"),
                false => press(&mut app, 'o'),
            };
            let idea = IdeaId(if uses_mouse { 1 } else { 2 });
            assert_eq!(app.ideas.chosen_id(), Some(idea));
            assert!(app.choosing().is_none(), "it was not read yet");
            read(&mut app, &actions);
            assert_eq!(app.choosing().unwrap().asked, Asked::Idea(idea, QUESTION));
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("Five orders"), "{screen}");
        }
    }
}

#[test]
fn the_agent_decides_the_rest_only_after_a_confirmation() {
    let mut app = asking();
    act_and_read(&mut app, KeyCode::Char('i'));
    press(&mut app, 'm');
    app.update(Message::Paste("I also think".into()));
    key(&mut app, KeyCode::Esc);
    assert_eq!(press(&mut app, 'd'), []);
    assert_eq!(press(&mut app, 'n'), []);
    assert_eq!(click(&mut app, "let the agent decide"), []);
    let screen = shown(&app);
    assert!(screen.contains("This ends the discussion"), "{screen}");
    let actions = press(&mut app, 'y');
    let [Action::Send(Command::TellIdea { idea, text, .. })] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!((*idea, text.as_str()), (IdeaId(2), "Decide the rest."));
    let draft = app.idea_draft(Some(IdeaId(2))).unwrap();
    assert_eq!(draft.text(), "I also think");
}

#[test]
fn the_box_is_directly_below_a_question_without_options() {
    let mut app = asking();
    act(&mut app, KeyCode::Char('i'));
    let mut asked = one_question();
    asked.parts.push(Part::new("What is it called?", &[]));
    let idea = app.ideas.find(IdeaId(2)).unwrap().summary.clone();
    let Reply::Idea(mut whole) = whole(idea, Vec::new()) else {
        unreachable!();
    };
    whole.questions = vec![asked];
    app.ideas.requested(Some(100));
    respond(&mut app, 100, Reply::Idea(whole));
    app.caution = Duration::ZERO;
    key(&mut app, KeyCode::Char('a'));
    key(&mut app, KeyCode::Enter);
    let screen = shown(&app);
    let row = |text: &str| screen.lines().position(|line| line.contains(text));
    let asked = row("What is it called?").unwrap_or_else(|| panic!("{screen}"));
    assert_eq!(row(" Your answer for "), Some(asked + 2), "{screen}");
    assert!(!screen.contains("Write my"), "{screen}");
}
