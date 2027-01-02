use super::*;
use crate::app::tests::{assignment, choose, event, planned_work, press, question, says, working};
use crate::app::{CAUTION, Message, View};
use crate::theme;
use crate::theme::tests::contrast;
use crate::view::tests::{at, cells, click_text, sized, texts};
use choreographer_core::protocol::{ChatMessage, Event, Speaker};
use choreographer_core::question::{Choice as Option_, Part, Pointer};
use choreographer_core::recommended::{Advice, Recommendation};
use ratatui::buffer::Cell;
use ratatui::crossterm::event::{MouseButton, MouseEventKind};
use std::time::Duration;

const LARGE: (u16, u16) = (120, 40);
const SIZES: [(u16, u16); 7] = [
    (30, 10),
    (40, 14),
    (60, 20),
    (80, 24),
    (120, 40),
    (120, 16),
    (200, 60),
];
const ID: AssignmentId = AssignmentId(11);

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

fn paste(app: &mut App, text: &str) {
    app.update(Message::Paste(text.into()));
}

/// Task 1 asks this, and the user looks at it.
fn asking(asked: Question) -> App {
    let mut app = planned_work(&[AssignmentState::NeedsInput]);
    app.assignments[0].question = Some(asked);
    press(&mut app, 'o');
    app
}

fn change(app: &mut App, state: AssignmentState, asked: Option<Question>) {
    let mut assignment = assignment(ID.0, state);
    assignment.question = asked;
    event(app, Event::AssignmentChanged { assignment });
}

fn simple() -> Question {
    question(7, "Which one?", &["left", "right"])
}

fn explained(title: &str, explanation: &str, recommendation: Option<&str>) -> Option_ {
    Option_ {
        title: title.into(),
        explanation: Some(explanation.into()),
        recommendation: recommendation.map(Into::into),
    }
}

/// Three questions: with a recommendation, with several choices, and without options.
fn several() -> Question {
    let first = Part {
        question: "Where do we **store** orders?".into(),
        options: vec![
            explained("SQLite", "One `file`.", None),
            explained("Postgres", "It needs a server.", Some("It grows.")),
        ],
        multiple: false,
    };
    let second = Part {
        multiple: true,
        ..Part::new("What else is stored?", &["Logs", "Mails"])
    };
    let parts = vec![first, second, Part::new("What is its name?", &[])];
    Question::new(QuestionId(8), parts)
}

fn sent(question: i64, answers: Vec<Answer>) -> Vec<Action> {
    vec![Action::Send(Command::Answer {
        assignment: ID,
        question: QuestionId(question),
        answers,
    })]
}

#[test]
fn keys_choose_and_enter_sends() {
    let mut app = asking(simple());
    assert_eq!(key(&mut app, KeyCode::Down), []);
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        sent(7, vec![Answer::option(2)])
    );
    assert!(app.choosing().is_none() && app.after.is_some());
    // What was sent is no unsent choice.
    assert!(!app.has_unsent());
    change(&mut app, AssignmentState::Queued, None);
    assert_eq!(app.notice, None);
}

#[test]
fn a_key_from_before_the_question_sends_nothing() {
    let mut app = asking(simple());
    app.caution = CAUTION;
    app.choices.appear();
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    assert!(app.notice.clone().unwrap().contains("just appeared"));
    assert!(app.choosing().is_some());
    // The same after the help or a confirmation has covered it.
    for (open, close) in [('?', KeyCode::Enter), ('S', KeyCode::Enter)] {
        let mut app = asking(simple());
        app.caution = Duration::from_secs(3600);
        let asked = app.choices.open.unwrap();
        app.choices.get(asked).unwrap().choice.pass(app.caution);
        press(&mut app, open);
        key(&mut app, close);
        assert_eq!(key(&mut app, KeyCode::Enter), [], "{open}");
        assert!(app.choosing().is_some());
    }
}

#[test]
fn a_click_from_before_the_question_chooses_nothing() {
    let mut app = asking(simple());
    app.caution = CAUTION;
    for text in ["right", "enter Send"] {
        assert_eq!(click_text(&mut app, LARGE, text), []);
    }
    assert!(!app.has_choice(ID));
}

