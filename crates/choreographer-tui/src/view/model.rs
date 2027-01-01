//! The names of models, as short as they are clear.

use super::cut;
use crate::app::App;
use choreographer_core::assignment::Assignment;
use choreographer_core::usage::{Cost, RunKind, RunUsage};

/// Names that we cannot shorten are cut above this width.
const MAX: usize = 30;
/// How many models of earlier runs are named.
const EARLIER: usize = 2;

/// The model of the agent that works on something now.
pub fn of_running(work: &Assignment) -> Option<String> {
    let run = work.runs.last().filter(|run| run.cost == Cost::Running)?;
    name(run.model.as_deref()?)
}

/// The model of the planner's newest turn.
pub fn of_planner(app: &App) -> Option<String> {
    name(app.project.as_ref()?.planner_model.as_deref()?)
}

/// The model of the current or last run, and which others the runs before it used.
pub fn of_work(work: &Assignment) -> Option<String> {
    // A check or a merge has no agent, and neither has a run whose setup failed.
    let has_agent = |run: &&RunUsage| {
        !matches!(run.kind, RunKind::Check | RunKind::Merge) && run.cost != Cost::NoAgent
    };
    let mut runs = work.runs.iter().rev().filter(has_agent);
    let of_run = |run: &RunUsage| name(run.model.as_deref()?);
    let current = runs.next().and_then(of_run);
    let mut earlier: Vec<String> = Vec::new();
    for model in runs.filter_map(of_run) {
        if current.as_ref() != Some(&model) && !earlier.contains(&model) {
            earlier.push(model);
        }
    }
    let rest = earlier.len().saturating_sub(EARLIER);
    earlier.truncate(EARLIER);
    let mut earlier = earlier.join(", ");
    if rest > 0 {
        earlier += &format!(" and {rest} more");
    }
    match (current, earlier.is_empty()) {
        (Some(current), true) => Some(format!("Model: {current}")),
        (Some(current), false) => Some(format!("Model: {current}, earlier {earlier}")),
        (None, true) => None,
        (None, false) => Some(format!("Model of earlier runs: {earlier}")),
    }
}

/// A readable name, such as "Opus 5.6" for `claude-opus-5-6`. Names that do not follow this
/// pattern stay as they are. Returns nothing if nothing of it is visible.
pub fn name(model: &str) -> Option<String> {
    let model = model.replace(char::is_control, "");
    let model = model.trim();
    (!model.is_empty()).then(|| readable(model).unwrap_or_else(|| cut(model, MAX)))
}

