use super::*;
use crate::app::tests::{NOW, assignment, event, press, working};
use crate::app::{Action, Message};
use crate::output::tests::{did, entry};
use crate::view::tests::{cells, click, sized, texts as rows_of};
use choreographer_core::activity::Step;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::protocol::Event;
use ratatui::buffer::Cell;
use ratatui::crossterm::event::KeyCode;

fn lines(from: usize, to: usize) -> Output {
    Output {
        start: (from..=to).map(|line| format!("line {line}")).collect(),
        ..Output::default()
    }
}

fn call(name: &str, target: &str, state: CallState) -> Call {
    let mut call = Call::new(name, target);
    call.state = state;
    call
}

fn change(kind: ChangeKind, lines: Vec<DiffLine>) -> FileChange {
    let count = |is: fn(&DiffLine) -> bool| lines.iter().filter(|line| is(line)).count();
    FileChange {
        path: "/work/demo/src/a.rs".into(),
        kind,
        added: count(|line| matches!(line, DiffLine::Added(..))),
        removed: count(|line| matches!(line, DiffLine::Removed(..))),
        lines,
    }
}

fn app_with(entries: impl IntoIterator<Item = What>, state: AssignmentState) -> App {
    let mut app = working(vec![assignment(1, state)]);
    let entries = (0..).zip(entries);
    let entries = entries.map(|(number, what)| entry(number, what));
    app.output.set(entries.collect(), None);
    app
}

/// Finished work with these calls.
fn calls<const N: usize>(calls: [Call; N]) -> App {
    let calls = calls.map(|call| What::Call(Box::new(call)));
    app_with(calls, AssignmentState::Done)
}

fn long() -> Call {
    let mut call = call("Bash", "cargo test", CallState::Worked);
    call.output = lines(1, 40);
    call
}

