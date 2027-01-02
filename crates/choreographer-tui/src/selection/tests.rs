use super::*;
use crate::app::tests::{activity, event, opened, press, reviewing, says, working};
use crate::app::{Action, App, Message};
use crate::clipboard::LIMIT;
use crate::panes::Pane;
use crate::theme;
use crate::view::tests::{at, cells, sized, texts};
use choreographer_core::activity::{Call, CallState, ChangeKind, DiffLine, FileChange, What};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::Speaker;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};

const SIZE: (u16, u16) = (120, 40);
const DOWN: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const DRAG: MouseEventKind = MouseEventKind::Drag(MouseButton::Left);
const UP: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

fn chat(text: &str) -> App {
    let mut app = opened(ProjectState::Active, &[]);
    says(&mut app, 1, Speaker::Planner, text);
    app
}

/// The first cell of a text on the screen.
fn find(app: &App, size: (u16, u16), text: &str) -> (u16, u16) {
    let rows = cells(app, size.0, size.1);
    let found = rows.iter().enumerate().find_map(|(row, cells)| {
        let found = (0..cells.len()).find(|start| {
            let (mut rest, mut before) = (text, "");
            for cell in &cells[*start..] {
                match rest.strip_prefix(cell.symbol()) {
                    Some(after) => rest = after,
                    // The second half of a wide character.
                    None if Span::raw(before).width() == 2 => {}
                    None => break,
                }
                before = cell.symbol();
                if rest.is_empty() {
                    return true;
                }
            }
            false
        });
        Some((found? as u16, row as u16))
    });
    found.unwrap_or_else(|| panic!("{text} is missing in\n{:#?}", texts(&rows)))
}

/// Does something with the mouse, and draws what comes of it.
fn act(app: &mut App, size: (u16, u16), kind: MouseEventKind, place: (u16, u16)) -> Vec<Action> {
    let actions = app.update(at(place, kind));
    sized(app, size.0, size.1);
    actions
}

/// Selects from the first cell of a text up to the first cell of another one.
fn select(app: &mut App, size: (u16, u16), from: &str, to: &str) -> Vec<Action> {
    let (from, to) = (find(app, size, from), find(app, size, to));
    let mut actions = act(app, size, DOWN, from);
    actions.extend(act(app, size, DRAG, to));
    assert_eq!(actions, [], "nothing happens before the button is released");
    act(app, size, UP, to)
}

fn copied(text: &str) -> Vec<Action> {
    vec![Action::Copy(text.into())]
}

/// What looks selected, row by row.
fn selected(app: &App, size: (u16, u16)) -> Vec<String> {
    let rows = cells(app, size.0, size.1).into_iter().map(|row| {
        let cells = row.iter().filter(|cell| cell.bg == theme::SELECTION);
        cells.map(|cell| cell.symbol()).collect::<String>()
    });
    rows.filter(|row| !row.is_empty()).collect()
}

fn clicks(app: &mut App, size: (u16, u16), text: &str, count: usize) -> Vec<Action> {
    let place = find(app, size, text);
    let mut actions = Vec::new();
    for _ in 0..count {
        actions = act(app, size, DOWN, place);
        assert_eq!(actions, []);
        actions.extend(act(app, size, UP, place));
    }
    actions
}

#[test]
fn a_selection_is_copied_when_the_button_is_released() {
    let mut app = chat("First line\nsecond line");
    assert_eq!(
        select(&mut app, SIZE, "irst", "cond"),
        copied("irst line\nsec")
    );
    assert_eq!(selected(&app, SIZE), ["irst line", "sec"]);
    assert!(sized(&app, 120, 40).contains("Sent 2 lines to the clipboard"));
    // Backwards.
    assert_eq!(
        select(&mut app, SIZE, "cond", "irst"),
        copied("irst line\nsec")
    );
    // The key only removes it.
    let focus = app.panes.focused();
    app.update(Message::Key(KeyCode::Esc.into()));
    assert_eq!(
        (selected(&app, SIZE).len(), app.panes.focused()),
        (0, focus)
    );

    select(&mut app, SIZE, "irst", "cond");
    let place = find(&app, SIZE, "irst");
    assert_eq!(act(&mut app, SIZE, DOWN, place), []);
    assert_eq!(selected(&app, SIZE), [""; 0]);
    assert_eq!(act(&mut app, SIZE, UP, place), []);
    assert_eq!(app.copied, None);
}