#[test]
fn clicks_choose_and_send() {
    for size in [(60, 20), (80, 24), LARGE, (200, 60)] {
        let mut app = planned_work(&[AssignmentState::NeedsInput]);
        app.assignments[0].question = Some(simple());
        // The item at the top leads to the list.
        click_text(&mut app, size, "? Answer: ");
        assert!(app.choosing().is_some(), "{size:?}");
        assert_eq!(click_text(&mut app, size, "right"), []);
        assert!(app.has_choice(ID));
        let expected = sent(7, vec![Answer::option(2)]);
        assert_eq!(click_text(&mut app, size, "enter Send"), expected);
    }
}

#[test]
fn an_own_answer_is_literal_and_can_be_left_and_continued() {
    let mut app = asking(simple());
    press(&mut app, '3');
    paste(&mut app, "2");
    key(&mut app, KeyCode::Esc);
    assert!(app.form.is_none() && app.choosing().is_some());
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("not finished"), "{shown}");
    // It would be lost.
    press(&mut app, '1');
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    let notice = app.notice.clone().unwrap();
    assert!(notice.contains("First finish your own answer"), "{notice}");
    press(&mut app, '3');
    assert_eq!(app.form.as_ref().unwrap().text(), "2");
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        sent(7, vec![Answer::own("2")])
    );
}

#[test]
fn a_comment_belongs_to_the_choice() {
    let mut app = asking(simple());
    press(&mut app, '2');
    press(&mut app, 'c');
    assert_eq!(app.confirming, None, "it does not cancel the work");
    paste(&mut app, "but slowly");
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Your comment: but slowly"), "{shown}");
    // It can be changed.
    press(&mut app, 'c');
    assert_eq!(app.form.as_ref().unwrap().text(), "but slowly");
    paste(&mut app, "!");
    key(&mut app, KeyCode::Enter);
    let answer = Answer {
        comment: "but slowly!".into(),
        ..Answer::option(2)
    };
    assert_eq!(key(&mut app, KeyCode::Enter), sent(7, vec![answer]));
}

#[test]
fn several_questions_are_sent_together_after_an_overview() {
    let mut app = asking(several());
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Question 1 of 3"), "{shown}");
    // It starts at what is recommended.
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Question 2 of 3"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    assert!(app.notice.is_some(), "nothing is chosen yet");
    press(&mut app, ' ');
    press(&mut app, '2');
    let shown = sized(&app, 120, 40);
    assert_eq!(shown.matches("[x]").count(), 2, "{shown}");
    key(&mut app, KeyCode::Left);
    press(&mut app, '1');
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Enter);
    // A question without options opens the text box.
    let title = "Your answer for task 1, question 3 of 3";
    let shown = sized(&app, 120, 40);
    assert!(shown.contains(title), "{shown}");
    paste(&mut app, "Shop");
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    let shown = sized(&app, 120, 40);
    for text in [
        "Your answers",
        "SQLite",
        "Logs",
        "Mails",
        "Shop",
        "Send all answers",
    ] {
        assert!(shown.contains(text), "{text} in\n{shown}");
    }
    assert!(!shown.contains("Postgres"), "{shown}");
    let answers = vec![
        Answer::option(1),
        Answer {
            question: 2,
            options: vec![1, 2],
            ..Answer::default()
        },
        Answer {
            question: 3,
            ..Answer::own("Shop")
        },
    ];
    assert_eq!(key(&mut app, KeyCode::Enter), sent(8, answers));
}

#[test]
fn the_button_names_the_place_to_which_enter_leads() {
    let mut app = asking(several());
    let position = |app: &App| app.choosing().unwrap().choice.position();
    click_text(&mut app, LARGE, "enter Next: question 2 of 3");
    assert_eq!(position(&app), Some(1));
    // An earlier question is still open, and the overview says so.
    let mut later = asking(several());
    key(&mut later, KeyCode::Right);
    press(&mut later, '1');
    click_text(&mut later, LARGE, "enter Next: question 3 of 3");
    assert_eq!(position(&later), Some(2));
    paste(&mut later, "Shop");
    key(&mut later, KeyCode::Enter);
    assert_eq!(position(&later), None);
    click_text(&mut later, LARGE, "enter Go to the missing answer");
    assert_eq!(position(&later), Some(0));
    // It answers the last open question itself.
    click_text(&mut later, LARGE, "enter Check your answers");
    assert_eq!(position(&later), None);
    assert!(later.choosing().unwrap().choice.sends());
}

