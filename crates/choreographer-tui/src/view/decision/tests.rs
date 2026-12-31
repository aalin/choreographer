use super::*;
use crate::app::approach::tests::approach;
use crate::app::help::Help;
use crate::app::tests::{
    activity, assignment, choose, event, opened, planned_work, press, propose, proposing,
    question as asked, respond, reviewed,
};
use crate::app::{Action, CAUTION, Message, Selection};
use crate::board::tests::{group, planned};
use crate::theme::Mode;
use crate::view::tests::{cells, click_at, click_text, in_box, sized, texts};
use choreographer_core::assignment::{Assignment, AssignmentId, Member, Misfit, TaskResult};
use choreographer_core::graph::{Progress, TaskId};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Command, Event, Reply};
use choreographer_core::seen::SeenIn;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEvent, MouseEventKind};
use std::time::Duration;

const SIZES: [(u16, u16); 4] = [(60, 20), (80, 24), (120, 40), (200, 60)];
const LARGE: (u16, u16) = (120, 40);

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

fn changed(app: &mut App, assignment: Assignment) {
    event(app, Event::AssignmentChanged { assignment });
}

/// Task 1 is in this state, and the middle pane shows it.
fn waiting_in(state: AssignmentState) -> App {
    let mut app = planned_work(&[state]);
    if state == AssignmentState::NeedsInput {
        ask(&mut app, 0, "Which one?");
    }
    let mut app = reviewed(app, 11);
    app.output.show((1..=80).map(|id| format!("Output {id}.")));
    app
}

fn ask(app: &mut App, index: usize, question: &str) {
    app.assignments[index].question = Some(asked(index as i64, question, &["left", "right"]));
}

/// Task 1 shows its approach, and the middle pane shows that.
fn showing_approach() -> App {
    let mut app = waiting_in(AssignmentState::NeedsInput);
    let work = &mut app.assignments[0];
    (work.question, work.approach_first) = (None, true);
    work.approach = Some(Box::new(approach(1, &[])));
    app
}

/// A review without failed checks.
fn passed(mut app: App) -> App {
    let reviews = app.reviews.values_mut();
    reviews.for_each(|reviewing| reviewing.review.checks.clear());
    app
}

/// Every kind of decision, with its title and its buttons.
fn all() -> Vec<(App, &'static str, Vec<&'static str>)> {
    use AssignmentState::{Failed, InReview, NeedsInput};
    vec![
        (
            proposing(),
            "\u{25b8}\u{25c6} New plan: It is needed",
            vec!["a Accept", "x Reject"],
        ),
        (
            waiting_in(NeedsInput),
            "\u{25b8}? Answer: NeedsInput",
            vec!["a Answer", "c Cancel this work"],
        ),
        (
            showing_approach(),
            "\u{25b8}\u{25c6} Approach: NeedsInput",
            vec!["a Approve", "r Comment", "c Cancel this work"],
        ),
        (
            passed(waiting_in(InReview)),
            "\u{25b8}\u{25c6} Review: InReview",
            vec!["a Approve", "r Request changes", "x Reject"],
        ),
        (
            waiting_in(Failed),
            "\u{25b8}\u{2717} Failed: Failed",
            vec!["r Try again", "c Cancel this work"],
        ),
    ]
}

/// The row and the first column of a text.
fn find(app: &App, size: (u16, u16), text: &str) -> Option<(usize, usize)> {
    let rows = texts(&cells(app, size.0, size.1));
    let mut rows = rows.iter().enumerate();
    rows.find_map(|(row, line)| Some((row, line[..line.find(text)?].chars().count())))
}