#[test]
fn a_click_copies_nothing_and_neither_does_a_drag_that_goes_back() {
    let mut app = chat("Some text");
    assert_eq!(clicks(&mut app, SIZE, "ome", 1), []);
    let (from, to) = (find(&app, SIZE, "text"), find(&app, SIZE, "ome"));
    for (kind, place) in [(DOWN, from), (DRAG, to), (DRAG, from), (UP, from)] {
        assert_eq!(act(&mut app, SIZE, kind, place), []);
    }
    assert_eq!(selected(&app, SIZE), [""; 0]);
    // Only space.
    let end = (from.0 + 20, from.1);
    for (kind, place) in [(DOWN, end), (DRAG, (end.0 + 3, end.1)), (UP, end)] {
        assert_eq!(act(&mut app, SIZE, kind, place), []);
    }
}

#[test]
fn what_is_only_there_because_of_the_width_is_not_copied() {
    let words = "alpha beta gamma delta ".repeat(8);
    let path = "/a/very/long/path".repeat(6);
    let code = "0123456789".repeat(8);
    let text = format!(
        "Alpha\n\n- {}\n  - nested\n\n> quoted\n\n{path}\n\n```\n{code}\n\n    in\n```\n\nOmega",
        words.trim()
    );
    let expected = format!(
        "Alpha\n\n\u{2022} {}\n  \u{2022} nested\n\nquoted\n\n{path}\n\n{code}\n\n    in\n\nOm",
        words.trim()
    );
    for size in [(120, 60), (200, 60), (80, 60), (45, 60)] {
        let mut app = chat(&text);
        press(&mut app, '3');
        assert_eq!(
            select(&mut app, size, "Alpha", "mega"),
            copied(&expected),
            "{size:?}"
        );
        assert!(!selected(&app, size).concat().contains("Copy"));
    }
}

#[test]
fn a_table_is_copied_as_it_is_shown() {
    let mut app = chat("|Name|Value|\n|:-|-:|\n|日本|1|\n|b|22|\n\nEnd");
    assert_eq!(
        select(&mut app, SIZE, "Name", "End"),
        copied("Name │ Value\n─────┼──────\n日本 │     1\nb    │    22\n\nE")
    );
}

#[test]
fn a_wide_character_is_selected_from_both_of_its_cells() {
    let mut app = chat("a日本b");
    let (x, y) = find(&app, SIZE, "a日本");
    for (from, to, expected) in [(1, 3, "日本"), (2, 4, "日本"), (0, 2, "a日"), (3, 5, "本b")]
    {
        act(&mut app, SIZE, DOWN, (x + from, y));
        act(&mut app, SIZE, DRAG, (x + to, y));
        assert_eq!(act(&mut app, SIZE, UP, (x + to, y)), copied(expected));
    }
}

#[test]
fn a_selection_can_contain_several_messages() {
    let mut app = chat("From the machine");
    says(&mut app, 2, Speaker::User, "From me");
    says(&mut app, 3, Speaker::Event, "Something happened");
    assert_eq!(
        select(&mut app, SIZE, "machine", "happened"),
        copied("machine\n\nFrom me\n\nSomething h")
    );
}

#[test]
fn a_second_click_selects_a_word_and_a_third_one_the_line() {
    let line = "Run `cargo build --release --target=x86_64`, see (src/a-b.rs:12) or \
                https://a.example/x_(y)?b=c,d. Now!";
    for (click, expected) in [
        ("rgo", "cargo"),
        ("lease", "--release"),
        ("get=", "--target=x86_64"),
        ("a-b", "src/a-b.rs:12"),
        ("ample", "https://a.example/x_(y)?b=c,d"),
        ("ow!", "Now"),
        ("!", "Now!"),
        ("(src", "("),
    ] {
        // The rest of a word can be on the next line.
        for size in [SIZE, (200, 60), (50, 40)] {
            let mut app = chat(&line.replace("https", "the address https"));
            press(&mut app, '3');
            // The first click on an address opens it.
            if click == "ample" {
                continue;
            }
            assert_eq!(clicks(&mut app, size, click, 2), copied(expected));
        }
    }
    let mut app = chat(&format!("Before\n{line}\nafter"));
    let shown = line.replace('`', "");
    assert_eq!(clicks(&mut app, SIZE, "rgo", 3), copied(&shown));
    assert!(selected(&app, SIZE).len() > 1, "it wraps");
    assert_eq!(clicks(&mut app, SIZE, "fter", 2), copied("after"));
    let text = "see https://a.example/x_(y)?b=c,d. Now";
    assert_eq!(
        word(text, 10..11).map(|word| &text[word]),
        Some("https://a.example/x_(y)?b=c,d")
    );
}

