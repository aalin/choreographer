use super::*;
use crate::app::Message;
use crate::app::tests::{NOW, assignment, entry, event, press};
use crate::board::tests::{hold, planned, work};
use crate::view::tests::{click_text, sized};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Fit, Misfit};
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::{ChatMessage, Event, Reply, ServerMessage, Speaker};
use choreographer_core::search::{Around, Whole};

const SIZE: (u16, u16) = (80, 24);

/// 1 is merged, 2 runs, 3 waits for a review, 4 comes next, and 5 is on hold.
fn app() -> App {
    let mut app = planned(&[&[], &[], &[], &[], &[]]);
    let mut plan = app.plan.clone();
    let titles = [
        "Colors of the board",
        "Colors of the graph",
        "Scroll the help",
        "Show the next step",
        "Größe der Spalten",
    ];
    for (task, title) in plan.graph.tasks.iter_mut().zip(titles) {
        task.title = title.into();
    }
    plan.graph.tasks[3].description = "First.\nIt uses the colors, too.".into();
    event(&mut app, Event::PlanChanged { plan });
    work(&mut app, 1, AssignmentState::Done);
    work(&mut app, 2, AssignmentState::Running);
    work(&mut app, 3, AssignmentState::InReview);
    hold(&mut app, 5, "later");
    sized(&app, SIZE.0, SIZE.1);
    app
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn find(app: &mut App, text: &str) -> Vec<i64> {
    press(app, '/');
    text.chars()
        .for_each(|character| drop(press(app, character)));
    results(app)
}

fn results(app: &App) -> Vec<i64> {
    let rows = app.find.as_ref().unwrap().rows.iter();
    rows.filter_map(|row| row.number).collect()
}

fn selected(app: &App) -> i64 {
    app.selected_id().map_or(0, |task| task.0)
}

#[test]
fn work_that_goes_on_comes_before_merged_work_and_states_limit_the_result() {
    for (text, expected) in [
        ("colors", &[2, 1, 4][..]),
        ("merged", &[1]),
        ("colors running", &[2]),
        ("on hold", &[5]),
        ("needs you", &[3]),
        // Its title has the word, too.
        ("next", &[4]),
        ("review", &[3]),
        ("grosse", &[5]),
    ] {
        assert_eq!(find(&mut app(), text), expected, "{text}");
    }
    for text in ["conflicts", "resolving conflicts", "working", "running"] {
        let mut app = app();
        let conflicts = Misfit::Conflicts(vec!["src/a.rs".into()]);
        *app.assignments[1].fit = Fit::Misfit(conflicts);
        assert_eq!(find(&mut app, text), [2], "{text}");
    }
    let mut app = app();
    find(&mut app, "colors");
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in ["3 found", "2 Colors of the graph", "working", "It uses the"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    key(&mut app, KeyCode::Esc);
    find(&mut app, "xyz");
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("No task matches."), "{shown}");
}

#[test]
fn a_result_is_selected_where_the_user_is() {
    let enter = |app: &mut App| key(app, KeyCode::Enter);
    // The list and the details.
    let mut listed = app();
    find(&mut listed, "colors");
    key(&mut listed, KeyCode::Down);
    enter(&mut listed);
    assert!(listed.find.is_none() && listed.shows_details());
    assert_eq!(selected(&listed), 1);
    // The board, also in a column that was not visible.
    let mut board = app();
    press(&mut board, 'b');
    find(&mut board, "5");
    enter(&mut board);
    assert!(board.board.is_open());
    assert_eq!(selected(&board), 5);
    let shown = sized(&board, SIZE.0, SIZE.1);
    assert!(shown.contains("5 Größe"), "{shown}");
    // The graph.
    let mut graph = app();
    press(&mut graph, 'g');
    find(&mut graph, "scrol");
    sized(&graph, SIZE.0, SIZE.1);
    click_text(&mut graph, SIZE, "the help");
    assert!(graph.find.is_none());
    assert_eq!((graph.view(), selected(&graph)), (View::Graph, 3));
    let shown = Target::Select(Selection::Task(TaskId(3)));
    sized(&graph, SIZE.0, SIZE.1);
    assert!(graph.hits.borrow().shows(shown));
    // The board does not show cancelled work.
    let mut cancelled = app();
    let assignment = assignment(99, AssignmentState::Cancelled);
    event(&mut cancelled, Event::AssignmentChanged { assignment });
    press(&mut cancelled, 'b');
    find(&mut cancelled, "cancelled");
    enter(&mut cancelled);
    assert!(!cancelled.board.is_open() && cancelled.shows_details());
    assert_eq!(cancelled.selection, Some(Selection::Work(AssignmentId(99))));
}

#[test]
fn closing_changes_nothing() {
    let mut app = app();
    press(&mut app, 'j');
    press(&mut app, 'm');
    // In a text box, it is a character.
    press(&mut app, '/');
    assert!(app.find.is_none());
    let before = sized(&app, SIZE.0, SIZE.1);
    let click = |app: &mut App, text| drop(click_text(app, SIZE, text));
    for close in [
        (|app| key(app, KeyCode::Esc)) as fn(&mut App),
        // Beside the field, where the button was.
        |app| drop(click_text(app, SIZE, "/work/demo")),
    ] {
        click(&mut app, "/ find");
        press(&mut app, 'x');
        key(&mut app, KeyCode::Down);
        assert_ne!(sized(&app, SIZE.0, SIZE.1), before);
        close(&mut app);
        assert!(app.find.is_none());
        assert_eq!(sized(&app, SIZE.0, SIZE.1), before);
    }
    assert_eq!(app.form.as_ref().unwrap().text(), "/");
    // Going to a task keeps the text as a draft.
    click(&mut app, "/ find");
    key(&mut app, KeyCode::Enter);
    assert!(app.form.is_none() && app.drafts.len() == 1);
}

#[test]
fn the_chosen_result_stays_when_the_plan_changes() {
    let mut app = app();
    assert_eq!(find(&mut app, "colors"), [2, 1, 4]);
    // Merged work is less important, and a new task would come first.
    work(&mut app, 2, AssignmentState::Done);
    let mut plan = app.plan.clone();
    plan.graph.tasks[4].title = "Colors".into();
    event(&mut app, Event::PlanChanged { plan });
    assert_eq!(results(&app), [2, 1, 4, 5]);
    let chosen = |app: &App| app.find.as_ref().unwrap().chosen;
    assert_eq!(chosen(&app), Some(Goal::Show(Selection::Task(TaskId(2)))));
    // If it is gone, enter goes nowhere.
    let mut plan = app.plan.clone();
    plan.graph.tasks.remove(1);
    plan.states.remove(1);
    event(&mut app, Event::PlanChanged { plan });
    assert_eq!((results(&app), chosen(&app)), (vec![1, 4, 5], None));
    assert!(app.notice.is_some());
    key(&mut app, KeyCode::Enter);
    assert!(app.find.is_some());
}

#[test]
fn without_a_text_it_offers_what_was_seen_and_what_goes_on() {
    let mut app = app();
    assert_eq!(find(&mut app, ""), [3, 2, 4]);
    for number in ["1", "5"] {
        key(&mut app, KeyCode::Esc);
        find(&mut app, number);
        key(&mut app, KeyCode::Enter);
    }
    // The current one is 5.
    assert_eq!(find(&mut app, ""), [1, 3, 2, 4]);
}

fn hit(kind: Kind, id: i64, passage: &str) -> Hit {
    let word = passage.find("whale").unwrap();
    Hit {
        kind,
        id,
        task: (kind != Kind::Conversation).then_some(TaskId(1)),
        assignment: matches!(kind, Kind::Reviews | Kind::Summaries).then_some(AssignmentId(11)),
        at: NOW - 3 * 3_600_000,
        passage: passage.into(),
        marks: std::iter::once(word..word + 5).collect(),
    }
}

fn answer(app: &mut App, result: Reply) -> Vec<Action> {
    app.update(Message::Server(ServerMessage::Response { id: 9, result }))
}

/// Types a text and lets the daemon find something.
fn find_texts(app: &mut App, text: &str, hits: Vec<Hit>) {
    find(app, text);
    let text = text.into();
    answer(app, Reply::Hits { text, hits });
}

fn message(id: i64, text: &str) -> ChatMessage {
    ChatMessage {
        id,
        speaker: Speaker::Planner,
        text: text.into(),
        at: 0,
        asks: Vec::new(),
        closes: None,
        settled_by: None,
        agent: None,
        revision: None,
        images: Vec::new(),
        is_unfinished: false,
        for_architect: false,
    }
}

#[test]
fn other_texts_come_below_the_tasks_and_only_for_the_current_text() {
    let mut app = app();
    press(&mut app, '/');
    let asked = |text: &str| {
        let (path, text) = ("/work/demo".into(), text.into());
        Action::Send(Command::Search { path, text })
    };
    assert_eq!(press(&mut app, 'c'), [asked("c")]);
    assert_eq!(press(&mut app, 'o'), [asked("co")]);
    let old = vec![hit(Kind::Log, 1, "old whale")];
    let new = vec![
        hit(Kind::Conversation, 7, "a new whale"),
        hit(Kind::Log, 8, "whale"),
    ];
    let reply = |text: &str, hits: &[Hit]| Reply::Hits {
        text: text.into(),
        hits: hits.to_vec(),
    };
    key(&mut app, KeyCode::Down);
    let chosen = |app: &App| app.find.as_ref().unwrap().chosen;
    let before = chosen(&app);
    answer(&mut app, reply("c", &old));
    assert!(app.find.as_ref().unwrap().hits.is_empty());
    answer(&mut app, reply("co", &new));
    // Neither an answer that comes late nor one that comes twice changes anything.
    answer(&mut app, reply("c", &old));
    answer(&mut app, reply("co", &old));
    assert_eq!(app.find.as_ref().unwrap().hits, new);
    assert_eq!((chosen(&app), results(&app)), (before, vec![2, 1, 4]));
    let shown = sized(&app, SIZE.0, SIZE.1);
    let lines = [
        "3 tasks, 2 texts",
        "Conversation",
        "a new whale",
        "3 h ago",
        "Log",
        "1 whale",
    ];
    for text in lines {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    key(&mut app, KeyCode::PageDown);
    assert_eq!(chosen(&app), Some(Goal::Text(Kind::Log, 8)));
    // Its task is in the plan.
    key(&mut app, KeyCode::Enter);
    assert_eq!((app.find.is_none(), selected(&app)), (true, 1));
}

#[test]
fn an_older_message_is_loaded_and_the_text_box_is_kept() {
    let mut app = app();
    for id in 500..540 {
        let message = message(id, "New");
        event(&mut app, Event::Chat { message });
    }
    let wide = (120, 40);
    sized(&app, wide.0, wide.1);
    app.panes.toggle(Pane::Planner);
    press(&mut app, 'n');
    "My idea".chars().for_each(|c| drop(press(&mut app, c)));
    click_text(&mut app, wide, "/ find");
    let text = "whale".to_owned();
    "whale".chars().for_each(|c| drop(press(&mut app, c)));
    let hits = vec![hit(Kind::Conversation, 50, "the whale swims")];
    answer(&mut app, Reply::Hits { text, hits });
    let asked = app.update(Message::Key(KeyCode::Enter.into()));
    let (path, kind, id) = ("/work/demo".into(), Kind::Conversation, 50);
    let expected = Command::ReadFound { path, kind, id };
    assert_eq!(asked, [Action::Send(expected)]);
    assert_eq!(app.drafts.len(), 1);
    let mut messages: Vec<_> = (30..130)
        .map(|id| message(id, &format!("Old {id}")))
        .collect();
    messages[20].text = format!("{}\n\nLook, the whale swims", "Long\n\n".repeat(60));
    let next = Some(130);
    answer(&mut app, Reply::Messages(Around { id, messages, next }));
    let shown = sized(&app, wide.0, wide.1);
    assert!(shown.contains("Look, the whale swims"), "{shown}");
    assert!(!shown.contains("New"), "{shown}");
    assert!(
        app.idle(std::time::Instant::now()).is_some(),
        "the mark ends"
    );
    app.clock = || NOW + 60_000;
    assert_eq!(app.idle(std::time::Instant::now()), None);
    // New messages do not move it, and what is left out is said.
    let message = message(600, "Newest");
    event(&mut app, Event::Chat { message });
    // Only the button says that there is something new.
    let without_button = |screen: &str| -> Vec<String> {
        let lines = screen.lines().filter(|line| !line.contains('\u{2193}'));
        // The scrollbar moves, because there is more below.
        lines
            .map(|line| line.replace(['\u{2590}', '\u{2595}'], ""))
            .collect()
    };
    let now = sized(&app, wide.0, wide.1);
    assert!(now.contains("\u{2193} 1 new message"), "{now}");
    assert_eq!(without_button(&now), without_button(&shown));
    let gap = app
        .chat
        .messages
        .iter()
        .position(|message| message.id == 130)
        .unwrap();
    assert!(app.chat.messages[gap].text.contains("not shown"));
    assert_eq!(app.chat.messages[gap + 1].id, 500);
}

#[test]
fn a_text_opens_where_it_can_be_read() {
    let open = |app: &mut App, hit: Hit| {
        find_texts(app, "whale", vec![hit]);
        key(app, KeyCode::Enter);
        sized(app, SIZE.0, SIZE.1)
    };
    // Far down in the instructions.
    let mut instructed = app();
    let mut plan = instructed.plan.clone();
    let text = format!("{}See the **whale** swim.", "A whale.\n\n".repeat(80));
    plan.graph.tasks[0].specification = Some(text);
    event(&mut instructed, Event::PlanChanged { plan });
    let passage = "A whale. See the **whale** swim.";
    let mut found = hit(Kind::Instructions, 1, passage);
    let last = passage.rfind("whale").unwrap();
    found.marks = std::iter::once(last..last + 5).collect();
    let shown = open(&mut instructed, found);
    assert_eq!(instructed.view(), View::Instructions);
    assert!(shown.contains("See the whale swim."), "{shown}");
    // No view shows an earlier review by itself.
    let mut reviewed = app();
    open(&mut reviewed, hit(Kind::Reviews, 3, "no whale here"));
    assert_eq!((reviewed.view(), selected(&reviewed)), (View::Output, 1));
    let whole = Whole {
        kind: Kind::Reviews,
        id: 3,
        at: NOW - 7_200_000,
        text: "Please, no whale here".into(),
    };
    answer(&mut reviewed, Reply::Found(whole));
    let shown = sized(&reviewed, SIZE.0, SIZE.1);
    for text in ["Earlier review, 2 h ago", "Please, no whale here"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    press(&mut reviewed, 'v');
    assert!(reviewed.place.is_none());
    // An old entry of the log that names no task.
    let mut logged = app();
    let entry = entry(90, "New");
    event(&mut logged, Event::Logged { entry });
    let mut found = hit(Kind::Log, 5, "whale");
    found.task = None;
    open(&mut logged, found);
    let whole = Whole {
        kind: Kind::Log,
        id: 5,
        at: 0,
        text: "The whale left".into(),
    };
    answer(&mut logged, Reply::Found(whole));
    let shown = sized(&logged, SIZE.0, SIZE.1);
    assert_eq!(logged.view(), View::Log);
    assert!(shown.contains("The whale left"), "{shown}");
}
