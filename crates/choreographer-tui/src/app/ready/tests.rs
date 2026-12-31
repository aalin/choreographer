use super::*;
use crate::app::Message;
use crate::app::tests::{event, opened, press, project, respond};
use crate::view::tests::{click, sized};
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Reply};

fn wait(app: &mut App, commits: usize, titles: &[&str]) {
    let work = titles.iter().zip(1..).map(|(title, id)| MergedWork {
        assignment: AssignmentId(id),
        task: Some(TaskId(id)),
        title: (*title).into(),
    });
    let mut project = project(ProjectState::Active);
    project.ready_for_main = (commits > 0).then(|| {
        Box::new(ReadyForMain {
            main: Some("main".into()),
            commit: "abc".into(),
            commits,
            work: work.collect(),
        })
    });
    event(app, Event::ProjectChanged { project });
}

#[test]
fn the_first_line_says_what_waits_and_nothing_if_nothing_does() {
    let mut app = opened(ProjectState::Active, &[]);
    let first = |app: &App, width| {
        let shown = sized(app, width, 24);
        shown.lines().next().unwrap().to_owned()
    };
    assert!(!first(&app, 120).contains("ready"));
    press(&mut app, 'P');
    assert!(app.ready.is_none() && app.notice.is_some());

    wait(&mut app, 1, &[]);
    assert!(first(&app, 120).contains(" P Promote 1 commit to main "));
    wait(&mut app, 3, &["One", "Two"]);
    assert!(first(&app, 120).contains(" P Promote 2 tasks to main "));
    // It gives way to the state of the project.
    assert!(first(&app, 45).contains(" P Promote 2 tasks "));
    // The shortest name stays when the state of the project takes most of the line.
    let narrow = first(&app, 30);
    assert!(
        narrow.contains("active") && narrow.contains(" P Promote "),
        "{narrow}"
    );
    assert!(!narrow.contains("tasks"), "{narrow}");
}

#[test]
fn promoting_needs_a_second_step_and_shows_how_it_ended() {
    let mut app = opened(ProjectState::Active, &[]);
    wait(&mut app, 3, &["One", "Two"]);
    assert_eq!(click(&mut app, "Promote 2 tasks"), []);
    assert_eq!(click(&mut app, "Promote to main"), []);
    let shown = sized(&app, 90, 24);
    assert!(shown.contains("Bring 3 commits into main? Nothing is pushed."));
    assert_eq!(press(&mut app, 'n'), []);
    assert!(app.ready.is_some(), "the list stays open");

    press(&mut app, 'P');
    let promote = Action::Send(Command::Promote {
        path: "/work/demo".into(),
        commit: "abc".into(),
    });
    assert_eq!(press(&mut app, 'y'), [promote]);
    press(&mut app, 'P');
    assert_eq!(app.confirming, None, "it is on its way");
    let refused = Reply::Promoted {
        has_moved: false,
        text: "Commit or stash them".into(),
    };
    respond(&mut app, 1, refused);
    let shown = sized(&app, 90, 24);
    assert!(shown.contains("Commit or stash them") && shown.contains("Promote to main"));

    wait(&mut app, 0, &[]);
    let moved = Reply::Promoted {
        has_moved: true,
        text: "main moved forward by 3 commits.".into(),
    };
    respond(&mut app, 2, moved);
    let shown = sized(&app, 90, 24);
    assert!(shown.contains("moved forward by 3 commits. Nothing was pushed."));
    assert!(!shown.contains("Promote to") && !shown.contains("tasks ready"));
    app.update(Message::Key(KeyCode::Esc.into()));
    assert!(app.ready.is_none());
}