#[test]
fn every_kind_has_a_place_that_repeats_the_item_at_the_top() {
    for size in SIZES {
        for (app, title, buttons) in all() {
            let shown = sized(&app, size.0, size.1);
            assert_eq!(shown.matches(title).count(), 2, "{title} in\n{shown}");
            let rows = cells(&app, size.0, size.1);
            let titles = texts(&rows).into_iter().enumerate();
            let colors = titles.filter_map(|(row, line)| {
                let start = line.find(title)?;
                Some(rows[row][line[..start].chars().count()].bg)
            });
            let colors: Vec<_> = colors.collect();
            assert_eq!(colors[0], colors[1], "{title}");
            for button in buttons {
                let (row, column) = find(&app, size, button)
                    .unwrap_or_else(|| panic!("{button} is missing in\n{shown}"));
                assert!(theme::BUTTONS.contains(&rows[row][column].bg), "{button}");
            }
        }
    }
}

#[test]
fn a_sentence_says_what_to_do() {
    let sentences = [
        "The planner proposes to change the plan.",
        "Task 1 waits for your answer.",
        "Task 1 shows what it will do.",
        "Task 1 is finished. Look at the changes",
        "Task 1 has failed.",
    ];
    for ((app, _, _), sentence) in all().into_iter().zip(sentences) {
        for size in [(80, 24), LARGE, (200, 60)] {
            let shown = sized(&app, size.0, size.1);
            // It can be wrapped.
            let start = &sentence[..sentence.len().min(30)];
            assert!(shown.contains(start), "{sentence} in\n{shown}");
        }
    }
}

#[test]
fn half_of_the_pane_is_left_for_the_text() {
    let long = "A very long title that needs several lines ".repeat(4);
    for is_long in [false, true] {
        for (mut app, title, buttons) in all() {
            if is_long {
                app.assignments.iter_mut().for_each(|work| {
                    work.title.clone_from(&long);
                });
                app.plan.proposals.iter_mut().for_each(|proposal| {
                    proposal.reason.clone_from(&long);
                });
            }
            let shown = sized(&app, 80, 24);
            // The switches are the last line above the text. It ends with one of these.
            let ends = [" g Graph ", " more "];
            let mut ends = ends.iter().filter_map(|end| find(&app, (80, 24), end));
            let (last, _) = ends.next().unwrap();
            let (first, _) = find(&app, (80, 24), "2 Details").unwrap();
            let pane = 24 - 2 - first;
            assert!(last - first < pane / 2 + 1, "{title} in\n{shown}");
            for button in buttons {
                assert!(shown.contains(button), "{button} in\n{shown}");
            }
        }
    }
}

#[test]
fn the_buttons_stay_while_the_text_scrolls_and_in_all_views() {
    for size in SIZES {
        for (mut app, title, buttons) in all() {
            press(&mut app, '2');
            sized(&app, size.0, size.1);
            let before = find(&app, size, buttons[0]).unwrap();
            for code in [KeyCode::PageUp, KeyCode::PageDown, KeyCode::PageDown] {
                key(&mut app, code);
                assert_eq!(find(&app, size, buttons[0]), Some(before), "{title}");
            }
            let place = (before.1 as u16, size.1 - 6);
            app.update(Message::Mouse(MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: place.0,
                row: place.1,
                modifiers: KeyModifiers::NONE,
            }));
            assert_eq!(find(&app, size, buttons[0]), Some(before), "{title}");
            for _ in 0..app.views().len() {
                press(&mut app, 'v');
                let shown = sized(&app, size.0, size.1);
                assert_eq!(shown.matches(title).count(), 2, "{title} in\n{shown}");
                // The graph is about all tasks, so it only leads to the decision.
                let button = match app.view() {
                    View::Graph if app.shown_proposal().is_none() => "enter Open it to decide",
                    _ => buttons[0],
                };
                assert!(shown.contains(button), "{button} in\n{shown}");
            }
        }
    }
}

/// What a click on a button and its key do must be the same.
#[test]
fn a_click_on_a_button_does_the_same_as_its_key() {
    for size in SIZES {
        for index in 0..all().len() {
            let count = all()[index].2.len();
            for button in 0..count {
                let [by_mouse, by_key] = [true, false].map(|by_mouse| {
                    let (mut app, _, buttons) = all().swap_remove(index);
                    let text = buttons[button];
                    sized(&app, size.0, size.1);
                    let actions = if by_mouse {
                        click_text(&mut app, size, text)
                    } else {
                        press(&mut app, text.chars().next().unwrap())
                    };
                    let list = app.choosing().map(|kept| kept.asked);
                    let form = app.form.map(|form| form.purpose);
                    (actions, app.confirming, form, list)
                });
                assert_eq!(by_mouse, by_key);
                let is_nothing = by_key == (Vec::new(), None, None, None);
                assert!(!is_nothing, "button {button} of {index}");
            }
        }
    }
}