fn readable(model: &str) -> Option<String> {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let rest = model.strip_prefix("claude-")?;
    let rest = match rest.rsplit_once(['-', '@']) {
        Some((rest, date)) if date.len() == 8 && is_number(date) => rest,
        _ => rest,
    };
    let parts: Vec<_> = rest.split('-').collect();
    // Older names have the version first, such as `claude-3-5-haiku`.
    let (family, version) = match parts.as_slice() {
        [family, version @ ..] if !is_number(family) => (family, version),
        [version @ .., family] => (family, version),
        [] => return None,
    };
    let is_version = |part: &&str| part.len() <= 2 && is_number(part);
    let fits = (1..=2).contains(&version.len())
        && version.iter().all(is_version)
        && (1..=12).contains(&family.len())
        && family.bytes().all(|b| b.is_ascii_lowercase());
    let (first, others) = family.split_at_checked(1).filter(|_| fits)?;
    let first = first.to_ascii_uppercase();
    Some(format!("{first}{others} {}", version.join(".")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{assignment, opened, press, working};
    use crate::view::tests::{sized, used};
    use choreographer_core::assignment::AssignmentState;
    use choreographer_core::project::ProjectState;

    #[test]
    fn names_that_follow_the_pattern_become_readable() {
        for (model, expected) in [
            ("claude-opus-5-6", "Opus 5.6"),
            ("claude-fable-5", "Fable 5"),
            ("claude-novel-10-12", "Novel 10.12"),
            ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("claude-sonnet-4-20250514", "Sonnet 4"),
            ("claude-sonnet-4-5@20250929", "Sonnet 4.5"),
            ("claude-3-5-haiku-20241022", "Haiku 3.5"),
            ("claude-opus-5-\u{1b}6", "Opus 5.6"),
            // These stay as they are.
            ("claude-opus", "claude-opus"),
            ("claude-2-1", "claude-2-1"),
            ("claude-opus-5-6-7", "claude-opus-5-6-7"),
            ("claude-opus-5-fast", "claude-opus-5-fast"),
            ("claude-opus-123", "claude-opus-123"),
            ("claude-", "claude-"),
            ("claude-\u{e9}t\u{e9}-5", "claude-\u{e9}t\u{e9}-5"),
            ("gpt-9", "gpt-9"),
            ("a\u{1b}[31m\nb", "a[31mb"),
        ] {
            assert_eq!(name(model).as_deref(), Some(expected));
        }
        assert_eq!(name(" \u{7}\n"), None);
        let long = name(&"\u{6a21}".repeat(500)).unwrap();
        assert!(ratatui::text::Span::raw(&long).width() <= MAX, "{long}");
        assert!(long.ends_with('\u{2026}'));
    }

    fn work(models: &[Option<&str>]) -> Assignment {
        let mut work = assignment(1, AssignmentState::Running);
        let runs = models.iter().map(|model| RunUsage {
            kind: RunKind::Work,
            cost: Cost::Unknown,
            model: model.map(str::to_owned),
            started_at: None,
            ended_at: None,
        });
        work.runs = runs.collect();
        work
    }

    #[test]
    fn other_models_of_earlier_runs_are_named_briefly() {
        let (a, b, c) = (Some("claude-a-1"), Some("claude-b-1"), Some("claude-c-1"));
        let dated = Some("claude-a-1-20260101");
        for (models, expected) in [
            (&[][..], None),
            (&[None, None], None),
            (&[a, dated, a], Some("Model: A 1")),
            (&[a, b, a, b], Some("Model: B 1, earlier A 1")),
            (&[None, a], Some("Model: A 1")),
            (&[a, None], Some("Model of earlier runs: A 1")),
            (
                &[Some("x"), a, b, c],
                Some("Model: C 1, earlier B 1, A 1 and 1 more"),
            ),
        ] {
            assert_eq!(of_work(&work(models)).as_deref(), expected);
        }
        // What has no agent does not hide the last one.
        let mut merged = work(&[a, None, None]);
        merged.runs[1].cost = Cost::NoAgent;
        (merged.runs[2].kind, merged.runs[2].cost) = (RunKind::Merge, Cost::Running);
        assert_eq!(of_work(&merged).as_deref(), Some("Model: A 1"));
        assert_eq!(of_running(&merged), None);
    }

    #[test]
    fn the_output_shows_the_model_with_and_without_costs() {
        let mut app = working(vec![work(&[Some("claude-opus-5-6")])]);
        let shown = sized(&app, 100, 20);
        assert!(shown.contains("There is no output yet"), "{shown}");
        assert!(shown.contains("Model: Opus 5.6"), "{shown}");
        app.output.show(["some text"]);
        assert!(sized(&app, 100, 20).contains("Model: Opus 5.6"));

        let mut app = used();
        app.output.show(["some text"]);
        assert!(!sized(&app, 100, 20).contains("Model"));
        app.assignments[0].runs[2].model = Some("claude-opus-5-6".into());
        let shown = sized(&app, 100, 20);
        assert!(shown.contains("Usage: $0.70+"), "{shown}");
        assert!(shown.contains("Model: Opus 5.6"), "{shown}");
        app.limits.0.insert(
            choreographer_core::limits::FIVE_HOUR.into(),
            choreographer_core::limits::Window {
                used_percent: Some(1),
                reported_at: jiff::Timestamp::now().as_millisecond(),
                ..Default::default()
            },
        );
        let shown = sized(&app, 100, 20);
        assert!(!shown.contains('$'), "{shown}");
        assert!(shown.contains("Model: Opus 5.6"), "{shown}");
    }

    #[test]
    fn the_title_of_the_conversation_shows_the_model_of_the_planner() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, '3');
        let sizes = [(200, 60), (120, 40), (80, 24), (50, 15), (30, 10)];
        let without = sizes.map(|(width, height)| sized(&app, width, height));
        let model = "claude-opus-5-6".to_owned();
        app.project.as_mut().unwrap().planner_model = Some(model);
        for ((width, height), without) in sizes.into_iter().zip(without) {
            let shown = sized(&app, width, height);
            if width >= 80 {
                let title = shown.lines().find(|line| line.contains("3 Planner"));
                assert!(title.unwrap().contains("Opus 5.6"), "{shown}");
            } else {
                assert_eq!(shown, without, "there is no room");
            }
        }
        // The details are not about the planner.
        press(&mut app, '2');
        assert!(!sized(&app, 80, 24).contains("Opus 5.6"));
    }
}
