use super::*;
use crate::app::tests::{assignment, choose, event, press, respond, reviewing, working};
use crate::app::{Action, App, Confirm, View};
use crate::view::tests::sized;
use choreographer_core::protocol::{Command, Event, Reply};

const ID: AssignmentId = AssignmentId(1);

/// A new file with these lines, as git shows it.
fn file(name: &str, lines: &[String]) -> String {
    let text: String = lines.iter().map(|line| format!("+{line}\n")).collect();
    format!(
        "diff --git a/{name} b/{name}\nnew file mode 100644\n@@ -0,0 +1,{} @@\n{text}",
        lines.len()
    )
}

fn numbered(name: &str, count: usize) -> Vec<String> {
    (1..=count).map(|line| format!("{name} {line}.")).collect()
}

fn arrives(app: &mut App, diff: &str) {
    let changes = SoFar {
        diff: diff.into(),
        added: diff.matches("\n+").count(),
        ..SoFar::default()
    };
    let changes = Ok(Box::new(changes));
    let assignment = ID;
    let arrived = Event::SoFar {
        assignment,
        changes,
    };
    event(app, arrived);
}

/// The user looks at the changes of a running worker.
fn looking(diff: &str) -> App {
    let mut app = working(vec![assignment(1, AssignmentState::Running)]);
    choose(&mut app, ID);
    let look = |assignment| Action::Send(Command::LookAt { assignment });
    assert_eq!(press(&mut app, 'v'), [look(Some(ID))]);
    assert_eq!(app.view(), View::SoFar);
    arrives(&mut app, diff);
    app
}

fn diff(app: &mut App) -> &mut Reviewing {
    app.so_far.reviewing_mut().unwrap()
}

/// The line of the screen with this text.
fn line(app: &App, text: &str) -> usize {
    let screen = sized(app, 100, 30);
    let mut lines = screen.lines();
    let found = lines.position(|line| line.contains(text));
    found.unwrap_or_else(|| panic!("{text} is missing in\n{screen}"))
}

/// The texts with a mark.
fn marked(app: &mut App) -> Vec<String> {
    let reviewing = diff(app);
    let rows = reviewing.new.iter();
    rows.map(|row| reviewing.rows[*row].text.clone()).collect()
}

#[test]
fn an_update_does_not_move_what_the_user_reads() {
    let mut lines = numbered("line", 80);
    let mut app = looking(&file("m", &lines));
    let row = |app: &mut App, text: &str| {
        let mut rows = diff(app).rows.iter();
        rows.position(|row| row.text == text).unwrap()
    };
    sized(&app, 100, 30);
    diff(&mut app).cursor = row(&mut app, "line 50.");
    sized(&app, 100, 30);
    diff(&mut app).move_by(-5);
    let place = line(&app, "line 45.");

    // Another file and other lines above, also between the edge of the screen and the cursor.
    lines.splice(0..0, numbered("start", 7));
    lines.insert(50, "between".into());
    let other = file("a", &numbered("other", 9));
    arrives(&mut app, &(other.clone() + &file("m", &lines)));
    assert_eq!(line(&app, "line 45."), place);
    let cursor = diff(&mut app).cursor;
    assert_eq!(cursor, row(&mut app, "line 45."));

    // The line is gone, and then its file.
    lines.retain(|line| line != "line 45.");
    arrives(&mut app, &(other.clone() + &file("m", &lines)));
    let cursor = diff(&mut app).cursor;
    assert_eq!(cursor, row(&mut app, "line 46."));
    arrives(&mut app, &other);
    sized(&app, 100, 30);
    assert!(diff(&mut app).cursor < diff(&mut app).rows.len());
    arrives(&mut app, "");
    assert!(sized(&app, 100, 30).contains("No changes yet."));
}

#[test]
fn what_is_new_is_marked_until_the_user_comes_back() {
    let lines = ["{", "one", "}"].map(String::from);
    let more = ["{", "one", "}", "{", "two", "}"].map(String::from);
    let (a, b) = (file("a", &lines), file("b", &lines));
    let mut app = looking(&(a.clone() + &b));
    assert!(marked(&mut app).is_empty());
    let now = a + &file("b", &more);
    arrives(&mut app, &now);
    assert_eq!(marked(&mut app), ["b", "{", "two", "}"]);
    // It stays while the user reads.
    arrives(&mut app, &now);
    assert_eq!(marked(&mut app).len(), 4);
    // The selected task has two such signs, and one explains them.
    let screen = sized(&app, 100, 40);
    assert_eq!(screen.matches("\u{258c}").count(), 5 + 2, "{screen}");
    assert!(screen.contains("2 files, 9 lines added, 0 removed"));

    while app.view() != View::Output {
        press(&mut app, 'v');
    }
    // Nobody looks, so it does not count.
    arrives(&mut app, "");
    let look = Command::LookAt {
        assignment: Some(ID),
    };
    assert_eq!(press(&mut app, 'v'), [Action::Send(look)]);
    arrives(&mut app, &now);
    assert!(marked(&mut app).is_empty());
    arrives(&mut app, &(now + &file("c", &lines[1..2])));
    assert_eq!(marked(&mut app), ["c", "new file mode 100644", "one"]);
}

#[test]
fn the_review_takes_its_place_and_no_key_decides_by_accident() {
    let lines = numbered("line", 3);
    let review = {
        let app = reviewing();
        app.reviews.values().next().unwrap().review.clone()
    };
    for key in ['a', 'r', 'c', 'x'] {
        let mut app = looking(&file("a", &lines));
        app.clock = || 10_000;
        press(&mut app, 'c');
        assert_eq!(app.confirming, Some(Confirm::Cancel(ID)));
        let assignment = assignment(1, AssignmentState::InReview);
        event(&mut app, Event::AssignmentChanged { assignment });
        assert_eq!((app.view(), &app.confirming), (View::Review, &None));
        let mut review = review.clone();
        review.assignment = ID;
        respond(&mut app, 9, Reply::Review(Box::new(review)));
        press(&mut app, ']');
        for key in ['y', key, 'y'] {
            assert_eq!(press(&mut app, key), []);
            assert!(app.confirming.is_none() && app.form.is_none(), "{key}");
        }
        app.clock = || 12_000;
        press(&mut app, key);
        assert!(app.confirming.is_some() || app.form.is_some(), "{key}");
    }
}

#[test]
fn moving_and_clicking_never_comments() {
    let mut app = looking(&(file("a", &numbered("a", 3)) + &file("b", &numbered("b", 3))));
    press(&mut app, ']');
    assert_eq!(diff(&mut app).cursor, 6);
    press(&mut app, '[');
    assert_eq!(diff(&mut app).cursor, 0);
    let at = line(&app, "a 2.") as u16;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    for _ in 0..2 {
        for kind in [MouseEventKind::Down, MouseEventKind::Up] {
            let kind = kind(MouseButton::Left);
            let (column, row) = (45, at);
            let modifiers = KeyModifiers::NONE;
            let mouse = MouseEvent {
                kind,
                column,
                row,
                modifiers,
            };
            app.update(crate::app::Message::Mouse(mouse));
        }
        assert_eq!(diff(&mut app).cursor, 4);
        assert!(app.form.is_none());
    }
}
