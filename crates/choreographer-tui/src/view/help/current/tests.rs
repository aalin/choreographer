use super::super::{ANSWERS, DECISIONS, KEYS};
use super::*;
use crate::app::ideas::tests::ideas;
use crate::app::tests::{assignment, planned_work, press, proposing, reviewed, working};
use crate::app::usage::tests::sample;
use crate::view::tests::{planned, screens, sized};
use choreographer_core::assignment::AssignmentState::{
    Done, Failed, InReview, NeedsInput, Running,
};

const SIZE: (u16, u16) = (120, 40);

fn opened_with(mut app: App, keys: &str) -> App {
    sized(&app, SIZE.0, SIZE.1);
    for key in keys.chars() {
        press(&mut app, key);
        sized(&app, SIZE.0, SIZE.1);
    }
    app
}

fn single(key: &str) -> Vec<&str> {
    key.split([' ', ','])
        .filter(|key| !["", "or"].contains(key))
        .collect()
}

fn keys(app: &App) -> Vec<&'static str> {
    place(app).1.into_iter().map(|(key, _)| key).collect()
}

/// Where the complete help explains the keys of a place, besides what works in several places.
fn section(name: &str) -> &'static str {
    match name {
        "Board" => "Board",
        "Usage" | "Runs" | "Context" => "What tokens",
        "Ideas" => "Ideas",
        "Planner" => "The conversation",
        "Review" => "Review",
        "Changes so far" => "Changes so far",
        "Changes" => "Proposal",
        "Approach" => "Approach",
        _ => "Details",
    }
}

#[test]
fn the_complete_help_has_every_key_of_the_short_lists() {
    let mut apps = screens();
    let work = || planned_work(&[Running, NeedsInput, InReview, Failed, Done]);
    for keys in [
        "1", "1j", "1jj", "1jjj", "1jjjj", "2", "3", "g", "b", "2v", "2vv",
    ] {
        apps.push(opened_with(work(), keys));
    }
    apps.push(opened_with(reviewed(planned_work(&[InReview]), 11), "2"));
    for keys in ["", "g", "[", "s", "$"] {
        apps.push(opened_with(sample(), keys));
    }
    let mut used = opened_with(sample(), "j");
    used.update(crate::app::Message::Key(
        ratatui::crossterm::event::KeyCode::Enter.into(),
    ));
    apps.push(opened_with(used, ""));
    apps.push(opened_with(ideas(), "i"));
    apps.push(opened_with(planned(&[&[], &[1]]), "2"));
    apps.push(opened_with(proposing(), "o"));
    let mut names = std::collections::BTreeSet::new();
    for app in apps.iter().filter(|app| app.form.is_none()) {
        sized(app, SIZE.0, SIZE.1);
        let (name, listed) = place(app);
        assert!(listed.len() <= MOST, "{name}: {listed:?}");
        let always = ["Everywhere", "Panes", "Details", "Copy text"];
        let sections = KEYS.iter().filter(|(heading, _)| {
            // The keys for what the details show work from the other panes, too.
            let details = app.view().name();
            let wanted = [section(&name), section(&details)];
            let mut wanted = always.into_iter().chain(wanted);
            wanted.any(|start| heading.starts_with(start))
        });
        let sections = sections.chain([&DECISIONS, &ANSWERS]);
        let complete: Vec<_> = sections
            .flat_map(|(_, keys)| keys.iter().flat_map(|(key, _)| single(key)))
            .collect();
        for (key, text) in listed.into_iter().chain(everywhere(app)) {
            for key in single(key) {
                assert!(complete.contains(&key), "{key} ({text}) of {name}");
            }
        }
        names.insert(name);
    }
    for name in [
        "Tasks", "Output", "Review", "Graph", "Planner", "Board", "Usage", "Runs", "Ideas",
    ] {
        assert!(names.contains(name), "{name} is missing in {names:?}");
    }
}

#[test]
fn only_keys_that_work_now_are_listed() {
    let review = opened_with(reviewed(planned_work(&[InReview]), 11), "2");
    for key in ["a", "r", "x", "c", "f", "z", "esc"] {
        assert!(keys(&review).contains(&key), "{key} in {:?}", keys(&review));
    }
    let mut running = opened_with(planned_work(&[Running]), "1j2");
    let listed = keys(&running);
    let reviews = ["a", "r", "x", "z", "f"];
    assert!(
        !listed.iter().any(|key| reviews.contains(key)),
        "{listed:?}"
    );
    let pause = ("H", "pause the work on the task");
    assert!(place(&running).1.contains(&pause), "{:?}", place(&running));
    running.panes.focus(Pane::Planner);
    sized(&running, SIZE.0, SIZE.1);
    assert_eq!(place(&running).0, "Planner");
    // Dollars have no cached part.
    assert!(["c", "$"].iter().all(|key| keys(&sample()).contains(key)));
    let dollars = opened_with(sample(), "$");
    assert!(!keys(&dollars).contains(&"c"));
    // The line of finished tasks has keys of its own.
    let done = vec![assignment(1, Done), assignment(2, Running)];
    let done = opened_with(working(done), "1jj");
    assert!(done.focused_line().is_some());
    let show = ("enter, space", "show the finished tasks");
    assert_eq!(place(&done).1[0], show);
}