#[test]
fn the_row_shows_all_questions_and_leads_to_them() {
    let mut app = asking(several());
    let position = |app: &App| app.choosing().unwrap().choice.position();
    press(&mut app, '1');
    key(&mut app, KeyCode::Right);
    let row = " 1 \u{2713}   \u{25b8}Question 2 of 3   3   Check ";
    assert!(
        sized(&app, 120, 40).contains(row),
        "{}",
        sized(&app, 120, 40)
    );
    let narrow = sized(&app, 24, 40);
    assert!(
        narrow.contains("Question 2 of 3") && !narrow.contains("Check"),
        "{narrow}"
    );
    press(&mut app, '1');
    key(&mut app, KeyCode::Enter);
    paste(&mut app, "Sho");
    click_text(&mut app, LARGE, " 1 \u{2713} ");
    assert_eq!((position(&app), app.form.is_some()), (Some(0), false));
    click_text(&mut app, LARGE, " Check ");
    assert_eq!(position(&app), None);
    assert!(sized(&app, 120, 40).contains("\u{25b8}Check "));
    // Like with the arrows, the box does not open by itself.
    click_text(&mut app, LARGE, "3   \u{25b8}Check");
    assert_eq!((position(&app), app.form.is_some()), (Some(2), false));
    click_text(&mut app, LARGE, "You have not finished your answer");
    assert_eq!(app.form.as_ref().unwrap().text(), "Sho");
}

#[test]
fn leaving_the_list_keeps_what_was_chosen() {
    for leave in ["esc", "planner", "tab"] {
        let mut app = asking(several());
        press(&mut app, '1');
        key(&mut app, KeyCode::Enter);
        press(&mut app, '2');
        match leave {
            "esc" => key(&mut app, KeyCode::Esc),
            "tab" => key(&mut app, KeyCode::Tab),
            _ => click_text(&mut app, (200, 60), "3 Planner"),
        };
        assert!(app.choosing().is_none(), "{leave}");
        let shown = sized(&app, 200, 60);
        assert!(shown.contains("You have chosen something"), "{shown}");
        assert!(shown.contains("a Answer"), "{shown}");
        press(&mut app, 'q');
        assert!(app.confirming.is_some(), "it would be lost");
        press(&mut app, 'n');
        press(&mut app, 'a');
        let choice = &app.choosing().unwrap().choice;
        assert_eq!(choice.position(), Some(1));
        assert!(choice.is_chosen(1) && choice.chosen(0).is_some());
    }
}

#[test]
fn a_question_that_is_answered_elsewhere_takes_the_keys_but_sends_nothing() {
    let mut app = asking(simple());
    press(&mut app, '2');
    change(&mut app, AssignmentState::Running, None);
    assert_eq!(app.notice.as_deref(), Some(OVER));
    for size in SIZES {
        let shown = sized(&app, size.0, size.1);
        assert!(shown.contains("This question does not wait"), "{shown}");
        // In the lowest pane, the reason matters more than the button.
        assert!(size.1 < 14 || shown.contains("esc Close"), "{shown}");
        assert!(!shown.contains("enter Send"), "{shown}");
    }
    for code in [KeyCode::Char('1'), KeyCode::Char('c'), KeyCode::Char('p')] {
        assert_eq!(key(&mut app, code), []);
        assert!(app.choosing().is_some() && app.confirming.is_none());
    }
    // Not even if the same work asks something else.
    change(
        &mut app,
        AssignmentState::NeedsInput,
        Some(question(9, "Which one?", &["left", "right"])),
    );
    assert_eq!(key(&mut app, KeyCode::Enter), []);
    assert!(app.choosing().is_none());
    press(&mut app, 'a');
    let kept = app.choosing().unwrap();
    assert_eq!(
        (kept.asked, kept.over),
        (Asked::Worker(ID, QuestionId(9)), None)
    );
    assert!(!kept.choice.is_touched());
}

#[test]
fn a_choice_that_is_not_open_is_dropped_with_its_question() {
    let mut app = asking(simple());
    press(&mut app, '2');
    key(&mut app, KeyCode::Esc);
    change(&mut app, AssignmentState::Running, None);
    assert!(app.notice.clone().unwrap().contains("was discarded"));
    assert!(!app.has_unsent());
}

#[test]
fn a_recommendation_that_comes_later_moves_nothing() {
    let mut asked = simple();
    asked.waits_for = choreographer_core::assignment::Respondent::Planner;
    let mut app = planned_work(&[AssignmentState::NeedsInput]);
    app.assignments[0].question = Some(asked.clone());
    press(&mut app, 'j');
    press(&mut app, 'a');
    assert!(app.choosing().is_some(), "the user can be faster");
    asked.waits_for = Default::default();
    asked.recommendation = Some("It is *shorter*".into());
    asked.recommended = vec![Pointer {
        question: 1,
        option: 2,
    }];
    change(&mut app, AssignmentState::NeedsInput, Some(asked));
    let shown = sized(&app, 120, 40);
    assert!(
        shown.contains("The planner recommends: It is shorter"),
        "{shown}"
    );
    assert_eq!(app.choosing().unwrap().choice.cursor(), 0);
}

