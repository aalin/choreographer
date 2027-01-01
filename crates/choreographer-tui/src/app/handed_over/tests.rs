use super::*;
use crate::app::ideas::tests::{act, ideas, summary};
use crate::app::tests::{NOW, event, opened, planned_work, press, proposing, question, says};
use crate::mouse::Target;
use crate::view::tests::{click_at, place_of, sized};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::HandedOver;
use choreographer_core::idea::IdeaId;
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Speaker};
use choreographer_core::question::QuestionId;

const SIZE: (u16, u16) = (120, 40);
const SINCE: i64 = NOW - 72_000;
const IDEA: IdeaId = IdeaId(1);
const QUESTION: QuestionId = QuestionId(7);
const WORK: AssignmentId = AssignmentId(11);

const PROPOSAL: Handed = Handed::Proposal(ProposalId(7));
const WORKER: Handed = Handed::Question(Asked::Worker(WORK, QUESTION));
const PLANNER: Handed = Handed::Question(Asked::Planner(QUESTION));
const OF_IDEA: Handed = Handed::Question(Asked::Idea(IDEA, QUESTION));
const ALL: [Handed; 4] = [PROPOSAL, WORKER, PLANNER, OF_IDEA];

fn deciding() -> Option<HandedOverState> {
    Some(HandedOverState::Deciding { since: SINCE })
}

fn left(advice: &str) -> Option<HandedOverState> {
    let advice = advice.into();
    Some(HandedOverState::LeftToUser { advice })
}

/// The daemon says what the architect does with it.
fn becomes(app: &mut App, what: Handed, state: Option<HandedOverState>) {
    let mut asked = question(QUESTION.0, "Which one?", &["Left", "Right"]);
    asked.handed_over = state.clone();
    match what {
        Handed::Proposal(proposal) => {
            let mut plan = app.plan.clone();
            let all = state.into_iter();
            plan.handed_over = all.map(|state| HandedOver { proposal, state }).collect();
            event(app, Event::PlanChanged { plan });
        }
        Handed::Question(Asked::Worker(..)) => {
            let mut assignment = app.assignments[0].clone();
            assignment.question = Some(asked);
            event(app, Event::AssignmentChanged { assignment });
        }
        Handed::Question(Asked::Planner(_)) => {
            let questions = vec![asked];
            event(app, Event::QuestionsChanged { questions });
        }
        Handed::Question(_) => {
            let mut idea = summary(IDEA.0, "Coupons");
            idea.open_questions = 1;
            idea.questions_with_architect = asked.with_architect_since().iter().count();
            let questions = vec![asked];
            event(
                app,
                Event::IdeaQuestionsChanged {
                    idea: IDEA,
                    questions,
                },
            );
            event(app, Event::IdeaChanged { idea });
        }
    }
}

/// The user sees it, and there is an architect.
fn showing(what: Handed) -> App {
    let mut app = match what {
        Handed::Proposal(_) => proposing(),
        Handed::Question(Asked::Worker(..)) => planned_work(&[AssignmentState::NeedsInput]),
        Handed::Question(Asked::Planner(_)) => opened(ProjectState::Active, &[]),
        Handed::Question(_) => ideas(),
    };
    app.has_architect = true;
    if what == OF_IDEA {
        sized(&app, SIZE.0, SIZE.1);
        act(&mut app, KeyCode::Char('i'));
        while app.ideas.chosen_id() != Some(IDEA) {
            act(&mut app, KeyCode::Down);
        }
    }
    becomes(&mut app, what, None);
    if what != OF_IDEA {
        press(&mut app, 'o');
        if app.choosing().is_some() {
            act(&mut app, KeyCode::Esc);
        }
    }
    app
}

fn hands_over(what: Handed) -> Action {
    let path = "/work/demo".into();
    let question = match what {
        Handed::Proposal(proposal) => {
            let revision = 4;
            return Action::Send(Command::HandOver { proposal, revision });
        }
        WORKER => AskedId::Worker(QUESTION),
        PLANNER => AskedId::Planner(QUESTION),
        _ => AskedId::Idea(QUESTION),
    };
    Action::Send(Command::HandOverQuestion { path, question })
}

fn takes_back(what: Handed) -> Action {
    let path = "/work/demo".into();
    let idea = (what == OF_IDEA).then_some(IDEA);
    Action::Send(Command::StopArchitect { path, idea })
}

/// Presses the key, or clicks the button with this text.
fn use_button(app: &mut App, text: &str, with_mouse: bool) -> Vec<Action> {
    let screen = sized(app, SIZE.0, SIZE.1);
    assert!(screen.contains(&format!("J {text}")), "{screen}");
    let place = place_of(app, SIZE, Target::Key(KEY.into()));
    let (column, row) = place.expect("a button");
    match with_mouse {
        true => click_at(app, column, row),
        false => press(app, 'J'),
    }
}