#[test]
fn only_a_fast_second_click_selects_a_word() {
    for (pause, expected) in [(AGAIN / 2, "text"), (AGAIN, "")] {
        let mut app = chat("Some text");
        let place = find(&app, SIZE, "text");
        let selecting = app.selecting.get_mut();
        selecting.again = Selecting::default().again;
        let now = Instant::now();
        selecting.press(place.into(), now);
        assert_eq!(selecting.release(place.into()), Released::Click);
        selecting.press(place.into(), now + pause);
        let released = selecting.release(place.into());
        let text = match &released {
            Released::Text(text) => text,
            Released::Click => "",
        };
        assert_eq!(text, expected, "after {pause:?}");
    }
}

#[test]
fn a_word_grows_by_words() {
    let mut app = chat("one two-three four five");
    clicks(&mut app, SIZE, "wo-", 1);
    let (from, to) = (find(&app, SIZE, "wo-"), find(&app, SIZE, "ur"));
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, to);
    assert_eq!(act(&mut app, SIZE, UP, to), copied("two-three four"));
}

#[test]
fn a_diff_is_copied_without_numbers_and_signs() {
    let mut app = reviewing();
    press(&mut app, '2');
    let cursor = |app: &App| app.reviewing().unwrap().cursor;
    let before = cursor(&app);
    let actions = select(&mut app, SIZE, "same", "end");
    assert_eq!(actions, copied("same\n-- old comment\n-- new comment\ne"));
    assert_eq!(cursor(&app), before, "a drag moves no cursor");
    assert!(app.form.is_none());

    // A click moves it when the button is released, and a second one comments.
    let place = find(&app, SIZE, "same");
    act(&mut app, SIZE, DOWN, place);
    assert_eq!(cursor(&app), before);
    act(&mut app, SIZE, UP, place);
    assert_ne!(cursor(&app), before);
    app.selecting.get_mut().forget_clicks();
    clicks(&mut app, SIZE, "same", 1);
    assert!(app.form.is_some());

    // A fast one selects.
    let mut app = reviewing();
    assert_eq!(clicks(&mut app, SIZE, "comment", 2), copied("comment"));
    assert!(app.form.is_none());
}

#[test]
fn a_long_line_of_a_diff_is_one_line() {
    let long = "word ".repeat(60) + "end-of-it";
    let mut app = reviewing();
    let mut review = crate::review::tests::review();
    review.diff = review.diff.replace("-- new comment", &long);
    let reviewing = crate::review::Reviewing::new(review, "Done", &[], &[]);
    *app.reviews.values_mut().next().unwrap() = reviewing;
    press(&mut app, '2');
    assert_eq!(clicks(&mut app, SIZE, "word word", 3), copied(&long));
}

#[test]
fn colored_code_is_copied_like_other_code() {
    let words = "größe 12 ".repeat(30);
    let code = format!("let name = \"{words}\"; // end");
    // All cells of the selection look the same, whatever color the code has.
    let is_visible = |app: &App| {
        let cells = cells(app, SIZE.0, SIZE.1).concat();
        let mut selected = cells.iter().filter(|cell| cell.bg == theme::SELECTION);
        selected.all(|cell| cell.fg == theme::INVERSE)
    };
    let has_color = |app: &App| {
        let color = theme::syntax(choreographer_syntax::Kind::Keyword);
        let cells = cells(app, SIZE.0, SIZE.1).concat();
        cells.iter().any(|cell| cell.fg == color)
    };

    let mut app = reviewing();
    let mut review = crate::review::tests::review();
    review.diff =
        format!("diff --git a/src/a.rs b/src/a.rs\n@@ -4 +4 @@\n-let name = \"\"; // end\n+{code}");
    let reviewing = crate::review::Reviewing::new(review, "Done", &[], &[]);
    *app.reviews.values_mut().next().unwrap() = reviewing;
    press(&mut app, '2');
    assert!(has_color(&app));
    assert_eq!(clicks(&mut app, SIZE, "12 größe", 3), copied(&code));
    assert!(selected(&app, SIZE).len() > 1 && is_visible(&app));

    let mut app = chat(&format!("```rust\n{code}\n\tif a {{}}\n```"));
    assert!(has_color(&app));
    assert_eq!(clicks(&mut app, SIZE, "12 größe", 3), copied(&code));
    assert!(selected(&app, SIZE).len() > 1 && is_visible(&app));
    let all = format!("{code}\n\tif a {{}}");
    assert_eq!(clicks(&mut app, SIZE, "Copy", 1), copied(&all));
}