#[test]
fn all_lines_of_a_large_button_react_and_nothing_next_to_it() {
    let start = || waiting_in(AssignmentState::Failed);
    let (row, column) = find(&start(), LARGE, "c Cancel this work").unwrap();
    let (first, last) = (column - 3, column + "c Cancel this work".len() + 2);
    for (column, row, reacts) in [
        (first, row - 1, true),
        (last, row + 1, true),
        (first, row, true),
        (last, row, true),
        (first - 1, row, false),
        (last + 1, row, false),
        (first, row - 2, false),
        (first, row + 2, false),
    ] {
        let mut app = start();
        sized(&app, LARGE.0, LARGE.1);
        click_at(&mut app, column as u16, row as u16);
        assert_eq!(app.confirming.is_some(), reacts, "at {column}, {row}");
    }
}

#[test]
fn a_confirmation_replaces_the_buttons_until_it_is_answered() {
    let cancel = Command::Cancel {
        assignment: AssignmentId(11),
    };
    for size in SIZES {
        for (answer, expected) in [
            ("y Yes, cancel it", vec![Action::Send(cancel.clone())]),
            ("n No, keep it", Vec::new()),
            ("", Vec::new()),
        ] {
            for by_mouse in [true, false] {
                let mut app = waiting_in(AssignmentState::Failed);
                sized(&app, size.0, size.1);
                press(&mut app, 'c');
                let shown = sized(&app, size.0, size.1);
                assert!(shown.contains("Cancel the work on"), "{shown}");
                assert!(!shown.contains("r Try again"), "{shown}");
                assert!(!shown.contains("Please answer first"), "{shown}");
                let actions = match answer.chars().next() {
                    None => key(&mut app, KeyCode::Esc),
                    Some(_) if by_mouse => click_text(&mut app, size, answer),
                    Some(name) => press(&mut app, name),
                };
                assert_eq!(actions, expected, "{answer}");
                assert_eq!(app.confirming, None);
                let shown = sized(&app, size.0, size.1);
                assert_eq!(shown.contains("r Try again"), expected.is_empty());
            }
        }
    }
}

#[test]
fn the_title_keeps_its_color_while_a_confirmation_is_open() {
    let mut app = waiting_in(AssignmentState::NeedsInput);
    press(&mut app, 'c');
    let rows = cells(&app, 120, 40);
    let title = "\u{25b8}? Answer: NeedsInput";
    let found = texts(&rows).into_iter().enumerate();
    let found = found.filter_map(|(row, line)| {
        let start = line.find(title)?;
        Some(rows[row][line[..start].chars().count()].bg)
    });
    assert_eq!(found.collect::<Vec<_>>(), [theme::NEEDS_YOU; 2]);
}

#[test]
fn a_confirmation_about_nothing_in_the_pane_is_in_the_middle_of_every_screen() {
    let hide: [fn(&mut App); 3] = [
        |_| {},
        |app| drop(press(app, 'b')),
        |app| {
            app.help = Help::Complete;
        },
    ];
    for size in SIZES {
        for (index, hide) in hide.iter().enumerate() {
            for (answer, expected) in [("y Yes, stop everything", 1), ("n No", 0)] {
                let mut app = waiting_in(AssignmentState::Failed);
                hide(&mut app);
                app.confirming = Some(Confirm::Stop);
                assert!(in_box(&app, size).contains("Stopallworkinthisproject"));
                assert_eq!(click_text(&mut app, size, answer).len(), expected);
                assert_eq!(app.confirming, None);
                assert_eq!(app.help.is_open(), index == 2);
            }
        }
        // The pane that it is about is not visible.
        let mut app = waiting_in(AssignmentState::Failed);
        app.confirming = Some(Confirm::Cancel(AssignmentId(11)));
        press(&mut app, 'x');
        press(&mut app, 'b');
        app.confirming = Some(Confirm::Cancel(AssignmentId(11)));
        assert!(in_box(&app, size).contains("Canceltheworkontask1?"));
    }
}