#[test]
fn the_planner_and_the_worker_can_recommend_different_options() {
    let mut asked = several();
    asked.parts.truncate(1);
    asked.recommendation = Some("It is enough.".into());
    asked.recommended = vec![Pointer {
        question: 1,
        option: 1,
    }];
    let app = asking(asked.clone());
    let list = sized(&app, 120, 40);
    let mut closed = asking(asked);
    key(&mut closed, KeyCode::Esc);
    for shown in [list, sized(&closed, 120, 40)] {
        for text in [
            "\u{2605} The planner recommends: It is enough.",
            "\u{2605} The worker recommends: It grows.",
            "One file.",
        ] {
            assert_eq!(shown.matches(text).count(), 1, "{text} in\n{shown}");
        }
    }
    assert_eq!(app.choosing().unwrap().choice.cursor(), 0);
}

/// The planner and the worker recommend the second of two options.
fn recommended() -> Question {
    let mut asked = several();
    asked.parts.truncate(1);
    asked.recommendation = Some("It is known.".into());
    asked.recommended = vec![Pointer {
        question: 1,
        option: 2,
    }];
    asked
}

/// The column and the row where a text begins.
fn find(app: &App, (width, height): (u16, u16), text: &str) -> (usize, usize) {
    let shown = texts(&cells(app, width, height));
    let found = shown.iter().enumerate().find_map(|(row, line)| {
        let start = line.find(text)?;
        Some((line[..start].chars().count(), row))
    });
    found.unwrap_or_else(|| panic!("{text} is missing in\n{shown:#?}"))
}

#[test]
fn an_option_says_what_it_means_and_then_who_recommends_it_in_their_color() {
    let app = asking(recommended());
    let mut closed = asking(recommended());
    key(&mut closed, KeyCode::Esc);
    for app in [app, closed] {
        let rows = cells(&app, LARGE.0, LARGE.1);
        let (_, meaning) = find(&app, LARGE, "It needs a server.");
        for (line, label, color) in [
            (1, "\u{2605} The planner recommends:", theme::PLANNER),
            (2, "\u{2605} The worker recommends:", theme::WORKING),
        ] {
            let (column, row) = find(&app, LARGE, label);
            assert_eq!(row, meaning + line, "{label}");
            let end = column + label.chars().count();
            let is_colored = |cell: &Cell| cell.symbol() == " " || cell.fg == color;
            assert!(rows[row][column..end].iter().all(is_colored), "{label}");
            assert_eq!(rows[row][end + 1].fg, theme::TEXT, "the reason");
        }
    }
}

#[test]
fn a_recommendation_above_the_options_has_the_color_also_when_it_is_wrapped() {
    let mut asked = several();
    asked.recommendation = Some("Take the simple ones.".into());
    let app = asking(asked);
    for size in [LARGE, (24, 40)] {
        let rows = cells(&app, size.0, size.1);
        for (text, color) in [
            ("The planner", theme::PLANNER),
            ("recommends:", theme::PLANNER),
            ("Take", theme::TEXT),
        ] {
            let (column, row) = find(&app, size, text);
            assert_eq!(rows[row][column].fg, color, "{text} at {size:?}");
        }
    }
}

#[test]
fn free_lines_divide_the_options_if_there_is_room_and_clicks_hit_the_right_one() {
    for (size, distance) in [(LARGE, 3), ((120, 19), 2)] {
        for (row, text) in ["SQLite", "It needs a server."].into_iter().enumerate() {
            let mut app = asking(recommended());
            let first = find(&app, size, "SQLite").1;
            let second = find(&app, size, "Postgres").1;
            assert_eq!(second - first, distance, "{}", sized(&app, size.0, size.1));
            click_text(&mut app, size, text);
            let chosen = app.choosing().unwrap().choice.chosen(0).unwrap();
            assert_eq!(chosen.options.into_iter().collect::<Vec<_>>(), [row]);
        }
    }
    // The free line belongs to neither of its neighbours.
    let mut app = asking(recommended());
    let (column, row) = find(&app, LARGE, "Postgres");
    let button = MouseButton::Left;
    let place = (column as u16, row as u16 - 1);
    assert_ne!(
        cells(&app, LARGE.0, LARGE.1)[row - 1][column].bg,
        theme::SELECTED
    );
    app.update(at(place, MouseEventKind::Down(button)));
    app.update(at(place, MouseEventKind::Up(button)));
    assert!(app.choosing().unwrap().choice.chosen(0).is_none());

    let last = find(&app, LARGE, "Write my own answer").1;
    assert_eq!(
        find(&app, LARGE, "enter ").1,
        last + 2,
        "one above the buttons"
    );

    let short = asking(simple());
    let rows = ["left", "right"].map(|text| find(&short, LARGE, text).1);
    assert_eq!(rows[1] - rows[0], 1, "a short list stays together");
}