#[test]
fn the_output_and_the_log_can_be_copied() {
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    app.output.show(["> Bash: ls", "Some *text*", "last"]);
    assert_eq!(
        select(&mut app, SIZE, "Bash", "last"),
        copied("Bash ls\n\nSome text\n\nl")
    );
    let mut app = opened(ProjectState::Active, &[]);
    assert_eq!(clicks(&mut app, SIZE, "Added", 2), copied("Added"));
}

/// Finished work whose output has these calls.
fn output(calls: Vec<Call>) -> App {
    let done = crate::app::tests::assignment(1, AssignmentState::Done);
    let mut app = working(vec![done]);
    let calls = calls.into_iter().map(|call| What::Call(Box::new(call)));
    let entries = (0..).zip(calls);
    let entries = entries.map(|(number, call)| crate::output::tests::entry(number, call));
    app.output.set(entries.collect(), None);
    app
}

fn worked(name: &str, target: &str) -> Call {
    let mut call = Call::new(name, target);
    call.state = CallState::Worked;
    call
}

#[test]
fn the_time_of_a_step_is_not_copied() {
    let command = "cargo test ".repeat(30) + "--release";
    let mut app = output(vec![worked("Bash", &command), worked("Read", "a")]);
    let mut entry = app.output.log().entries()[0].clone();
    entry.took = Some(134_000);
    app.output.add(entry, 0);
    press(&mut app, 'e');
    assert!(sized(&app, SIZE.0, SIZE.1).contains(" 2m 14s"));
    let expected = format!("Bash {command}\n");
    let actions = select(&mut app, SIZE, "Bash", "Read");
    let [Action::Copy(text)] = &actions[..] else {
        panic!("{actions:?}");
    };
    assert!(text.starts_with(&expected), "{text}");
}

#[test]
fn the_blocks_of_an_output_are_copied_as_text() {
    let command = "cargo test ".repeat(30) + "--release";
    let result = "word ".repeat(40) + "end-of-it";
    let mut bash = worked("Bash", &command);
    bash.output.start = vec!["first".into(), result.clone(), "third".into()];
    let mut app = output(vec![bash.clone()]);
    press(&mut app, 'e');
    // Without the mark, the sign for the result, and the breaks of the pane.
    let expected = format!("Bash {command}\nfirst\n{result}\nt");
    assert_eq!(select(&mut app, SIZE, "Bash", "third"), copied(&expected));
    assert_eq!(clicks(&mut app, SIZE, "word word", 3), copied(&result));
    // Where the command has no room next to the name.
    assert_eq!(clicks(&mut app, (30, 40), "word", 3), copied(&result));
    let name = "a_tool_with_a_really_long_name";
    let mut app = output(vec![worked(name, "x-1")]);
    press(&mut app, '2');
    let actions = select(&mut app, (44, 30), "a_tool", "x-1");
    assert_eq!(actions, copied(&format!("{name} x")));

    // A diff without its numbers and signs, and a long line of it is one line.
    let mut edit = worked("Edit", "src/a.rs");
    edit.changes = vec![FileChange {
        path: "src/a.rs".into(),
        kind: ChangeKind::Changed,
        added: 2,
        removed: 1,
        lines: vec![
            DiffLine::Removed(Some(9), "old".into()),
            DiffLine::Added(Some(9), result.clone()),
            DiffLine::Gap,
            DiffLine::Added(Some(20), "    far".into()),
        ],
    }];
    let mut app = output(vec![edit]);
    let expected = format!("old\n{result}\n    f");
    assert_eq!(select(&mut app, SIZE, "old", "far"), copied(&expected));
}