#[test]
fn a_click_next_to_the_box_means_no_and_does_nothing_else() {
    let mut app = waiting_in(AssignmentState::Failed);
    press(&mut app, 'S');
    assert_eq!(click_text(&mut app, LARGE, "r Try again"), []);
    assert_eq!((app.confirming, app.after), (None, None));
}

#[test]
fn failed_checks_are_named_before_the_user_approves() {
    let mut app = waiting_in(AssignmentState::InReview);
    for size in SIZES {
        let shown = sized(&app, size.0, size.1);
        assert!(shown.contains("A check failed: make test"), "{shown}");
        assert!(shown.contains("a Approve anyway"), "{shown}");
    }
    press(&mut app, 'a');
    let shown = sized(&app, 200, 60);
    assert!(shown.contains("although checks failed?"), "{shown}");
    let approve = Command::Approve {
        assignment: AssignmentId(11),
        commit: "abc".into(),
    };
    assert_eq!(press(&mut app, 'y'), [Action::Send(approve)]);
}

#[test]
fn a_proposal_that_does_not_fit_can_only_be_rejected() {
    let mut app = proposing();
    app.plan.proposals[0].result = Err("task 9 is gone".into());
    for size in SIZES {
        let shown = sized(&app, size.0, size.1);
        assert!(shown.contains("It cannot be accepted"), "{shown}");
        assert!(shown.contains("x Reject"), "{shown}");
        assert!(!shown.contains("a Accept"), "{shown}");
    }
    assert!(sized(&app, 200, 60).contains("task 9 is gone"));
    press(&mut app, 'a');
    assert_eq!(app.confirming, None);
}

#[test]
fn changes_that_are_not_read_yet_cannot_be_approved() {
    let mut app = waiting_in(AssignmentState::InReview);
    app.reviews.clear();
    let shown = sized(&app, 120, 40);
    assert!(
        shown.contains("The changes are still being read."),
        "{shown}"
    );
    assert!(!shown.contains("a Approve"), "{shown}");
    assert!(shown.contains("x Reject"), "{shown}");
    let assignment = AssignmentId(11);
    let list = Command::ListSeen {
        path: "/work/demo".into(),
        of: SeenIn::Work { assignment },
    };
    let read = Command::ReadReview { assignment };
    assert_eq!(
        click_text(&mut app, LARGE, "enter Read them again"),
        [Action::Send(list), Action::Send(read)]
    );
}

#[test]
fn comments_prevent_an_approval_and_the_place_says_so() {
    for is_sent in [true, false] {
        let mut app = waiting_in(AssignmentState::InReview);
        press(&mut app, ']');
        press(&mut app, 'c');
        app.update(Message::Paste("Split this".into()));
        key(
            &mut app,
            if is_sent {
                KeyCode::Enter
            } else {
                KeyCode::Esc
            },
        );
        for size in SIZES {
            let shown = sized(&app, size.0, size.1);
            assert!(shown.contains("You cannot approve while"), "{shown}");
            assert!(!shown.contains("a Approve"), "{shown}");
            assert!(shown.contains("r Request changes"), "{shown}");
            assert!(shown.contains("x Reject"), "{shown}");
        }
    }
}

#[test]
fn nothing_can_be_decided_without_a_connection() {
    for (mut app, title, buttons) in all() {
        app.update(Message::Disconnected);
        let shown = sized(&app, 120, 40);
        assert!(
            shown.contains("There is no connection"),
            "{title} in\n{shown}"
        );
        assert!(!shown.contains(buttons[0]), "{shown}");
    }
}

