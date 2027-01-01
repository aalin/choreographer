use super::*;
use crate::app::Message;
use crate::app::ideas::tests::{act, ideas, summary};
use crate::app::tests::{NOW, event, opened, press, project, says};
use crate::theme;
use crate::view::tests::{button, cells, click_at, sized, texts};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, PlannerNow, Reply, Speaker};

const SIZES: [(u16, u16); 3] = [(200, 50), (120, 40), (80, 24)];
const SINCE: i64 = NOW - 72_000;

/// Says that the planner has asked the architect, or an idea if there is one.
fn asks(app: &mut App, idea: Option<IdeaId>, state: ProjectState, since: Option<i64>) {
    let mut project = project(state);
    if let Some(id) = idea {
        let mut idea = summary(id.0, "Coupons");
        idea.changed_at = NOW;
        idea.architect_since = since;
        event(app, Event::IdeaChanged { idea });
    } else {
        project.architect_since = since;
    }
    event(app, Event::ProjectChanged { project });
}

/// The conversation with the planner, and the one about an idea, each while its architect is asked.
fn both() -> [(App, Option<IdeaId>); 2] {
    let mut planner = opened(ProjectState::Active, &[]);
    says(&mut planner, 1, Speaker::User, "Plan trains");
    press(&mut planner, '3');
    let mut discussed = ideas();
    sized(&discussed, 200, 50);
    press(&mut discussed, 'i');
    discussed.ideas.top.set(0);
    act(&mut discussed, KeyCode::Down);
    let id = discussed.ideas.chosen_id();
    assert!(id.is_some());
    [(planner, None), (discussed, id)].map(|(mut app, idea)| {
        asks(&mut app, idea, ProjectState::Active, Some(SINCE));
        (app, idea)
    })
}

#[test]
fn both_conversations_say_that_the_architect_is_asked() {
    for (mut app, idea) in both() {
        let screen = sized(&app, 120, 40);
        let text = "The architect is thinking, 1m 12s";
        assert!(screen.contains(text), "{screen}");
        assert!(app.shows_running(), "the time goes on");
        if idea.is_some() {
            assert!(screen.contains("\u{25cf} asks architect"), "{screen}");
            assert_eq!(app.ideas.waiting(), 0);
        }
        // A paused project finishes an answer, but a question that has not started waits.
        for state in [ProjectState::Paused, ProjectState::Stopped] {
            asks(&mut app, idea, state, Some(SINCE));
            let screen = sized(&app, 120, 40);
            assert!(screen.contains("Waiting for the architect, 1m 12s"));
            assert!(!screen.contains("is thinking"), "{screen}");
        }
        asks(&mut app, idea, ProjectState::Active, None);
        assert!(!sized(&app, 120, 40).contains("the architect"));
    }
}

#[test]
fn the_planner_can_work_at_the_same_time() {
    let [(mut app, _), _] = both();
    let mut project = project(ProjectState::Active);
    project.planning = true;
    project.architect_since = Some(SINCE);
    event(&mut app, Event::ProjectChanged { project });
    let now = PlannerNow {
        running: None,
        since: NOW,
    };
    event(&mut app, Event::PlannerNow { now });
    let screen = sized(&app, 120, 40);
    assert!(screen.contains("Thinking, 0s") && screen.contains("The architect is thinking"));
    let text = "Some words".into();
    event(&mut app, Event::PlannerText { from: 0, text });
    let screen = sized(&app, 120, 40);
    assert!(screen.contains("Some words") && screen.contains("The architect is thinking"));
}

#[test]
fn key_and_button_ask_before_the_architect_is_stopped() {
    for size in SIZES {
        for with_mouse in [false, true] {
            for (mut app, idea) in both() {
                if size.0 < 100 && idea.is_some() {
                    sized(&app, size.0, size.1);
                    act(&mut app, KeyCode::Enter);
                }
                let (column, _, row) = button(&app, size, " K Stop ");
                let actions = match with_mouse {
                    true => click_at(&mut app, column, row),
                    false => press(&mut app, 'K'),
                };
                assert!(actions.is_empty());
                let screen = sized(&app, size.0, size.1);
                assert!(screen.contains("Stop the architect?"), "{screen}");
                let mut late = press(&mut app, 'n');
                assert!(late.is_empty() && app.confirming.is_none());

                press(&mut app, 'K');
                let path = "/work/demo".into();
                let stop = Command::StopArchitect { path, idea };
                assert_eq!(press(&mut app, 'y'), [Action::Send(stop)]);

                // It has answered meanwhile, and maybe there is another question.
                for since in [None, Some(NOW)] {
                    asks(&mut app, idea, ProjectState::Active, Some(SINCE));
                    press(&mut app, 'K');
                    asks(&mut app, idea, ProjectState::Active, since);
                    late = press(&mut app, 'y');
                    assert!(late.is_empty() && app.notice.is_some());
                }
            }
        }
    }
}

#[test]
fn the_list_of_what_happens_now_has_the_architect() {
    let [(mut app, _), (mut discussed, idea)] = both();
    let rows = cells(&app, 120, 40);
    let lines = texts(&rows);
    let row = lines
        .iter()
        .position(|row| row.contains("Architect: thinks"));
    let row = row.unwrap_or_else(|| panic!("{lines:#?}"));
    let name = rows[row].iter().position(|cell| cell.symbol() == "A");
    let name = name.unwrap();
    assert_eq!(rows[row][name].fg, theme::ARCHITECT);
    assert!(!lines.concat().contains("Nothing runs"));
    press(&mut app, '1');
    sized(&app, 120, 40);
    click_at(&mut app, name as u16, row as u16);
    assert_eq!(app.panes.focused(), Pane::Planner);

    // That of an idea has no row, but it runs.
    let screen = sized(&discussed, 120, 40);
    assert!(screen.contains("No task runs") && !screen.contains("Nothing runs"));
    asks(&mut discussed, idea, ProjectState::Active, None);
    assert!(sized(&discussed, 120, 40).contains("Nothing runs"));
}