#[test]
fn a_drag_over_a_title_does_not_open_the_block() {
    let mut bash = worked("Bash", "cargo test");
    bash.output.start = (1..=40).map(|line| format!("line {line}.")).collect();
    let mut app = output(vec![bash.clone(), bash]);
    let is_open = |app: &App| sized(app, SIZE.0, SIZE.1).contains("line 20.");
    assert_eq!(select(&mut app, SIZE, "cargo", "test"), copied("cargo t"));
    assert!(!is_open(&app));
    // The button is no text.
    let actions = select(&mut app, SIZE, "line 4.", "+ 36 lines");
    assert_eq!(actions, copied("line 4."));
    assert!(!is_open(&app));
    // It reacts when the mouse button is released, and two clicks are no selected word.
    let place = find(&app, SIZE, "cargo");
    act(&mut app, SIZE, DOWN, place);
    assert!(!is_open(&app));
    assert_eq!(act(&mut app, SIZE, UP, place), []);
    assert!(is_open(&app));
    assert_eq!(clicks(&mut app, SIZE, "cargo", 1), []);
    assert!(!is_open(&app));
}

#[test]
fn a_long_output_moves_too() {
    let mut calls = Vec::new();
    for block in 1..=20 {
        let mut bash = worked("Bash", &format!("block {block}."));
        bash.output.start = (1..=20).map(|line| format!("line {line}.")).collect();
        calls.push(bash);
    }
    let mut app = output(calls);
    press(&mut app, 'e');
    let mut now = Instant::now();
    let from = find(&app, SIZE, "line 20.");
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, (from.0, 0));
    wait(&mut app, &mut now, 400);
    let actions = act(&mut app, SIZE, UP, (from.0, 0));
    let Some(Action::Copy(text)) = actions.first() else {
        panic!("{actions:?}");
    };
    // It is complete, although only a part was ever visible at once.
    assert!(text.starts_with("Bash block 1.\nline 1.\n"), "{text}");
    for block in 2..=19 {
        let start = format!("line 20.\n\nBash block {block}.\nline 1.\nline 2.");
        assert!(text.contains(&start), "{block} in {text}");
    }
    assert!(!text.contains("show less"), "{text}");
}

/// Lets the time pass in which the text moves.
fn wait(app: &mut App, now: &mut Instant, steps: usize) {
    for _ in 0..steps {
        app.scroll_selection(*now);
        sized(app, SIZE.0, SIZE.1);
        *now += app.idle(*now).unwrap_or_default();
    }
}

#[test]
fn the_text_moves_while_the_mouse_is_beyond_its_edge() {
    let mut app = opened(ProjectState::Active, &[]);
    for id in 1..=60 {
        says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
    }
    let mut now = Instant::now();
    let from = find(&app, SIZE, "Message 58.");
    act(&mut app, SIZE, DOWN, from);
    assert_eq!(app.idle(now), None);
    act(&mut app, SIZE, DRAG, (from.0, 0));
    assert!(app.idle(now).is_some());
    // At once only one step.
    app.scroll_selection(now);
    app.scroll_selection(now);
    wait(&mut app, &mut now, 100);
    assert!(sized(&app, SIZE.0, SIZE.1).contains("Message 1."));
    let actions = act(&mut app, SIZE, UP, (from.0, 0));
    let Some(Action::Copy(text)) = actions.first() else {
        panic!("{actions:?}");
    };
    assert!(text.starts_with("Message 1.\n\nMessage 2."), "{text}");
    assert!(text.ends_with("Message 57.\n\nM"), "{text}");
    assert_eq!(app.idle(now), None);

    // And back down.
    let from = find(&app, SIZE, "Message 2.");
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, (from.0, SIZE.1 - 1));
    wait(&mut app, &mut now, 100);
    let actions = act(&mut app, SIZE, UP, (from.0 + 20, SIZE.1 - 1));
    let Some(Action::Copy(text)) = actions.first() else {
        panic!("{actions:?}");
    };
    assert!(
        text.starts_with("Message 2.") && text.ends_with("Message 60."),
        "{text}"
    );
}