#[test]
fn the_text_box_says_what_it_belongs_to_and_the_text_stays_readable() {
    let mut question = waiting_in(AssignmentState::NeedsInput);
    question.output.clear();
    question.assignments[0].question = Some(asked(1, "Which one?", &[]));
    let rejection = proposing();
    let changes = passed(waiting_in(AssignmentState::InReview));
    for (app, name, title, readable) in [
        (question, 'a', "Your answer for task 1", "Which one?"),
        (rejection, 'x', "Why not?", "It is needed"),
        (changes, 'r', "What must change in task 1?", "2 files"),
    ] {
        let mut app = app;
        press(&mut app, name);
        for size in SIZES {
            let shown = sized(&app, size.0, size.1);
            assert!(shown.contains(title), "{title} in\n{shown}");
            assert!(shown.contains(readable), "{readable} in\n{shown}");
            assert!(shown.contains(" enter send "), "{shown}");
            // The keys of the buttons are text now.
            for button in ["a Answer", "a Accept", "a Approve", "r Request"] {
                assert!(!shown.contains(button), "{button} in\n{shown}");
            }
            // The place and the box have the same color.
            let rows = cells(&app, size.0, size.1);
            let (row, column) = find(&app, size, title).unwrap();
            assert_eq!(rows[row][column].bg, theme::NEEDS_YOU);
        }
        click_text(&mut app, LARGE, "esc leave");
        assert_eq!(app.form, None);
    }
}

#[test]
fn a_request_for_changes_shows_the_changes() {
    let mut app = waiting_in(AssignmentState::InReview);
    // The graph comes first, which is about all tasks.
    press(&mut app, 'v');
    press(&mut app, 'v');
    assert_eq!(app.view(), View::Output);
    press(&mut app, 'r');
    assert_eq!(app.view(), View::Review);
}

/// Task 1 waits for a review, task 2 for an answer.
fn two() -> App {
    let states = [AssignmentState::InReview, AssignmentState::NeedsInput];
    let mut app = planned_work(&states);
    ask(&mut app, 1, "Which one?");
    passed(reviewed(app, 11))
}

fn approve(app: &mut App) {
    press(app, 'a');
    assert_eq!(press(app, 'y').len(), 1);
}

#[test]
fn after_a_decision_the_next_one_is_offered_but_not_opened() {
    const NEXT: &str = "o Next: answer task 2";
    for size in SIZES {
        for by_mouse in [true, false] {
            let mut app = two();
            sized(&app, size.0, size.1);
            approve(&mut app);
            for state in [AssignmentState::InReview, AssignmentState::Approved] {
                changed(&mut app, assignment(11, state));
                let shown = sized(&app, size.0, size.1);
                assert!(shown.contains("Approved. It is being merged."), "{shown}");
                assert!(shown.contains(NEXT), "{shown}");
                assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
            }
            // Reading on changes nothing.
            press(&mut app, '2');
            approve_again_is_not_possible(&app);
            let mut app = two();
            approve(&mut app);
            key(&mut app, KeyCode::PageDown);
            assert!(sized(&app, size.0, size.1).contains(NEXT));
            if by_mouse {
                click_text(&mut app, size, NEXT);
            } else {
                press(&mut app, 'o');
            }
            assert_eq!(app.selection, Some(Selection::Task(TaskId(2))));
            assert!(app.choosing().is_some() && app.after.is_none());
        }
    }
}

fn approve_again_is_not_possible(app: &App) {
    assert!(!sized(app, 120, 40).contains("a Approve"));
}

#[test]
fn the_next_one_is_first_what_the_pane_shows_behind_the_message() {
    use AssignmentState::{Failed, InReview};
    let mut app = reviewed(planned_work(&[InReview, Failed]), 11);
    choose(&mut app, AssignmentId(12));
    propose(&mut app, 7);
    press(&mut app, 'o');
    press(&mut app, 'a');
    press(&mut app, 'y');
    let mut plan = app.plan.clone();
    plan.proposals.clear();
    event(&mut app, Event::PlanChanged { plan });
    let shown = sized(&app, 120, 40);
    assert!(
        shown.contains("o Next: look at task 2, which failed"),
        "{shown}"
    );
    press(&mut app, 'o');
    assert!(sized(&app, 120, 40).contains("r Try again"));
}