#[test]
fn each_kind_is_left_to_the_architect_taken_back_and_left_to_it_again() {
    for what in ALL {
        for with_mouse in [false, true] {
            // In the place for decisions or the column of an idea, and in the open list of answers.
            for with_list in [false, true] {
                if with_list && what == PROPOSAL {
                    continue;
                }
                let mut app = showing(what);
                if with_list {
                    press(&mut app, 'a');
                    assert!(app.choosing().is_some(), "{what:?}");
                    press(&mut app, '2');
                }
                let needs_you = |app: &App| app.decisions().len();
                assert_eq!(needs_you(&app), 1, "{what:?}");
                for _ in 0..2 {
                    let sent = use_button(&mut app, HAND_OVER, with_mouse);
                    assert_eq!(sent, [hands_over(what)]);
                    becomes(&mut app, what, deciding());
                    let screen = sized(&app, SIZE.0, SIZE.1);
                    assert!(
                        screen.contains("The architect decides this, 1m"),
                        "{screen}"
                    );
                    assert_eq!(needs_you(&app), 0, "{what:?}");
                    assert_eq!(app.ideas.waiting(), 0);

                    let sent = use_button(&mut app, TAKE_BACK, with_mouse);
                    assert_eq!(sent, [takes_back(what)]);
                    becomes(&mut app, what, None);
                    assert_eq!(needs_you(&app), 1, "{what:?}");
                }
                let kept = app.choosing().map(|kept| kept.choice.is_chosen(1));
                assert_eq!(kept, with_list.then_some(true), "{what:?}");
            }
        }
    }
}

#[test]
fn nothing_is_offered_without_an_architect() {
    for what in ALL {
        let mut app = showing(what);
        app.has_architect = false;
        for _ in 0..2 {
            let screen = sized(&app, SIZE.0, SIZE.1);
            assert!(!screen.contains(HAND_OVER), "{screen}");
            assert!(press(&mut app, 'J').is_empty() && app.confirming.is_none());
            press(&mut app, 'a');
        }
    }
    // Nor for a question that the planner looks at first.
    let mut app = showing(WORKER);
    let mut work = app.assignments[0].clone();
    work.question.as_mut().unwrap().waits_for = Respondent::Planner;
    event(&mut app, Event::AssignmentChanged { assignment: work });
    assert_eq!(app.architect_button(WORKER), None);
}

#[test]
fn it_asks_first_if_the_architect_has_something_else_there() {
    for what in ALL {
        let mut app = showing(what);
        becomes(&mut app, what, deciding());
        if what == OF_IDEA {
            let mut idea = summary(IDEA.0, "Coupons");
            (idea.open_questions, idea.questions_with_architect) = (2, 2);
            event(&mut app, Event::IdeaChanged { idea });
        } else {
            let mut project = app.project.clone().unwrap();
            project.architect_since = Some(SINCE);
            event(&mut app, Event::ProjectChanged { project });
        }
        assert!(press(&mut app, 'J').is_empty());
        let screen = sized(&app, SIZE.0, SIZE.1);
        assert!(screen.contains("something else"), "{screen}");
        assert!(press(&mut app, 'n').is_empty());
        press(&mut app, 'J');
        assert_eq!(press(&mut app, 'y'), [takes_back(what)]);

        // It has decided before the user answers.
        press(&mut app, 'J');
        becomes(&mut app, what, left("Ask somebody"));
        assert!(press(&mut app, 'y').is_empty() && app.notice.is_some());
    }
}

#[test]
fn long_advice_is_shown_and_leaves_room_for_the_answers() {
    let advice = format!("It depends on the budget. {}", "And so on. ".repeat(200));
    for what in ALL {
        let mut app = showing(what);
        becomes(&mut app, what, left(&advice));
        assert_eq!(app.decisions().len(), 1);
        for with_list in [false, true] {
            if with_list && what == PROPOSAL {
                continue;
            }
            if with_list {
                press(&mut app, 'a');
            }
            for size in [(120, 40), (120, 24)] {
                let screen = sized(&app, size.0, size.1);
                assert!(screen.contains(HAND_OVER), "{screen}");
                assert!(size.1 < 40 || screen.contains("budget."), "{screen}");
            }
        }
        let why = "The architect has failed.".into();
        becomes(&mut app, what, Some(HandedOverState::Failed { why }));
        let screen = sized(&app, SIZE.0, SIZE.1);
        assert!(screen.contains("The architect has failed."), "{screen}");
        assert!(screen.contains(HAND_OVER), "{screen}");
    }
}

#[test]
fn the_conversation_shows_the_whole_reason_of_a_decision() {
    let mut app = showing(PROPOSAL);
    let text = "The architect accepted proposal 7, because the user left the decision to it. The \
                graph is now at revision 5.\n\nIts reason: It is small.";
    says(&mut app, 1, Speaker::Event, text);
    let screen = sized(&app, SIZE.0, SIZE.1);
    assert!(screen.contains("It is small."), "{screen}");
}

#[test]
fn the_project_says_that_the_architect_works() {
    let mut app = showing(WORKER);
    becomes(&mut app, WORKER, deciding());
    let screen = sized(&app, SIZE.0, SIZE.1);
    assert!(screen.contains("Architect: decides"), "{screen}");
    assert!(!screen.contains("Nothing runs"), "{screen}");
    assert!(screen.contains("the architect decides"), "{screen}");
}