#[test]
fn a_review_moves_too() {
    let mut app = reviewing();
    let mut review = crate::review::tests::review();
    let lines: String = (1..=300).map(|line| format!("+line {line}.\n")).collect();
    review.diff = format!("diff --git a/a b/a\n@@ -0,0 +1,300 @@\n{lines}");
    *app.reviews.values_mut().next().unwrap() =
        crate::review::Reviewing::new(review, "Done", &[], &[]);
    press(&mut app, '2');
    let mut now = Instant::now();
    let from = find(&app, SIZE, "line 3.");
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, (from.0, SIZE.1 - 1));
    wait(&mut app, &mut now, 300);
    act(&mut app, SIZE, DRAG, (from.0 + 30, SIZE.1 - 1));
    let actions = act(&mut app, SIZE, UP, (from.0 + 30, SIZE.1 - 1));
    let expected: Vec<_> = (3..=300).map(|line| format!("line {line}.")).collect();
    assert_eq!(actions, copied(&expected.join("\n")));
}

#[test]
fn a_selection_belongs_to_the_text() {
    let mut app = opened(ProjectState::Active, &[]);
    for id in 1..=30 {
        says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
    }
    let (from, to) = (find(&app, SIZE, "Message 28."), find(&app, SIZE, "ge 29."));
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, to);
    let before = selected(&app, SIZE);
    // The text stays under the mouse as long as the button is pressed.
    says(&mut app, 31, Speaker::Planner, "New\n\ntext");
    assert_eq!(selected(&app, SIZE), before);
    assert_eq!(find(&app, SIZE, "Message 28."), from);
    let expected = copied("Message 28.\n\nMessag");
    assert_eq!(act(&mut app, SIZE, UP, to), expected);
    // Then the newest text is visible again.
    assert!(sized(&app, SIZE.0, SIZE.1).contains("text "));
    assert_ne!(find(&app, SIZE, "Message 28."), from);
    assert_eq!(selected(&app, SIZE), before);
    app.chat.follow.move_by(-3);
    assert_eq!(selected(&app, SIZE), before);
    // It ends when the lines break in other places.
    assert_eq!(selected(&app, (200, 60)), [""; 0]);
    assert_eq!(selected(&app, SIZE), [""; 0]);

    // The same for an output.
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    app.output.show((0..60).map(|line| format!("Line {line}.")));
    let (from, to) = (find(&app, SIZE, "Line 50."), find(&app, SIZE, "ne 52."));
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, to);
    event(&mut app, activity(1, "Newer."));
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(
        act(&mut app, SIZE, UP, to),
        copied("Line 50.\n\nLine 51.\n\nLin")
    );
    assert!(sized(&app, SIZE.0, SIZE.1).contains("Newer."));
    // Other content has no selection.
    app.selection = None;
    app.update(Message::Key(KeyCode::Null.into()));
    assert_eq!(selected(&app, SIZE), [""; 0]);
}

#[test]
fn a_selection_stays_in_its_pane() {
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Running,
    )]);
    app.output.show(["Some output"]);
    says(&mut app, 1, Speaker::Planner, "Some message");
    let (from, to) = (find(&app, SIZE, "output"), find(&app, SIZE, "message"));
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, to);
    let actions = act(&mut app, SIZE, UP, to);
    assert!(matches!(&actions[..], [Action::Copy(text)] if !text.contains("message")));
}

#[test]
fn a_drag_that_starts_on_something_else_does_not_trigger_it() {
    // A link.
    let mut app = chat("See https://a.example/x quickly\n\n```\none\n\ttwo\n```\nend");
    let actions = select(&mut app, SIZE, "https", "uickly");
    assert_eq!(actions, copied("https://a.example/x qu"));
    assert!(app.confirming.is_none());
    // The button for code is no text.
    assert_eq!(select(&mut app, SIZE, "Copy ", "ne "), copied("on"));
    // A button and a task do nothing either.
    let mut app = crate::app::tests::planned_work(&[AssignmentState::Running; 2]);
    press(&mut app, 'j');
    let before = (app.view(), app.selection);
    for text in ["Changes so far", "2 Running"] {
        let from = find(&app, SIZE, text);
        let to = find(&app, SIZE, "appears here");
        for (kind, place) in [(DOWN, from), (DRAG, to), (UP, to)] {
            assert_eq!(act(&mut app, SIZE, kind, place), []);
        }
        assert_eq!((app.view(), app.selection), before);
        assert_eq!(selected(&app, SIZE), [""; 0]);
    }
    clicks(&mut app, SIZE, "2 Running", 1);
    assert_ne!(app.selection, before.1);
    // A border.
    let border = (81, 20);
    sized(&app, SIZE.0, SIZE.1);
    act(&mut app, SIZE, DOWN, border);
    assert_eq!(app.panes.grabbed(), Some(Pane::Planner));
    act(&mut app, SIZE, DRAG, (70, 20));
    assert_eq!(act(&mut app, SIZE, UP, (70, 20)), []);
    assert_eq!(selected(&app, SIZE), [""; 0]);
}