#[test]
fn if_nothing_is_left_the_place_says_so_and_goes_away() {
    for size in SIZES {
        let mut app = passed(waiting_in(AssignmentState::InReview));
        approve(&mut app);
        changed(&mut app, assignment(11, AssignmentState::Approved));
        let shown = sized(&app, size.0, size.1);
        assert!(shown.contains("Nothing else needs you"), "{shown}");
        assert!(!shown.contains("o Next"), "{shown}");
        press(&mut app, 'v');
        let shown = sized(&app, size.0, size.1);
        assert!(!shown.contains("Nothing else needs you"), "{shown}");
    }
}

#[test]
fn every_decision_is_confirmed_in_words() {
    let decide: [(usize, &str, &str); 9] = [
        (0, "ay", "Accepted."),
        (0, "x\n", "Rejected."),
        (1, "a2\n", "Answered. The worker goes on."),
        (2, "ay", "Approved. The worker starts the work"),
        (2, "rNo\n", "Sent. The worker writes a new version"),
        (3, "rNo\n", "Sent. The worker makes the changes."),
        (3, "x\n", "Rejected. The task is on hold until you release"),
        (4, "r", "It is tried again"),
        (4, "cy", "Cancelled. Its branch is kept."),
    ];
    for (index, keys, text) in decide {
        let mut app = all().swap_remove(index).0;
        for name in keys.chars() {
            match name {
                '\n' => key(&mut app, KeyCode::Enter),
                name => press(&mut app, name),
            };
        }
        let shown = sized(&app, 120, 40);
        assert!(shown.contains(text), "{text} in\n{shown}");
    }
}

#[test]
fn work_that_comes_back_after_an_approval_is_a_normal_review() {
    use AssignmentState::{Approved, InReview, Running};
    let mut app = passed(waiting_in(InReview));
    approve(&mut app);
    for state in [Approved, Running, InReview] {
        changed(&mut app, assignment(11, state));
    }
    let app = passed(reviewed(app, 11));
    assert_eq!(app.after, None);
    assert!(sized(&app, 120, 40).contains("a Approve"));
}

#[test]
fn approved_work_that_does_not_fit_any_more_is_not_called_merged() {
    let mut app = passed(waiting_in(AssignmentState::InReview));
    approve(&mut app);
    for state in [
        AssignmentState::Approved,
        AssignmentState::Queued,
        AssignmentState::Running,
    ] {
        let mut work = assignment(11, state);
        *work.fit = Fit::Misfit(Misfit::Conflicts(vec!["src/a.rs".into()]));
        changed(&mut app, work);
        let shown = sized(&app, 120, 40);
        let is_back = state != AssignmentState::Approved;
        assert_eq!(shown.contains("It is being merged."), !is_back, "{shown}");
        assert_eq!(
            shown.contains("It does not fit the merged work any more."),
            is_back,
            "{shown}"
        );
    }
}

#[test]
fn a_review_that_may_not_fit_keeps_its_buttons_and_its_text() {
    let mut app = passed(waiting_in(AssignmentState::InReview));
    app.assignments[0].problem = Some("It did not fit the merged work 3 times.".into());
    for fit in [
        Fit::Unknown,
        Fit::Unchecked("git failed".into()),
        Fit::Misfit(Misfit::Conflicts(vec!["src/a.rs".into()])),
    ] {
        *app.assignments[0].fit = fit;
        for (width, height) in SIZES {
            let shown = sized(&app, width, height);
            let button = shown.find("Approve").expect(&shown);
            let about = shown.find("merged since.").or(shown.find("It did not fit"));
            assert!(about.expect(&shown) > button, "{shown}");
            // The first line of the review.
            assert!(shown.contains("failed: make test"), "{shown}");
        }
    }
}

#[test]
fn a_decision_that_the_daemon_refuses_still_waits() {
    let mut app = passed(waiting_in(AssignmentState::InReview));
    approve(&mut app);
    let message = "disk full".into();
    respond(&mut app, 9, Reply::Error { message });
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("a Approve"), "{shown}");
    assert!(shown.contains("disk full"), "{shown}");
}

