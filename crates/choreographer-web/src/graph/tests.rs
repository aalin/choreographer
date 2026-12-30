use super::*;
use choreographer_core::graph::TaskId;
use serde_json::json;

/// 1 is finished, 2 needs it, and 3 needs both.
fn plan() -> Plan {
    let task = |id: i64, needs: &[i64]| {
        json!({
            "id": id, "milestone": null, "title": format!("Task {id}"), "description": "",
            "specification": null, "depends_on": needs,
        })
    };
    let state = |id: i64, progress: &str| json!({ "task": id, "progress": progress, "readiness": "ready", "assignment": null });
    serde_json::from_value(json!({
        "revision": 1, "proposals": [],
        "graph": { "milestones": [], "tasks": [task(1, &[]), task(2, &[1]), task(3, &[1, 2])] },
        "states": [state(1, "satisfied"), state(2, "open"), state(3, "open")],
    }))
    .unwrap()
}

#[test]
fn the_page_gets_the_places_of_the_open_tasks_or_of_all() {
    let shown = |finished| {
        let graph = arrange(&plan(), finished);
        let boxes = graph.boxes.iter().map(|one| (one.task.0, one.column));
        let ways = graph.ways.iter().map(|way| (way.from.0, way.to[0].0));
        (boxes.collect::<Vec<_>>(), ways.collect::<Vec<_>>())
    };
    assert_eq!(shown(false), (vec![(2, 0), (3, 1)], vec![(2, 3)]));
    // That 3 also needs 1 follows from the others.
    let all = (vec![(1, 0), (2, 1), (3, 2)], vec![(1, 2), (2, 3)]);
    assert_eq!(shown(true), all);
}

#[test]
fn the_mark_changes_only_with_the_arrangement() {
    let before = mark(&plan());
    let mut same = plan();
    same.revision = 2;
    same.graph.tasks[1].title = "Another title".into();
    same.states[1].progress = Progress::Assigned;
    assert_eq!(mark(&same), before);

    let mut finished = plan();
    finished.states[1].progress = Progress::Satisfied;
    assert_ne!(mark(&finished), before);
    let mut connected = plan();
    connected.graph.tasks[2].depends_on = [TaskId(1)].into();
    assert_ne!(mark(&connected), before);
}