#[test]
fn the_text_box_stays_open_while_something_is_copied() {
    let mut app = chat("Take these\n\n```\nand this\n```");
    press(&mut app, 'm');
    app.update(Message::Paste("My text".into()));
    assert_eq!(select(&mut app, SIZE, "these", "ese"), copied("the"));
    assert_eq!(clicks(&mut app, SIZE, "Copy  ", 1), copied("and this"));
    assert_eq!(app.form.as_ref().unwrap().text(), "My text");
    clicks(&mut app, SIZE, "these", 1);
    assert!(app.form.is_none(), "a click leaves it as before");
}

#[test]
fn a_text_box_copies_with_the_usual_key() {
    let mut app = chat("Text");
    press(&mut app, 'm');
    app.update(Message::Paste("one\ntwo 日本 three".into()));
    let quit = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    let (from, to) = (find(&app, SIZE, "ne "), find(&app, SIZE, "本"));
    act(&mut app, SIZE, DOWN, from);
    act(&mut app, SIZE, DRAG, to);
    assert_eq!(act(&mut app, SIZE, UP, to), [], "only the key copies here");
    assert_eq!(app.update(Message::Key(quit)), copied("ne\ntwo 日"));
    app.update(Message::Key(KeyCode::Right.into()));
    assert_eq!(app.update(Message::Key(quit)), [Action::Quit]);
}

#[test]
fn the_button_copies_all_code_at_every_size() {
    let code: String = (1..=30)
        .map(|n| format!("\tstep {n} {}\n", "x".repeat(60)))
        .collect();
    let code = format!("{code}\nlast 日本");
    for size in [SIZE, (200, 60), (80, 24), (40, 24), (24, 14)] {
        let mut app = chat(&format!("Run\n\n```sh\n{code}\n```\nend"));
        press(&mut app, '3');
        // The button is above the code, and the rest is out of view.
        sized(&app, size.0, size.1);
        app.chat.follow.move_by(-1000);
        let actions = clicks(&mut app, size, "Copy", 1);
        assert_eq!(actions, copied(&code), "{size:?}");
        assert!(sized(&app, size.0, size.1).contains("Sent 32 lines"));
    }
    // Everywhere, also in a single line.
    let mut app = working(vec![crate::app::tests::assignment(
        1,
        AssignmentState::Done,
    )]);
    app.assignments[0].summary = Some("Do\n```\nls\n```".into());
    assert_eq!(clicks(&mut app, SIZE, "Copy", 1), copied("ls"));
}

#[test]
fn a_key_copies_the_newest_code() {
    let mut app = chat("```\nold\n```");
    says(
        &mut app,
        2,
        Speaker::Planner,
        "```\nfirst\n```\n```\n\tnew\n```",
    );
    says(&mut app, 3, Speaker::User, "Thanks");
    assert_eq!(press(&mut app, 'C'), copied("\tnew"));
    let mut app = chat("nothing");
    assert_eq!(press(&mut app, 'C'), []);
    assert!(app.notice.is_some());
}

#[test]
fn too_much_text_is_not_copied_and_the_user_hears_it() {
    let copy = |length: usize| {
        let mut app = chat(&format!("```\n{}\n```", "x".repeat(length)));
        let actions = press(&mut app, 'C');
        (actions.len(), app.notice)
    };
    assert_eq!(copy(LIMIT), (1, None));
    let (count, notice) = copy(LIMIT + 1);
    assert_eq!(count, 0);
    assert!(notice.unwrap().contains("the limit is 100 KB"));
}

#[test]
fn a_question_that_opens_ends_nothing_by_accident() {
    let mut app = chat("Some text");
    let place = find(&app, SIZE, "text");
    act(&mut app, SIZE, DOWN, place);
    press(&mut app, 'S');
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(act(&mut app, SIZE, UP, place), []);
    assert!(app.confirming.is_some());
}