#[test]
fn the_buttons_begin_at_the_text_of_the_options() {
    let mut app = asking(several());
    for text in ["SQLite", "Logs", "Not answered yet", "Where do we"] {
        let (column, _) = find(&app, LARGE, text);
        // The colored area begins one column before the name of the key.
        let (button, row) = find(&app, LARGE, "enter ");
        assert_eq!(button - 1, column, "{text}");
        let row = &cells(&app, LARGE.0, LARGE.1)[row];
        assert_ne!(row[column].bg, row[column - 1].bg, "{text}");
        key(&mut app, KeyCode::Right);
    }
}

#[test]
fn all_buttons_react_in_a_narrow_pane() {
    let narrow = (24, 40);
    let second = || {
        let mut app = asking(several());
        key(&mut app, KeyCode::Right);
        app
    };
    let mut app = second();
    click_text(&mut app, narrow, "Select or unse");
    assert!(app.choosing().unwrap().choice.chosen(1).is_some());
    click_text(&mut app, narrow, "Back");
    assert_eq!(app.choosing().unwrap().choice.position(), Some(0));
    click_text(&mut app, narrow, "Next");
    assert_eq!(app.choosing().unwrap().choice.position(), Some(1));
    click_text(&mut app, narrow, "Leave");
    assert!(app.choosing().is_none());
    let mut app = second();
    click_text(&mut app, narrow, "Comment");
    assert!(app.form.is_some());
}

/// A question with more than any place has room for.
fn long() -> Question {
    let options = (1..=8).map(|number| {
        let text = format!("start{number} {}end{number}", "word ".repeat(40));
        explained(&format!("Option{number}"), &text, None)
    });
    let part = Part {
        question: format!("First {}last?", "word ".repeat(120)),
        options: options.collect(),
        multiple: false,
    };
    Question::new(QuestionId(7), vec![part])
}

#[test]
fn everything_can_be_read_in_every_size_and_the_current_option_is_visible() {
    for (width, height) in SIZES {
        let mut app = asking(long());
        let shown = sized(&app, width, height);
        assert!(shown.contains("First"), "{shown}");
        let mut seen = String::new();
        for number in 1..=8 {
            let shown = sized(&app, width, height);
            let title = format!("\u{25b8} {number}   Option{number}");
            assert!(shown.contains(&title), "{title} in\n{shown}");
            assert!(shown.contains("enter Send"), "{shown}");
            seen += &shown;
            loop {
                let position = |app: &App| {
                    let choice = &app.choosing().unwrap().choice;
                    (choice.question_scroll.get(), choice.option_scroll.get())
                };
                let before = position(&app);
                key(&mut app, KeyCode::PageDown);
                if before == position(&app) {
                    break;
                }
                seen += &sized(&app, width, height);
            }
            assert!(seen.contains("last?"), "{width}x{height}");
            let end = format!("end{number}");
            assert!(seen.contains(&end), "{end} at {width}x{height}");
            key(&mut app, KeyCode::Down);
        }
        let shown = sized(&app, width, height);
        assert!(shown.contains("\u{25b8} 9   Write my own"), "{shown}");
        key(&mut app, KeyCode::Enter);
        assert!(sized(&app, width, height).contains("Your answer"));
    }
}

#[test]
fn an_old_question_with_many_options_can_be_answered() {
    let titles: Vec<_> = (1..=20).map(|number| format!("Option{number}.")).collect();
    let titles: Vec<_> = titles.iter().map(String::as_str).collect();
    let mut app = asking(question(7, "Which one?", &titles));
    for _ in 1..15 {
        key(&mut app, KeyCode::Down);
    }
    assert!(sized(&app, 80, 24).contains("Option15."));
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        sent(7, vec![Answer::option(15)])
    );
}

