use super::*;
use crate::app::tests::{event, opened, press, respond, reviewing, working};
use crate::app::{Action, Message};
use crate::output::tests::{did, entry};
use crate::previews::tests::{SIZE, find, rows, settle, write};
use crate::view::tests::{click_at, sized};
use choreographer_core::activity::{Call, CallState, EntryId};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{ChatMessage, Event, Reply, Speaker};
use ratatui::crossterm::event::KeyCode;
use std::fs;
use tempfile::TempDir;

/// The directory for images that agents opened, with these.
fn kept(app: &App, files: &[&str]) -> TempDir {
    let temp = tempfile::tempdir().unwrap();
    for file in files {
        write(temp.path(), file);
    }
    app.previews.open_seen(temp.path().into());
    temp
}

fn image(file: &str, after: Option<i64>) -> SeenImage {
    SeenImage {
        file: file.into(),
        entry: EntryId { run: 1, number: 1 },
        at: 0,
        after,
    }
}

fn open(temp: &TempDir, file: &str, name: &str) -> Action {
    Action::OpenImage {
        path: fs::canonicalize(temp.path().join(file)).unwrap(),
        name: name.into(),
    }
}

/// The output of a worker that looked at these images with a single call.
fn looked(files: &[&str]) -> App {
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    let mut call = Call::new("Read", "/tmp/page.png");
    call.state = CallState::Worked;
    call.summary = Some("Read an image".into());
    call.images = files.iter().map(|file| (*file).to_owned()).collect();
    let entries = vec![
        entry(0, did("I look at the page.")),
        entry(1, What::Call(Box::new(call))),
        entry(2, did("It looks right.")),
    ];
    app.output.set(entries, None);
    app.panes.focus(Pane::Details);
    app
}

#[test]
fn an_image_is_below_its_call_in_the_output() {
    let mut app = looked(&["a.png", "b.png"]);
    app.previews.support();
    let temp = kept(&app, &["a.png", "b.png"]);
    let before = find(&app, "It looks right.");
    assert!(settle(&app).contains("a=T"));
    assert_eq!(find(&app, "It looks right."), before, "nothing moves");
    let places = rows(&app);
    // The pane is too narrow for both side by side.
    assert_eq!(places.len(), 16);
    assert_eq!(places[0].1, find(&app, "Read an image").1 + 1);
    let name = find(&app, "Image 1");
    assert_eq!(name.1, places[7].1 + 1);
    assert!(name.1 < before.1);

    // The click and the key open the same one.
    let first = open(&temp, "a.png", "Image 1");
    let second = open(&temp, "b.png", "Image 2");
    let (x, y) = places[3];
    assert_eq!(click_at(&mut app, x + 5, y), std::slice::from_ref(&first));
    for expected in [&first, &second, &first] {
        assert_eq!(press(&mut app, 'I'), std::slice::from_ref(expected));
        assert!(sized(&app, SIZE.0, SIZE.1).contains(" enter open image "));
    }
    let actions = app.update(Message::Key(KeyCode::Enter.into()));
    assert_eq!(actions, [first]);
}

#[test]
fn without_previews_there_is_a_name_or_that_the_image_is_gone() {
    let mut app = looked(&["a.png", "gone.png"]);
    let temp = kept(&app, &["a.png"]);
    let (x, y) = find(&app, "Image 1");
    assert_eq!(y, find(&app, "Read an image").1 + 1);
    let gone = "Image 2 is no longer available";
    assert_eq!(find(&app, gone).1, y);
    assert!(rows(&app).is_empty());
    assert_eq!(click_at(&mut app, x, y), [open(&temp, "a.png", "Image 1")]);
    // It can be removed while the user looks at it.
    fs::remove_file(temp.path().join("a.png")).unwrap();
    assert_eq!(click_at(&mut app, x, y), []);
    let gone = "Image 1 is no longer available";
    assert_eq!(app.notice.as_deref(), Some(gone));
    find(&app, gone);
}

#[test]
fn the_images_of_the_planner_are_between_the_messages() {
    let mut app = opened(ProjectState::Active, &[]);
    app.previews.support();
    let temp = kept(&app, &["a.png", "b.png"]);
    let message = |id, speaker, text: &str| ChatMessage {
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
    };
    app.chat.messages = vec![
        message(3, Speaker::User, "Look at the page"),
        message(5, Speaker::Planner, "I have seen it"),
    ];
    app.panes.focus(Pane::Planner);
    let of = SeenIn::Conversation { from: 3 };
    app.seen.requested(Some(7), of);
    let images = vec![image("a.png", Some(3))];
    respond(&mut app, 7, Reply::Seen { images });
    settle(&app);
    let places = rows(&app);
    assert_eq!(places.len(), 5, "smaller than those of the user");
    assert!(find(&app, "Look at the page").1 < places[0].1);
    assert!(places[4].1 < find(&app, "I have seen it").1);

    let new = image("b.png", Some(5));
    event(&mut app, Event::PlannerSaw { image: new });
    settle(&app);
    let places = rows(&app);
    assert_eq!(places.len(), 10);
    assert!(places[5].1 > find(&app, "I have seen it").1);
    let (x, y) = places[5];
    assert_eq!(click_at(&mut app, x, y), [open(&temp, "b.png", "Image 1")]);
}

#[test]
fn a_review_has_a_section_only_with_images() {
    let mut app = reviewing();
    app.previews.support();
    let files: Vec<_> = (0..9).map(|number| format!("{number}.png")).collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let temp = kept(&app, &files);
    let work = AssignmentId(1);
    let answer = |app: &mut App, images| {
        app.seen
            .requested(Some(7), SeenIn::Work { assignment: work });
        respond(app, 7, Reply::Seen { images });
    };
    answer(&mut app, Vec::new());
    assert!(!sized(&app, SIZE.0, SIZE.1).contains("Images"));

    let images = files.iter().map(|file| image(file, None)).collect();
    answer(&mut app, images);
    settle(&app);
    assert_eq!(rows(&app).len(), 5, "only one row at first");
    let title = find(&app, "Images");
    assert!(title.1 < rows(&app)[0].1);
    assert!(rows(&app)[4].1 < find(&app, "src/a.rs").1);
    assert_eq!(press(&mut app, 'I'), [open(&temp, "0.png", "Image 1")]);

    let (x, y) = find(&app, " more ");
    click_at(&mut app, x, y);
    settle(&app);
    // The others can be reached without the previews of the first ones.
    let mut steps = 0;
    while !sized(&app, SIZE.0, SIZE.1).contains("Image 9") {
        press(&mut app, 'j');
        steps += 1;
        assert!(steps < 60);
    }
    press(&mut app, 'e');
    settle(&app);
    assert_eq!(rows(&app).len(), 5);
}
