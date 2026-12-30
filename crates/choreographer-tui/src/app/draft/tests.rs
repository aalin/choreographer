use crate::app::ideas::tests::{act, click, ideas, shown, summary};
use crate::app::tests::{event, plan, press, project, respond};
use crate::app::{Action, App, Kind, Selection};
use crate::view::tests::{click_text, sized};
use choreographer_core::graph::{Edit, Reference, TaskId};
use choreographer_core::idea::{Draft, Idea as Whole, IdeaId, IdeaState, IdeaSummary};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Command, Event, Reply};
use ratatui::crossterm::event::KeyCode;

const IDEA: IdeaId = IdeaId(2);
const SMALL: (u16, u16) = (80, 24);

fn task(key: &str, title: &str, depends_on: &[Reference]) -> Edit {
    Edit::AddTask {
        key: key.into(),
        milestone: None,
        title: title.into(),
        description: format!("Do it: {title}."),
        depends_on: depends_on.to_vec(),
    }
}

fn key(key: &str) -> Reference {
    Reference::Key(key.into())
}

/// The second task needs the first one and one of the plan.
fn two() -> Vec<Edit> {
    let needs = [key("k-store"), Reference::Id(1)];
    vec![
        task("k-store", "Store coupons", &[]),
        task("k-take", "Take a coupon off", &needs),
    ]
}

fn drafts(app: &mut App, edits: Vec<Edit>) {
    let misfit = None;
    let draft = Draft { edits, misfit };
    event(app, Event::IdeaDraftChanged { idea: IDEA, draft });
}

/// An open idea with a draft, and a plan with task 1.
fn drafted() -> App {
    let mut app = ideas();
    event(&mut app, Event::PlanChanged { plan: plan(7) });
    act(&mut app, KeyCode::Char('i'));
    drafts(&mut app, two());
    app
}

fn accepts(app: &App, draft: Vec<Edit>) -> [Action; 1] {
    let path = app.path.clone();
    let idea = IDEA;
    [Action::Send(Command::PlanIdea { path, idea, draft })]
}

#[test]
fn the_draft_that_was_shown_is_put_into_the_plan() {
    let mut app = drafted();
    // The hint about instructions has the same key, but nobody sees it.
    let mut lacking = project(ProjectState::Active);
    lacking.lacks_instructions = true;
    event(&mut app, Event::ProjectChanged { project: lacking });
    shown(&app);
    assert_eq!(press(&mut app, 'A'), []);
    let screen = shown(&app);
    assert!(screen.contains("adds 2 tasks"), "{screen}");
    assert_eq!(press(&mut app, 'y'), accepts(&app, two()));

    assert_eq!(click(&mut app, "Put into the plan"), []);
    let clicked = click(&mut app, "Yes, put it into the plan");
    assert_eq!(clicked, accepts(&app, two()));
    let message = "the draft has changed".into();
    respond(&mut app, 9, Reply::Error { message });
    let screen = shown(&app);
    assert!(screen.contains("the draft has changed") && screen.contains("Store coupons"));

    press(&mut app, 'A');
    drafts(&mut app, vec![task("k-store", "Another one", &[])]);
    assert_eq!(app.confirming, None);
    assert!(shown(&app).contains("The draft has changed"));
    assert_eq!(press(&mut app, 'y'), []);
}

#[test]
fn a_finished_draft_needs_the_user_until_it_is_planned() {
    let mut app = ideas();
    let mut idea = summary(IDEA.0, "Export");
    let mut kinds = |change: &dyn Fn(&mut IdeaSummary)| {
        change(&mut idea);
        let idea = idea.clone();
        event(&mut app, Event::IdeaChanged { idea });
        let decisions = app.decisions().into_iter();
        let kinds: Vec<_> = decisions.map(|one| one.kind).collect();
        assert_eq!(app.ideas.waiting(), kinds.len());
        kinds
    };
    assert_eq!(kinds(&|_| {}), []);
    let working = |idea: &mut IdeaSummary| (idea.has_draft, idea.is_working) = (true, true);
    assert_eq!(kinds(&working), []);
    assert_eq!(kinds(&|idea| idea.is_working = false), [Kind::IdeaDraft]);
    assert_eq!(kinds(&|idea| idea.open_questions = 1), [Kind::IdeaQuestion]);
    assert_eq!(kinds(&|idea| idea.open_questions = 0), [Kind::IdeaDraft]);
    assert_eq!(kinds(&|idea| idea.state = IdeaState::Closed), []);
    assert_eq!(
        kinds(&|idea| idea.state = IdeaState::Open),
        [Kind::IdeaDraft]
    );
    let planned = |idea: &mut IdeaSummary| {
        (idea.has_draft, idea.state) = (false, IdeaState::Planned);
    };
    assert_eq!(kinds(&planned), []);
}