#[test]
fn the_list_is_readable_in_every_state() {
    let mut overview = asking(several());
    for _ in 0..3 {
        key(&mut overview, KeyCode::Right);
    }
    let mut over = asking(simple());
    change(&mut over, AssignmentState::Running, None);
    let mut chosen = asking(several());
    press(&mut chosen, '2');
    for app in [overview, over, chosen, asking(long())] {
        for (width, height) in SIZES {
            for row in cells(&app, width, height) {
                for cell in row
                    .iter()
                    .filter(|cell| !" \u{2500}".contains(cell.symbol()))
                {
                    // Scrollbars, bars and edges are no text.
                    let is_text = cell.symbol().chars().all(|c| c.is_alphanumeric());
                    if is_text && cell.bg != theme::BACKGROUND {
                        let theme = &theme::built_in()[0];
                        let contrast = contrast(theme.color(cell.fg), theme.color(cell.bg));
                        assert!(contrast >= 4.4, "{cell:?}: {contrast}");
                    }
                }
            }
        }
    }
}

#[test]
fn keys_that_lead_elsewhere_close_the_list_and_others_do_nothing() {
    for (code, stays) in [
        (KeyCode::Char('a'), true),
        (KeyCode::Char('r'), true),
        (KeyCode::Char('p'), true),
        (KeyCode::Char('x'), true),
        (KeyCode::Char('m'), false),
        (KeyCode::Char('b'), false),
        (KeyCode::Char('g'), false),
    ] {
        let mut app = asking(simple());
        assert_eq!(key(&mut app, code), []);
        assert_eq!(app.choosing().is_some(), stays, "{code:?}");
    }
}

#[test]
fn other_work_is_answered_with_the_list_too() {
    let mut other = assignment(5, AssignmentState::NeedsInput);
    other.question = Some(simple());
    let mut app = working(vec![other]);
    press(&mut app, 'a');
    assert!(app.choosing().is_some());
    assert_eq!(app.view(), View::Output);
    let shown = sized(&app, 200, 60);
    assert_eq!(shown.matches("Which one?").count(), 1, "{shown}");
}

#[test]
fn a_line_divides_a_cut_question_from_its_options() {
    let long = "It has many words. ".repeat(40);
    let options = [long.as_str(), "right"];
    let app = asking(question(7, &long, &options));
    let is_line = |shown: &str| shown.contains(&"\u{2500}".repeat(20) as &str);
    let has_line = |app: &App, (width, height)| {
        // Titles of panes have lines, too, but not next to the bar of the decision.
        let shown = sized(app, width, height);
        shown
            .lines()
            .filter_map(|line| line.split_once('\u{258c}'))
            .any(|(_, inside)| is_line(inside))
    };
    assert!(has_line(&app, (80, 24)), "{}", sized(&app, 80, 24));
    assert!(!has_line(&asking(simple()), (80, 24)));
}

#[test]
fn the_question_can_be_copied_and_the_options_stay_buttons() {
    let mut app = asking(question(7, "Run cargo first?", &["Yes please", "No"]));
    let find = |app: &App, text: &str| {
        let rows = cells(app, LARGE.0, LARGE.1);
        let found = rows.iter().enumerate().find_map(|(row, cells)| {
            let line: Vec<_> = cells.iter().map(|cell| cell.symbol()).collect();
            let wanted: Vec<_> = text.chars().map(String::from).collect();
            let column = line.windows(wanted.len()).position(|part| part == wanted)?;
            Some((column as u16, row as u16))
        });
        found.unwrap_or_else(|| panic!("{text} is missing"))
    };
    let button = MouseButton::Left;
    let select = |app: &mut App, text: &str| {
        let (column, row) = find(app, text);
        let end = (column + 4, row);
        app.update(at((column, row), MouseEventKind::Down(button)));
        app.update(at(end, MouseEventKind::Drag(button)));
        app.update(at(end, MouseEventKind::Up(button)))
    };
    let copied = Action::Copy("cargo".into());
    assert_eq!(select(&mut app, "cargo"), [copied]);
    assert!(app.choosing().is_some());

    // A drag that begins on an option neither copies nor chooses.
    assert_eq!(select(&mut app, "Yes please"), []);
    assert!(!app.has_choice(ID));
}