#[test]
fn a_key_does_not_decide_about_something_behind_the_message() {
    // The proposal covers a task that has failed.
    let mut app = waiting_in(AssignmentState::Failed);
    propose(&mut app, 7);
    press(&mut app, 'o');
    press(&mut app, 'a');
    press(&mut app, 'y');
    let mut plan = app.plan.clone();
    plan.proposals.clear();
    event(&mut app, Event::PlanChanged { plan });
    assert!(!sized(&app, 120, 40).contains("r Try again"));
    assert_eq!(press(&mut app, 'r'), [], "its button was not visible");
    assert!(sized(&app, 120, 40).contains("r Try again"));
    assert_eq!(press(&mut app, 'r').len(), 1);
}

#[test]
fn a_click_does_not_hit_a_button_that_has_just_appeared() {
    let mut app = planned_work(&[AssignmentState::Running]);
    choose(&mut app, AssignmentId(11));
    app.caution = Duration::from_secs(3600);
    sized(&app, LARGE.0, LARGE.1);
    changed(&mut app, assignment(11, AssignmentState::Failed));
    assert_eq!(click_text(&mut app, LARGE, "r Try again"), []);
    assert_eq!(app.after, None);
    // The button stays there for a while.
    app.caution = Duration::ZERO;
    assert_eq!(click_text(&mut app, LARGE, "r Try again").len(), 1);

    // The second click of a double click does not confirm.
    let mut app = passed(waiting_in(AssignmentState::InReview));
    sized(&app, LARGE.0, LARGE.1);
    let (row, column) = find(&app, LARGE, "a Approve").unwrap();
    click_at(&mut app, column as u16, row as u16);
    assert!(app.confirming.is_some());
    app.caution = Duration::from_secs(3600);
    sized(&app, LARGE.0, LARGE.1);
    assert_eq!(click_at(&mut app, column as u16, row as u16), []);
    assert!(app.confirming.is_some(), "it does not mean no either");
    assert_eq!(App::new("/".into()).caution, CAUTION);
}

#[test]
fn the_age_of_a_button_does_not_change_while_it_stays() {
    let mut app = waiting_in(AssignmentState::Failed);
    let (row, column) = find(&app, LARGE, "r Try again").unwrap();
    std::thread::sleep(Duration::from_millis(30));
    event(&mut app, activity(11, "Something new"));
    sized(&app, LARGE.0, LARGE.1);
    app.caution = Duration::from_millis(20);
    assert_eq!(click_at(&mut app, column as u16, row as u16).len(), 1);
}

#[test]
fn the_line_at_the_bottom_only_has_keys_that_work_everywhere() {
    for (app, _, _) in all() {
        for size in SIZES {
            let rows = texts(&cells(&app, size.0, size.1));
            let last = rows.last().unwrap();
            assert!(last.contains(" ? help "), "{last}");
            assert!(last.contains(" q leave "), "{last}");
            for text in ["esc", "comment", "Approve", "cancel", "next view", "hold"] {
                assert!(!last.contains(text), "{text} in {last}");
            }
        }
    }
    // They are in the pane instead.
    let app = waiting_in(AssignmentState::InReview);
    let rows = texts(&cells(&app, 120, 40));
    let line = &rows[rows.len() - 2];
    for text in [" c comment ", " prev/next file ", " esc back "] {
        assert!(line.contains(text), "{text} in {line}");
    }
    // The arrows only work with the focus.
    let mut app = waiting_in(AssignmentState::InReview);
    for size in [(80, 24), (120, 40)] {
        for (pane, keys) in [('1', " [   ]  "), ('2', " \u{2190}   \u{2192}  ")] {
            press(&mut app, pane);
            let shown = sized(&app, size.0, size.1);
            for text in [&format!("{keys}prev/next file "), " esc back "] {
                assert!(shown.contains(text), "{text} at {size:?}:\n{shown}");
            }
        }
    }
}