#[test]
fn a_question_to_the_architect_says_who_asks_whom() {
    let mut app = opened(ProjectState::Active, &[]);
    says(&mut app, 1, Speaker::Planner, "I ask for advice.");
    says(&mut app, 2, Speaker::Planner, "Rails first?");
    let mut message = app.chat.messages[1].clone();
    message.for_architect = true;
    event(&mut app, Event::Chat { message });
    says(&mut app, 3, Speaker::Architect, "Stations first.");
    let screen = sized(&app, 120, 40);
    let place = |text: &str| screen.find(text).unwrap_or_else(|| panic!("{screen}"));
    let title = place("Planner asks the architect");
    assert!(place("I ask for advice.") < title && title < place("Rails first?"));
    assert!(place("Rails first?") < place("Architect  "));
}

fn write(app: &mut App, text: &str) -> Vec<Action> {
    press(app, 'm');
    app.update(Message::Paste(text.into()));
    app.update(Message::Key(KeyCode::Enter.into()))
}

#[test]
fn the_box_shows_who_gets_the_message_while_the_user_writes() {
    for (mut app, idea) in both() {
        asks(&mut app, idea, ProjectState::Active, None);
        let [invites, title] = match idea {
            Some(_) => [
                "Write about this idea or to @architect",
                "Write about this idea ",
            ],
            None => ["Write to planner or @architect", "Write to the planner "],
        };
        assert!(!sized(&app, 200, 50).contains("@architect"));
        app.has_architect = true;
        assert!(sized(&app, 120, 40).contains(invites));
        press(&mut app, 'm');
        assert!(sized(&app, 120, 40).contains(invites));
        app.update(Message::Paste("@architect".into()));
        for size in SIZES {
            let rows = cells(&app, size.0, size.1);
            let lines = texts(&rows);
            let found = lines.iter().enumerate();
            let mut found =
                found.filter_map(|(y, line)| Some((y, line.find("Ask the architect")?)));
            let (y, x) = found.next().unwrap_or_else(|| panic!("{lines:#?}"));
            let x = lines[y][..x].chars().count();
            assert_eq!(rows[y][x].bg, theme::ARCHITECT);
        }
        press(&mut app, 's');
        let screen = sized(&app, 200, 50);
        assert!(!screen.contains("Ask the architect") && screen.contains(title));

        // A paused project says who answers later.
        app.form.as_mut().unwrap().replace("@architect Good?");
        asks(&mut app, idea, ProjectState::Paused, None);
        assert!(sized(&app, 200, 50).contains("You can write, and the architect"));
    }
}

#[test]
fn a_message_that_the_architect_cannot_get_stays_in_the_box() {
    for (mut app, idea) in both() {
        // Another question waits.
        app.has_architect = true;
        assert!(write(&mut app, "@architect Good?").is_empty());
        assert!(
            app.notice
                .as_ref()
                .unwrap()
                .contains("still has a question")
        );
        asks(&mut app, idea, ProjectState::Active, None);
        app.has_architect = false;
        for size in SIZES {
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("There is no architect"), "{screen}");
            assert!(screen.contains("Good?"), "{screen}");
        }
        assert!(app.update(Message::Key(KeyCode::Enter.into())).is_empty());
        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("[roles.architect]"), "{notice}");
        assert_eq!(app.form.as_ref().unwrap().text(), "@architect Good?");
        // What the daemon says about this project counts before the settings for all.
        app.has_architect = true;
        app.project.as_mut().unwrap().has_architect = Some(false);
        assert!(app.update(Message::Key(KeyCode::Enter.into())).is_empty());
        app.has_architect = false;
        app.project.as_mut().unwrap().has_architect = Some(true);
        assert_eq!(app.update(Message::Key(KeyCode::Enter.into())).len(), 1);
    }
}

#[test]
fn a_question_of_the_user_has_a_title_and_nobody_goes_on_without_the_answer() {
    let mut app = opened(ProjectState::Active, &[]);
    app.has_architect = true;
    assert_eq!(write(&mut app, "@architect Rails first?").len(), 1);
    app.requested(Some(5));
    let screen = sized(&app, 120, 40);
    assert!(screen.contains("You ask the architect"), "{screen}");
    assert!(!screen.contains("@architect Rails"), "{screen}");
    let mut question = crate::app::ideas::tests::message(1, Speaker::User, "Rails first?");
    question.for_architect = true;
    event(&mut app, Event::Chat { message: question });
    assert!(app.chat.sent.is_empty(), "it is the same message");
    crate::app::tests::respond(&mut app, 5, Reply::Done);
    asks(&mut app, None, ProjectState::Active, Some(SINCE));
    let screen = sized(&app, 120, 40);
    assert!(screen.contains("You ask the architect"), "{screen}");
    assert!(screen.contains("The architect is thinking"), "{screen}");
    press(&mut app, 'K');
    let screen = sized(&app, 120, 40);
    assert!(screen.contains("Stop the architect?"), "{screen}");
    assert!(!screen.contains("goes on"), "{screen}");
}