/// The planner asks this as message 5, while the user looks at task 1.
fn planner_asks() -> App {
    let mut app = planned_work(&[AssignmentState::Running]);
    choose(&mut app, ID);
    let first = Option_ {
        title: "SQLite".into(),
        explanation: Some("One file.".into()),
        recommendation: Some("It is simple.".into()),
    };
    let part = Part {
        question: "Where do we **store** orders?".into(),
        options: vec![Option_::new("Postgres"), first],
        multiple: false,
    };
    says(&mut app, 4, Speaker::User, "Build a shop");
    let message = ChatMessage {
        id: 5,
        speaker: Speaker::Planner,
        text: "not shown".into(),
        at: 0,
        asks: vec![part.clone()],
        closes: None,
        settled_by: None,
        agent: None,
        revision: None,
        images: Vec::new(),
        is_unfinished: false,
        for_architect: false,
    };
    event(&mut app, Event::Chat { message });
    let questions = vec![Question::new(QuestionId(5), vec![part])];
    event(&mut app, Event::QuestionsChanged { questions });
    app
}

fn closed(app: &mut App, id: i64, speaker: Speaker, text: &str) {
    let message = ChatMessage {
        id,
        speaker,
        text: text.into(),
        at: 0,
        asks: Vec::new(),
        closes: Some(QuestionId(5)),
        settled_by: None,
        agent: None,
        revision: None,
        images: Vec::new(),
        is_unfinished: false,
        for_architect: false,
    };
    event(app, Event::Chat { message });
    let questions = Vec::new();
    event(app, Event::QuestionsChanged { questions });
}

const WIDE: (u16, u16) = (200, 60);
const NAME: &str = "? Planner: Where do we store orders?";

#[test]
fn a_question_of_the_planner_waits_until_it_is_answered_from_the_list() {
    let mut app = planner_asks();
    let shown = sized(&app, WIDE.0, WIDE.1);
    assert!(shown.contains(NAME), "{shown}");
    press(&mut app, 'o');
    let shown = sized(&app, WIDE.0, WIDE.1);
    assert!(
        shown.contains("The planner recommends: It is simple."),
        "{shown}"
    );
    // The list keeps the choice, and the question still waits.
    key(&mut app, KeyCode::Char('1'));
    key(&mut app, KeyCode::Esc);
    assert!(app.choosing().is_none() && app.has_unsent());
    let shown = sized(&app, WIDE.0, WIDE.1);
    for text in [NAME, "a Answer", "x Dismiss", "not sent it"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.view(), View::Output, "the work is shown again");
    assert_eq!(app.decisions().len(), 1);

    press(&mut app, 'o');
    key(&mut app, KeyCode::Char('2'));
    let answer = Command::AnswerPlanner {
        path: "/work/demo".into(),
        question: QuestionId(5),
        answers: vec![Answer::option(2)],
    };
    assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(answer)]);
    closed(&mut app, 6, Speaker::User, "SQLite");
    assert!(app.decisions().is_empty() && !app.has_unsent());
    assert_eq!(app.notice, None);
    let shown = sized(&app, WIDE.0, WIDE.1);
    assert!(shown.contains("The planner reads it"), "{shown}");
}

#[test]
fn a_question_of_the_planner_can_be_dismissed_and_skipped() {
    let mut app = planner_asks();
    let mut other = assignment(ID.0, AssignmentState::NeedsInput);
    other.question = Some(simple());
    event(&mut app, Event::AssignmentChanged { assignment: other });
    press(&mut app, 'o');
    press(&mut app, 'o');
    let work = Asked::Worker(ID, QuestionId(7));
    assert_eq!(app.choosing().unwrap().asked, work, "o goes to the next");
    press(&mut app, 'o');
    key(&mut app, KeyCode::Esc);
    press(&mut app, 'x');
    let dismiss = Command::DismissQuestion {
        path: "/work/demo".into(),
        question: QuestionId(5),
    };
    assert_eq!(press(&mut app, 'y'), [Action::Send(dismiss)]);
}

#[test]
fn a_question_that_is_over_closes_the_list_but_not_the_text_box() {
    let mut app = planner_asks();
    press(&mut app, 'o');
    closed(&mut app, 6, Speaker::Event, "The planner withdrew it");
    assert!(app.choosing().is_none() && app.after.is_none());
    assert_eq!(app.notice.as_deref(), Some(OVER));
    assert_eq!(key(&mut app, KeyCode::Enter), []);

    let mut app = planner_asks();
    press(&mut app, 'o');
    key(&mut app, KeyCode::Char('3'));
    paste(&mut app, "A file");
    closed(&mut app, 6, Speaker::Event, "The planner withdrew it");
    assert_eq!(app.form.as_ref().unwrap().over, Some(OVER));
    assert_eq!(key(&mut app, KeyCode::Enter), [], "it is not sent");
    key(&mut app, KeyCode::Esc);
    assert!(app.form.is_none() && app.choosing().is_none());
    assert!(app.notice.as_ref().unwrap().contains("A file"));
    assert_eq!(app.view(), View::Output);
}