fn check(app: &App, texts: &[&str]) {
    let shown = sized(app, 120, 40);
    for text in texts {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}

#[test]
fn a_call_has_its_state_and_the_start_of_its_result() {
    let app = calls([long()]);
    check(
        &app,
        &["● Bash cargo test", "⎿ line 1 ", "line 4 ", " + 36 lines "],
    );
    assert!(!sized(&app, 120, 40).contains("line 5 "));
    for (state, mark, color) in [
        (CallState::Running, "●", theme::WORKING),
        (CallState::Worked, "●", theme::DONE),
        (CallState::Failed, "✗", theme::FAILED),
        (CallState::Unfinished, "○", theme::WARNING),
    ] {
        let app = calls([call("Bash", "ls", state)]);
        let rows = cells(&app, 120, 40);
        let index = rows_of(&rows)
            .iter()
            .position(|row| row.contains("Bash ls"));
        let row = &rows[index.unwrap()];
        let name = row.iter().rposition(|cell| cell.symbol() == "B").unwrap();
        let mark_cell = &row[name - 2];
        assert_eq!((mark_cell.symbol(), mark_cell.fg), (mark, color));
        assert!(row[name].modifier.contains(ratatui::style::Modifier::BOLD));
    }
    let open = calls([call("Bash", "ls", CallState::Unfinished)]);
    check(&open, &["Not finished, because the run ended first"]);
}

#[test]
fn a_failure_shows_how_it_starts_and_ends() {
    let mut failing = call("Bash", "cargo test", CallState::Failed);
    failing.output = lines(1, 40);
    let app = calls([failing]);
    check(
        &app,
        &["✗ Bash", "line 2 ", " + 32 lines ", "line 35 ", "line 40 "],
    );
    let rows = cells(&app, 120, 40);
    let index = rows_of(&rows)
        .iter()
        .position(|row| row.contains("line 40"));
    let mut row = rows[index.unwrap()].iter();
    assert_eq!(row.rfind(|c| c.symbol() == "4").unwrap().fg, theme::FAILED);
}

#[test]
fn an_edit_is_a_diff_with_the_reported_numbers() {
    let diff = vec![
        DiffLine::Same(Some(98), "same".into()),
        DiffLine::Removed(Some(99), "old".into()),
        DiffLine::Added(Some(99), "new".into()),
        DiffLine::Gap,
        DiffLine::Added(Some(140), "far".into()),
    ];
    let mut edit = call("Edit", "/work/demo/src/a.rs", CallState::Worked);
    edit.changes = vec![change(ChangeKind::Changed, diff)];
    let app = calls([edit.clone()]);
    check(
        &app,
        &[
            "● Edit src/a.rs",
            "Added 2 lines, removed 1 line",
            " 98   same",
            " 99 - old",
            " 99 + new",
            "⋮",
            "140 + far",
        ],
    );
    let rows = cells(&app, 120, 40);
    for (text, color) in [("+ new", theme::ADDED_LINE), ("- old", theme::REMOVED_LINE)] {
        let index = rows_of(&rows).iter().position(|row| row.contains(text));
        let filled = rows[index.unwrap()].iter().filter(|cell| cell.bg == color);
        assert!(filled.count() > 40, "{text} is colored up to the end");
    }
    // Nobody reported numbers, so there are none.
    edit.changes = vec![change(
        ChangeKind::Added,
        vec![DiffLine::Added(None, "first".into())],
    )];
    let app = calls([edit.clone()]);
    check(&app, &["New file with 1 line", "    + first"]);
    // Codex only reports the kind.
    edit.target = "src/a.rs, src/b.rs".into();
    edit.changes = vec![change(ChangeKind::Deleted, Vec::new())];
    check(&calls([edit]), &["src/a.rs: Deleted"]);
}

#[test]
fn a_closed_command_names_all_files_and_shows_the_end_of_its_output() {
    let file = |name: &str, count: u32| {
        let lines = (1..=count).map(|line| DiffLine::Added(Some(line), format!("{name} {line}")));
        let mut change = change(ChangeKind::Changed, lines.collect());
        change.path = format!("/work/demo/{name}");
        change
    };
    for state in [CallState::Worked, CallState::Failed] {
        let mut command = call("Bash", "./generate", state);
        command.output = lines(1, 40);
        command.changes = vec![file("a.rs", 30), file("b.rs", 1), file("c.rs", 3)];
        command.maybe_others = true;
        let mut app = calls([command]);
        check(
            &app,
            &[
                "Another command may have changed these files",
                "a.rs: Added 30 lines",
                "b.rs: Added 1 line",
                "c.rs: Added 3 lines",
                "line 37 ",
                "line 40 ",
            ],
        );
        assert!(!sized(&app, 120, 40).contains("+ a.rs 1 "));
        press(&mut app, 'e');
        let shown = sized(&app, 120, 120);
        let place = |text: &str| {
            shown
                .find(text)
                .unwrap_or_else(|| panic!("{text}: {shown}"))
        };
        assert!(place("+ a.rs 30") < place("b.rs: Added 1"));
        assert!(place("+ c.rs 3") < place("line 1 "));
        place("show less");
    }
    // The diff of a single file is visible at once.
    let mut command = call("Bash", "./generate", CallState::Worked);
    command.output = lines(1, 40);
    command.changes = vec![file("a.rs", 30)];
    check(
        &calls([command]),
        &["a.rs: Added 30 lines", "+ a.rs 15 ", "line 40 "],
    );
}

#[test]
fn steps_are_a_checklist() {
    let steps = [StepState::Done, StepState::Current, StepState::Open];
    let mut report = call("report_progress", "", CallState::Worked);
    report.steps = steps
        .into_iter()
        .zip(["Look", "Write", "Test"])
        .map(|(state, text)| Step {
            text: text.into(),
            state,
        })
        .collect();
    report.output.start.push("I looked.".into());
    check(
        &calls([report]),
        &[
            "● Progress 1 of 3 done",
            "✓ Look",
            "▸ Write",
            "○ Test",
            "I looked.",
        ],
    );
}

#[test]
fn reading_and_searching_need_one_line() {
    let mut read = call("Read", "/work/demo/src/a.rs", CallState::Worked);
    read.summary = Some("Read 120 lines".into());
    let mut search = call("Grep", "fn x", CallState::Worked);
    search.summary = Some("Found 3 lines".into());
    search.output = lines(1, 3);
    let mut app = calls([read, search]);
    let shown = sized(&app, 120, 40);
    let rows: Vec<_> = shown.lines().collect();
    let first = rows
        .iter()
        .position(|row| row.contains("Read 120 lines src/a.rs"));
    let next = rows[first.unwrap() + 1];
    assert!(next.contains("Found 3 lines fn x  + show"), "{shown}");
    click(&mut app, " + show ");
    check(&app, &["line 3", "show less"]);
}

#[test]
fn a_subagent_is_marked_and_named_where_it_goes_on() {
    let mut app = calls([
        call("Agent", "Look around", CallState::Running),
        call("Read", "a", CallState::Running),
        call("Bash", "own", CallState::Running),
        call("Read", "b", CallState::Running),
    ]);
    let mut entries = app.output.log().entries().to_vec();
    for index in [1, 3] {
        entries[index].subagent = Some(Subagent { call: Some(0) });
    }
    app.output.set(entries, None);
    let shown = sized(&app, 120, 40);
    assert!(
        shown.contains("┊ ● Read a") && shown.contains("┊ ● Read b"),
        "{shown}"
    );
    assert_eq!(shown.matches("Subagent: Look around").count(), 1, "{shown}");
}

#[test]
fn a_click_and_a_key_open_and_close() {
    let mut app = calls([long(), long()]);
    assert_eq!(click(&mut app, " + 36 lines "), [] as [Action; 0]);
    let shown = sized(&app, 120, 60);
    assert!(
        shown.contains("line 20 ") && shown.contains(" + 36 lines "),
        "{shown}"
    );
    click(&mut app, "show less");
    assert!(!sized(&app, 120, 60).contains("line 20 "));
    // The title is a switch, too.
    click(&mut app, "Bash cargo test");
    assert!(sized(&app, 120, 60).contains("line 20 "));

    let count = |app: &App| sized(app, 120, 120).matches("line 20 ").count();
    press(&mut app, 'e');
    assert_eq!(count(&app), 2);
    check(&app, &["e close all output"]);
    press(&mut app, 'e');
    assert_eq!(count(&app), 0);
    check(&app, &["e open all output"]);
}

/// The row of the screen with a text.
fn row(app: &App, text: &str) -> usize {
    let shown = sized(app, 120, 24);
    let row = shown.lines().position(|line| line.contains(text));
    row.unwrap_or_else(|| panic!("{text} is missing in\n{shown}"))
}

#[test]
fn opening_a_block_does_not_move_the_text() {
    let texts = (1..=20).map(|n| did(&format!("Message {n}.")));
    let mut entries: Vec<_> = texts.collect();
    entries.push(What::Call(Box::new(long())));
    entries.push(did("The end."));
    let mut app = app_with(entries, AssignmentState::Done);
    let (message, title) = (row(&app, "Message 20."), row(&app, "Bash cargo test"));
    row(&app, "The end.");
    click_in(&mut app, " + 36 lines ");
    assert_eq!(
        (row(&app, "Message 20."), row(&app, "Bash cargo test")),
        (message, title)
    );
    // New entries do not move it either, because it is not at the end any more.
    let new = Event::Activity {
        assignment: AssignmentId(1),
        entry: Box::new(entry(50, did("Something new."))),
    };
    event(&mut app, new);
    assert_eq!(row(&app, "Bash cargo test"), title);
    press(&mut app, 'e');
    press(&mut app, 'e');
    assert_eq!(row(&app, "Bash cargo test"), title);
}

fn click_in(app: &mut App, text: &str) {
    let shown = sized(app, 120, 24);
    let lines = shown.lines().enumerate();
    let mut found = lines.filter_map(|(row, line)| Some((row, line.find(text)?, line)));
    let (row, at, line) = found.next().expect("the text is visible");
    // The backend puts a quote before each row.
    let column = line[..at].chars().count() as u16;
    crate::view::tests::click_at(app, column, row as u16);
}

#[test]
fn new_output_is_followed_only_at_the_end() {
    let texts = (1..=40).map(|n| did(&format!("Message {n}.")));
    let mut app = app_with(texts, AssignmentState::Running);
    let add = |app: &mut App, number: u32| {
        let entry = Box::new(entry(number, did(&format!("Message {number}!"))));
        let assignment = AssignmentId(1);
        event(app, Event::Activity { assignment, entry });
    };
    row(&app, "Message 40.");
    add(&mut app, 41);
    row(&app, "Message 41!");
    press(&mut app, '2');
    app.update(Message::Key(KeyCode::PageUp.into()));
    let place = row(&app, "Message 30.");
    add(&mut app, 42);
    assert_eq!(row(&app, "Message 30."), place);
}

#[test]
fn the_last_line_says_what_happens_now() {
    let mut app = app_with(
        [What::Call(Box::new(Call::new("Bash", "cargo test")))],
        AssignmentState::Running,
    );
    let mut running = app.output.log().entries()[0].clone();
    running.since = Some(NOW - 72_500);
    app.output.add(running, 0);
    check(&app, &["Running cargo test, 1m 12s"]);
    // The command goes on, but it waits.
    let text = "Waits for its turn to run cargo test";
    let mut wait = entry(1, What::Note { text: text.into() });
    wait.since = Some(NOW - 5000);
    app.output.add(wait.clone(), 0);
    check(&app, &[&format!("{text}, 5s")]);
    wait.end(NOW);
    app.output.add(wait, 0);
    check(&app, &["Running cargo test, 1m 12s"]);
    app.output.clear();
    check(&app, &["There is no output yet"]);

    app.output.add(entry(0, did("Hm")), NOW);
    check(&app, &["Thinking, 0s"]);
    assert!(app.shows_running());
    app.assignments[0] = assignment(1, AssignmentState::Done);
    assert!(!app.shows_running());
    assert!(!sized(&app, 120, 40).contains("Thinking"));
    for (time, text) in [(-5, "0s"), (59_999, "59s"), (3_725_000, "1h 2m")] {
        assert_eq!(duration(time), text);
    }
}

#[test]
fn a_long_command_is_cut_until_it_is_open() {
    let script: Vec<_> = (1..=9).map(|line| format!("echo {line}")).collect();
    let mut app = calls([call("Bash", &script.join("\n"), CallState::Worked)]);
    check(&app, &["Bash echo 1", "echo 2…", " + 7 lines "]);
    press(&mut app, 'e');
    check(&app, &["echo 9", "show less"]);
}

/// Everything at every width: nothing panics, and no row is wider than the pane.
#[test]
fn narrow_widths_work() {
    let mut edit = call("Edit", "/work/demo/src/a.rs", CallState::Worked);
    let text = "日本語 e\u{301} 👩\u{200d}💻 ".repeat(12);
    let diff = (1..40).map(|line| DiffLine::Added(Some(line), text.clone()));
    edit.changes = vec![change(ChangeKind::Changed, diff.collect())];
    let mut failing = call("Bash", &text, CallState::Failed);
    failing.output = Output {
        start: vec![text.clone(); 5],
        left_out: 100,
        end: vec![text.clone(); 5],
    };
    let mut search = call("Grep", &text, CallState::Worked);
    search.summary = Some("Found 3 lines".into());
    search.output = lines(1, 3);
    let mut app = calls([edit, failing, search, long()]);
    for _ in 0..2 {
        for width in 1..90 {
            for entry in app.output.log().entries() {
                let block = block(&app, entry, width);
                assert_eq!(block.lines.as_ref().unwrap().len(), block.count);
                for line in block.lines.iter().flatten().filter(|_| width >= 16) {
                    assert!(
                        Span::raw(line.to_string().trim_end()).width() <= width,
                        "{} in {width}: {line:?}",
                        line.width()
                    );
                }
            }
            sized(&app, width as u16, 24);
        }
        press(&mut app, 'e');
    }
}

/// The largest log must not make drawing slow.
#[test]
fn only_changed_entries_are_formatted_and_only_visible_lines_are_drawn() {
    let entries = (0..1000).map(|_| {
        let mut call = long();
        call.output = lines(1, 200);
        What::Call(Box::new(call))
    });
    let mut app = app_with(entries, AssignmentState::Done);
    press(&mut app, 'e');
    sized(&app, 120, 40);
    let (formatted, _) = app.output.work.take();
    assert_eq!(formatted, 1000);
    sized(&app, 120, 40);
    let (formatted, copied) = app.output.work.take();
    assert_eq!(formatted, 0);
    // All entries together have more than 200000 lines.
    assert!((40..1000).contains(&copied), "{copied} lines");
}

/// The cells of the first place with this text.
fn cells_of(rows: &[Vec<Cell>], text: &str) -> Vec<Cell> {
    let symbols: Vec<_> = text.chars().map(String::from).collect();
    let mut places = rows.iter().flat_map(|row| row.windows(symbols.len()));
    let place = places.find(|cells| cells.iter().zip(&symbols).all(|(c, s)| c.symbol() == s));
    place
        .unwrap_or_else(|| panic!("{text} is missing in {:?}", rows_of(rows)))
        .to_vec()
}

fn edited(file: &str, lines: Vec<DiffLine>) -> Call {
    let path = format!("/work/demo/{file}");
    let mut edit = call("Edit", &path, CallState::Worked);
    edit.changes = vec![change(ChangeKind::Changed, lines)];
    edit.changes[0].path = path;
    edit
}

#[test]
fn a_changed_line_looks_like_in_a_review() {
    use choreographer_syntax::Kind::{Function, Keyword, Literal, String};
    let filler = "\"größe 日本\", ".repeat(12);
    let line = |number| format!("\tlet all = save({filler}{number});");
    let diff = vec![
        DiffLine::Same(Some(3), "fn other() {".into()),
        DiffLine::Removed(Some(4), line(778)),
        DiffLine::Added(Some(4), line(345)),
    ];
    let mut app = calls([edited("src/a.rs", diff.clone())]);
    press(&mut app, 'e');
    let same = |rows: &[Vec<Cell>], text: &str, fg, bg| {
        let cells = cells_of(rows, text);
        assert!(
            cells.iter().all(|cell| (cell.fg, cell.bg) == (fg, bg)),
            "{text}: {cells:?}"
        );
    };
    // The numbers are not in the first row of their line.
    for width in [120, 90] {
        let rows = cells(&app, width, 40);
        let shown = rows_of(&rows);
        let last = shown.iter().find(|row| row.contains("778")).unwrap();
        assert!(!last.contains("save"), "it wraps: {last}");
        let removed = theme::REMOVED_LINE;
        same(&rows, "fn", theme::syntax(Keyword), theme::PANE);
        same(&rows, "save", theme::syntax(Function), removed);
        same(&rows, "\"größe", theme::syntax(String), removed);
        same(&rows, "778", theme::syntax(Literal), theme::REMOVED_WORD);
        same(&rows, "345", theme::syntax(Literal), theme::ADDED_WORD);
        same(&rows, "); ", theme::TEXT, removed);
        same(&rows, "4 ", theme::SECONDARY, removed);
    }
    // Without a known language, only the change has colors.
    let mut app = calls([edited("a.txt", diff)]);
    press(&mut app, 'e');
    let rows = cells(&app, 120, 40);
    same(&rows, "save", theme::TEXT, theme::REMOVED_LINE);
    same(&rows, "345", theme::TEXT, theme::ADDED_WORD);
}

#[test]
fn only_visible_changes_are_parsed_and_only_once() {
    // Each call has many parts.
    let diff = (1..=100).flat_map(|line| {
        let text = |value| format!("let a{line} = {value};");
        [
            DiffLine::Removed(Some(line), text(1)),
            DiffLine::Added(Some(line), text(2)),
            DiffLine::Gap,
        ]
    });
    let edit = edited("src/a.rs", diff.collect());
    let entries = (0..100).map(|_| What::Call(Box::new(edit.clone())));
    let mut app = app_with(entries, AssignmentState::Running);
    press(&mut app, 'e');
    sized(&app, 120, 40);
    let parsed = app.output.parsed();
    assert!((5..=14).contains(&parsed), "{parsed} parts");
    // Neither a new entry far below nor another width needs more.
    press(&mut app, '2');
    app.update(Message::Key(KeyCode::PageUp.into()));
    sized(&app, 120, 40);
    let parsed = app.output.parsed();
    assert!(parsed <= 28, "{parsed} parts");
    let new = Event::Activity {
        assignment: AssignmentId(1),
        entry: Box::new(entry(100, What::Call(Box::new(edit.clone())))),
    };
    event(&mut app, new);
    // The same entry again, with nothing new in its files.
    let again = Event::Activity {
        assignment: AssignmentId(1),
        entry: Box::new(entry(99, What::Call(Box::new(edit)))),
    };
    event(&mut app, again);
    sized(&app, 120, 40);
    sized(&app, 118, 40);
    assert_eq!(app.output.parsed(), parsed);
}

#[test]
fn a_finished_step_shows_its_time_at_the_right_edge() {
    let long = "a long text with many words ".repeat(20);
    let mut search = call("Grep", &long, CallState::Worked);
    search.summary = Some("Found 3 lines".into());
    search.output = lines(1, 3);
    let note = |text: &str| What::Note { text: text.into() };
    let whats = [
        What::Call(Box::new(call("Bash", "ls", CallState::Worked))),
        What::Call(Box::new(call("Bash", &long, CallState::Failed))),
        What::Call(Box::new(search)),
        What::Command {
            command: long.clone(),
            state: CallState::Worked,
            output: lines(1, 2),
        },
        note(&long),
        note("Waits for its turn to run bin/check"),
        What::Message { text: long.clone() },
    ];
    let mut app = app_with(whats.clone(), AssignmentState::Done);
    for (what, number) in whats.into_iter().zip(0..) {
        let is_message = matches!(what, What::Message { .. });
        for subagent in [None, Some(Subagent { call: None })] {
            let mut entry = entry(number, what.clone());
            entry.subagent = subagent;
            for width in [WITH_TIMES, 45, 100] {
                for (took, time) in [(134_000, "2m 14s"), (2000, "2s"), (1999, "")] {
                    entry.took = Some(took);
                    app.output.add(entry.clone(), 0);
                    let block = block(&app, &entry, width);
                    let Some(rows) = &block.lines else {
                        assert!(is_message);
                        continue;
                    };
                    let first = rows[0].to_string();
                    if time.is_empty() {
                        assert!(!first.ends_with("1s"), "{width}: {first}");
                    } else {
                        assert!(first.ends_with(&format!(" {time}")), "{width}: {first}");
                        assert_eq!(rows[0].width(), width, "{first}");
                    }
                    assert!(
                        rows[1..]
                            .iter()
                            .all(|row| !row.to_string().contains("2m 14s"))
                    );
                }
            }
        }
    }
}