#[test]
fn the_whole_title_can_be_read_in_every_pane() {
    use AssignmentState::{InReview, Running};
    let title: Vec<_> = (1..=30).map(|word| format!("word{word}")).collect();
    for state in [Running, InReview] {
        for size in [(60, 12), (60, 20), (80, 24), (120, 40), (200, 60)] {
            let mut app = waiting_in(state);
            app.assignments[0].title = title.join(" ");
            app.plan.graph.tasks[0].title = title.join(" ");
            app.output.clear();
            press(&mut app, '2');
            // A low pane has it in the instructions, which can be scrolled.
            while app.view() != View::Instructions {
                press(&mut app, 'v');
            }
            let mut seen = String::new();
            for _ in 0..12 {
                seen += &sized(&app, size.0, size.1);
                press(&mut app, 'j');
            }
            for word in &title {
                assert!(seen.contains(word.as_str()), "{word} at {size:?}:\n{seen}");
            }
        }
    }
    // Other work has no instructions.
    let mut app = opened(ProjectState::Active, &[]);
    let mut work = assignment(5, Running);
    work.title = title.join(" ");
    changed(&mut app, work);
    choose(&mut app, AssignmentId(5));
    press(&mut app, '2');
    let shown = sized(&app, 60, 16);
    for word in &title {
        assert!(shown.contains(word.as_str()), "{word} in\n{shown}");
    }
}

#[test]
fn buttons_are_recognised_with_few_colors_and_with_none() {
    use ratatui::style::Modifier;
    for (app, title, buttons) in all() {
        for size in SIZES {
            for mode in [Mode::Basic, Mode::None] {
                let rows = cells(&app, size.0, size.1);
                let places = buttons
                    .iter()
                    .map(|button| find(&app, size, button).unwrap());
                let looks = places.map(|(row, column)| {
                    let area = ratatui::layout::Rect::new(0, 0, 1, 1);
                    let mut buffer = ratatui::buffer::Buffer::empty(area);
                    // The first letter after the key.
                    buffer.content[0] = rows[row][column + 2].clone();
                    mode.apply(&mut buffer);
                    let cell = &buffer.content[0];
                    let is_button = match mode {
                        Mode::None => cell.modifier.contains(Modifier::REVERSED),
                        _ => cell.bg != theme::tests::DEFAULT,
                    };
                    assert!(is_button, "{title}");
                    (cell.fg, cell.bg, cell.modifier)
                });
                let looks: Vec<_> = looks.collect();
                assert_ne!(looks[0], looks[1], "{title} with {mode:?}");
            }
        }
    }
}

#[test]
fn a_group_needs_one_decision_and_names_all_its_tasks() {
    let mut app = planned(&[&[], &[], &[]]);
    group(&mut app, &[1, 3]);
    let first = TaskId(1);
    app.selection = Some(Selection::Task(first));
    let shown = sized(&app, 120, 60);
    for text in [
        "One worker, together with",
        "The same view",
        "U dissolve group",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    let actions = key(&mut app, KeyCode::Char('U'));
    let [Action::Send(Command::UngroupTasks { task, .. })] = &*actions else {
        panic!("{actions:?}");
    };
    assert_eq!(*task, first);

    let mut review = assignment(20, AssignmentState::InReview);
    review.title = "Fix it, and 1 more".into();
    let member = |task| Member {
        task: TaskId(task),
        result: Some(TaskResult::Done),
        reason: String::new(),
    };
    review.group = vec![member(1), member(3)];
    changed(&mut app, review);
    let mut plan = app.plan.clone();
    for index in [0, 2] {
        plan.states[index].assignment = Some(AssignmentId(20));
        plan.states[index].progress = Progress::Finished;
    }
    event(&mut app, Event::PlanChanged { plan });
    let titles: Vec<_> = app.decisions().into_iter().map(|one| one.title).collect();
    assert_eq!(titles, ["1 and 3: Fix it, and 1 more"]);
    key(&mut app, KeyCode::Char('b'));
    let shown = sized(&app, 200, 60);
    for text in ["with 3", "with 1", "Needs you 2 "] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}