#[test]
fn needs_you_leads_to_the_draft_of_an_idea() {
    for size in [(120, 40), SMALL] {
        for uses_mouse in [false, true] {
            let mut app = ideas();
            event(&mut app, Event::PlanChanged { plan: plan(7) });
            let mut idea = summary(IDEA.0, "Export");
            idea.has_draft = true;
            event(&mut app, Event::IdeaChanged { idea: idea.clone() });
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("NEEDS YOU"), "{screen}");
            let actions = match uses_mouse {
                true => click_text(&mut app, size, "\u{25c6} Draft: Export"),
                false => press(&mut app, 'o'),
            };
            let reads = |one: &Action| matches!(one, Action::Send(Command::ReadIdea { idea, .. }) if *idea == IDEA);
            assert!(actions.iter().any(reads), "{actions:?}");
            app.ideas.requested(Some(100));
            let whole = Whole {
                summary: idea,
                messages: Vec::new(),
                questions: Vec::new(),
                decisions: Vec::new(),
                draft: Draft {
                    edits: two(),
                    misfit: None,
                },
                agent_now: None,
                agent_text: String::new(),
            };
            respond(&mut app, 100, Reply::Idea(Box::new(whole)));
            sized(&app, size.0, size.1);
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("Store coupons"), "{screen}");
            assert_eq!(app.confirming, None);

            // It is known now, and leads there again from the conversation.
            if size == SMALL {
                press(&mut app, 'v');
                assert!(!sized(&app, size.0, size.1).contains("Store coupons"));
            }
            press(&mut app, 'i');
            press(&mut app, 'o');
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains("Store coupons"), "{screen}");
        }
    }
}

#[test]
fn a_draft_names_its_own_tasks_and_those_of_the_plan() {
    let mut app = drafted();
    let screen = shown(&app);
    for text in ["Draft 2 tasks", "2 Take a coupon off", "after 1 and #1"] {
        assert!(screen.contains(text), "{text} in\n{screen}");
    }
    assert!(!screen.contains("k-store"), "{screen}");

    // In a small window, it is behind the switch, and asking shows it.
    sized(&app, SMALL.0, SMALL.1);
    press(&mut app, 'A');
    press(&mut app, 'n');
    let screen = sized(&app, SMALL.0, SMALL.1);
    assert!(screen.contains("DRAFT 2 tasks"), "{screen}");
    click_text(&mut app, SMALL, "v Conversation");
    let screen = sized(&app, SMALL.0, SMALL.1);
    assert!(screen.contains("v Draft 2") && !screen.contains("Store coupons"));
}

#[test]
fn only_what_an_update_changed_is_marked() {
    let mut app = drafted();
    let edits = |last: Edit| vec![two().remove(0), last];
    assert!(!shown(&app).contains("(new)"), "a first draft has no marks");
    press(&mut app, 'm');
    app.update(crate::app::Message::Paste("Smaller".into()));
    app.update(crate::app::Message::Key(KeyCode::Enter.into()));

    // The order of the dependencies means nothing.
    let same = [Reference::Id(1), key("k-store")];
    drafts(&mut app, edits(task("k-take", "Take a coupon off", &same)));
    let screen = shown(&app);
    assert!(!screen.contains("(changed)"), "{screen}");

    drafts(&mut app, edits(task("k-take", "Take it off", &same)));
    let screen = shown(&app);
    assert!(screen.contains("Take it off (changed)"), "{screen}");
    assert_eq!(screen.matches("(changed)").count(), 1, "{screen}");

    drafts(&mut app, edits(task("k-show", "Show it", &[])));
    let screen = shown(&app);
    assert!(screen.contains("Show it (new)"), "{screen}");
    assert!(screen.contains("Take a coupon off (removed)"), "{screen}");
    assert!(!screen.contains("Store coupons ("), "{screen}");
}

#[test]
fn a_draft_that_does_not_fit_any_more_cannot_be_accepted() {
    let mut app = drafted();
    press(&mut app, 'A');
    let mut without = plan(7);
    without.graph.tasks.clear();
    without.states.clear();
    event(&mut app, Event::PlanChanged { plan: without });
    assert_eq!(app.confirming, None);
    let screen = shown(&app);
    for text in ["It does not fit the plan", "Ask the agent for a new draft"] {
        assert!(screen.contains(text), "{text} in\n{screen}");
    }
    let misfit = "task 2 of the draft depends on #1, which does not exist";
    assert_eq!(
        app.ideas.chosen().unwrap().drafted.misfit.as_deref(),
        Some(misfit)
    );
    assert!(!screen.contains("Put into the plan"), "{screen}");
    press(&mut app, 'A');
    assert_eq!(app.confirming, None);
    assert!(app.notice.as_ref().unwrap().contains(misfit));

    event(&mut app, Event::PlanChanged { plan: plan(7) });
    assert!(shown(&app).contains("Put into the plan"));
}

#[test]
fn the_tasks_of_an_idea_lead_to_their_details() {
    for by_key in [false, true] {
        let mut app = drafted();
        drafts(&mut app, Vec::new());
        let mut idea = summary(IDEA.0, "Export");
        idea.state = IdeaState::Planned;
        event(&mut app, Event::IdeaChanged { idea });
        let mut plan = plan(7);
        plan.graph.tasks[0].idea = Some(IDEA);
        event(&mut app, Event::PlanChanged { plan });
        let screen = shown(&app);
        for text in ["In the plan 1 task", "#1 Base", "Its tasks are in the plan"] {
            assert!(screen.contains(text), "{text} in\n{screen}");
        }
        if by_key {
            press(&mut app, 'L');
            shown(&app);
            app.update(crate::app::Message::Key(KeyCode::Enter.into()));
        } else {
            click(&mut app, "Base");
        }
        assert!(!app.ideas.is_open());
        assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
        let screen = shown(&app);
        assert!(screen.contains("About Base"), "{screen}");
    }
}