#[test]
fn a_question_without_options_opens_the_text_box_below_it() {
    let mut app = planner_asks();
    let parts = vec![Part::new("What is its name?", &[])];
    let questions = vec![Question::new(QuestionId(8), parts)];
    event(&mut app, Event::QuestionsChanged { questions });
    press(&mut app, 'o');
    for size in [(80, 24), LARGE, WIDE] {
        let row = find(&app, size, " Your answer for ").1;
        let shown = texts(&cells(&app, size.0, size.1));
        assert!(shown[row - 2].contains("What is its name?"), "{shown:#?}");
        assert!(!sized(&app, size.0, size.1).contains("Write my"));
    }
    paste(&mut app, "Shop");
    let answer = Command::AnswerPlanner {
        path: "/work/demo".into(),
        question: QuestionId(8),
        answers: vec![Answer::own("Shop")],
    };
    assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(answer)]);
}

#[test]
fn the_conversation_has_the_question_and_later_the_answer() {
    let mut app = planner_asks();
    let shown = sized(&app, WIDE.0, WIDE.1);
    assert!(!shown.contains("not shown"), "{shown}");
    for text in [
        "Where do we store orders?",
        "1 Postgres",
        "2 SQLite \u{2605}",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    assert!(!shown.contains("One file."), "it is short:\n{shown}");
    click_text(&mut app, WIDE, "1 Postgres");
    let asked = Asked::Planner(QuestionId(5));
    assert_eq!(app.choosing().unwrap().asked, asked);
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Esc);

    // Something else was said before the answer, so it says what it is about.
    let mut later = planner_asks();
    says(&mut later, 6, Speaker::Planner, "I go on.");
    closed(&mut later, 7, Speaker::User, "SQLite\nComment: Now");
    closed(&mut app, 6, Speaker::User, "SQLite\nComment: Now");
    for (app, names_it) in [(&mut app, false), (&mut later, true)] {
        let shown = sized(app, WIDE.0, WIDE.1);
        assert!(shown.contains("Comment: Now"), "{shown}");
        let name = "To: Where do we store orders?";
        assert_eq!(shown.contains(name), names_it, "{shown}");
        assert!(!shown.contains(" Answer "), "{shown}");
        click_text(app, WIDE, "1 Postgres");
        assert!(app.choosing().is_none(), "it is over");
    }
}

fn recommends(agent: &str, answers: Vec<Answer>) -> Recommendation {
    Recommendation {
        agent: agent.into(),
        at: 0,
        advice: Advice {
            answers,
            reason: "It is *small*.".into(),
            ..Advice::default()
        },
    }
}

#[test]
fn what_a_connected_agent_recommends_appears_and_keeps_what_the_user_chose_or_writes() {
    let mut app = asking(simple());
    key(&mut app, KeyCode::Char('1'));
    key(&mut app, KeyCode::Char('c'));
    paste(&mut app, "My comment");
    let mut asked = simple();
    asked.from_connected = vec![
        recommends("*Codex*", vec![Answer::option(2)]),
        recommends("", vec![Answer::own("both")]),
    ];
    change(&mut app, AssignmentState::NeedsInput, Some(asked));

    let label = "\u{2606} *Codex*, a connected agent, recommends:";
    let (_, option) = find(&app, LARGE, "right");
    let (column, row) = find(&app, LARGE, label);
    assert_eq!(row, option + 1, "it is about this option");
    let rows = cells(&app, LARGE.0, LARGE.1);
    assert_eq!(rows[row][column].fg, theme::AGENT);
    let shown = sized(&app, LARGE.0, LARGE.1);
    for text in [
        "A connected agent recommends: both",
        "Why: It is small.",
        "My comment",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    assert!(
        !shown.contains('\u{2605}'),
        "it is not from the worker or the planner"
    );
    let choice = &app.choosing().unwrap().choice;
    assert_eq!((choice.cursor(), choice.is_chosen(0)), (0, true));
    assert_eq!(app.form.as_ref().unwrap().editor.text(), "My comment");
}
