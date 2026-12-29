//! The model that was chosen for a task, and the list to choose another one.

use super::{cut, draw_rows, model, wrap, wrap_lines};
use crate::app::App;
use crate::app::models::ModelList;
use crate::mouse::Target;
use crate::theme;
use crate::view::style::CURRENT;
use choreographer_core::graph::{Progress, Task};
use choreographer_core::model::Offered;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

/// Says which model was chosen for a task, by whom and why. Empty if there is no choice, and
/// nothing to choose from.
pub fn lines(app: &App, task: &Task, width: usize) -> Vec<Line<'static>> {
    let text = match &task.model {
        None if app.models.is_empty() => return Vec::new(),
        None => "Model: the default for workers".into(),
        Some(choice) => {
            let origin = choice.origin();
            match &choice.name {
                None => format!("Model: the default for workers, {origin}"),
                Some(name) => match app.models.iter().find(|offered| offered.name == *name) {
                    Some(offered) => format!("Model: {name} ({}), {origin}", what(offered)),
                    None if is_over(app, task) => format!("Model: {name}, {origin}"),
                    None => format!(
                        "Model: {name}, {origin}. It is not offered now, so the default is used."
                    ),
                },
            }
        }
    };
    let group = app.plan.graph.group_of(task.id);
    let differ = group.is_some_and(|group| app.plan.graph.models_of(&group.tasks).len() > 1);
    let text = match differ {
        true => format!(
            "{}. The tasks of this group have different models, so the default is used.",
            text.trim_end_matches('.')
        ),
        false => text,
    };
    wrap_lines(&text, width, Style::new().fg(theme::SECONDARY))
}

fn is_over(app: &App, task: &Task) -> bool {
    let mut states = app.plan.states.iter();
    let now = states.find(|now| now.task == task.id);
    now.is_some_and(|now| now.progress == Progress::Satisfied)
}

/// The provider, the model and its effort, such as "Claude, Haiku 5.5, low effort".
fn what(offered: &Offered) -> String {
    let provider = offered.provider.name();
    let name = model::name(&offered.model).unwrap_or_default();
    match offered.effort {
        Some(effort) => format!("{provider}, {name}, {} effort", effort.as_str()),
        None => format!("{provider}, {name}"),
    }
}

/// Draws the list instead of the instructions.
pub fn draw_list(frame: &mut Frame<'_>, app: &App, list: &ModelList, area: Rect) {
    let width = usize::from(area.width);
    let default = (
        "default".to_owned(),
        "The setting for workers in your config.toml",
    );
    let offered = app.models.iter();
    let offered = offered.map(|m| (format!("{} ({})", m.name, what(m)), m.good_for.as_str()));
    // Each line with the row that it belongs to.
    let mut lines: Vec<(Line<'static>, Option<usize>)> = vec![
        (
            cut("Which model works on this task?", width)
                .fg(theme::HEADING)
                .bold()
                .into(),
            None,
        ),
        (Line::default(), None),
    ];
    for (row, (title, explanation)) in [default].into_iter().chain(offered).enumerate() {
        let is_current = row == list.row;
        let mark = if is_current { CURRENT } else { " " };
        let title = cut(&format!("{mark} {title}"), width).bold();
        let mut shown = vec![Line::from(title)];
        let explanation = wrap(explanation, width.saturating_sub(2));
        shown.extend(explanation.iter().map(|line| format!("  {line}").into()));
        for line in shown {
            let line = match is_current {
                true => line.bg(theme::SELECTED),
                false => line,
            };
            lines.push((line, Some(row)));
        }
    }
    // The current row stays visible.
    let end = lines.iter().rposition(|(_, row)| *row == Some(list.row));
    let first = end.map_or(0, |end| (end + 1).saturating_sub(usize::from(area.height)));
    let lines = lines.split_off(first);
    for (place, (_, row)) in area.rows().zip(&lines) {
        if let Some(row) = row {
            app.hits.borrow_mut().add(place, Target::Model(*row));
        }
    }
    draw_rows(
        frame,
        lines.into_iter().map(|(line, _)| line).collect(),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{STILL, event, press};
    use crate::app::{Action, Message};
    use crate::board::tests::planned;
    use crate::view::tests::{button, click_at, sized};
    use choreographer_core::graph::{Author, Group, TaskId};
    use choreographer_core::model::{Choice, Provider};
    use choreographer_core::protocol::{Command, Event};
    use ratatui::crossterm::event::KeyCode;

    const SIZE: (u16, u16) = (120, 40);

    fn offer(app: &mut App) {
        let offered = |name: &str, provider, model: &str, good_for: &str| Offered {
            name: name.into(),
            provider,
            model: model.into(),
            effort: None,
            good_for: good_for.into(),
        };
        let mut settings = STILL;
        settings.models = vec![
            offered(
                "small",
                Provider::Claude,
                "claude-haiku-5-5",
                "Cheap, for clear tasks",
            ),
            offered(
                "middle",
                Provider::Claude,
                "claude-sonnet-5-6",
                "For most tasks",
            ),
            offered("blender", Provider::Codex, "gpt-6-sol", "3D modelling"),
        ];
        event(app, Event::SettingsChanged { settings });
    }

    fn with_task() -> App {
        let mut app = planned(&[&[]]);
        offer(&mut app);
        press(&mut app, 'j');
        sized(&app, SIZE.0, SIZE.1);
        app
    }

    fn chosen(model: Option<&str>) -> Action {
        Action::Send(Command::ChooseModel {
            path: "/work/demo".into(),
            task: TaskId(1),
            model: model.map(Into::into),
        })
    }

    #[test]
    fn the_details_say_who_chose_the_model_and_why() {
        let mut app = with_task();
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(shown.contains("Model: the default for workers"), "{shown}");
        app.plan.graph.tasks[0].model = Some(Choice {
            name: Some("small".into()),
            by: Author::Planner,
            reason: "a text".into(),
        });
        let line = "Model: small (Claude, Haiku 5.5), chosen by the planner: a text";
        let text = |app: &App| {
            let lines = lines(app, &app.plan.graph.tasks[0], 200);
            lines.iter().map(ToString::to_string).collect::<String>()
        };
        assert_eq!(text(&app), line);
        app.plan.graph.tasks.push(Task {
            id: TaskId(2),
            model: None,
            ..app.plan.graph.tasks[0].clone()
        });
        app.plan.graph.groups = vec![Group {
            tasks: [TaskId(1), TaskId(2)].into(),
            text: String::new(),
        }];
        assert!(text(&app).contains("a text. The tasks of this group have different models"));
        app.plan.graph.groups.clear();
        app.models.clear();
        assert!(text(&app).contains("not offered now"));
        app.plan.graph.tasks[0].model = None;
        assert_eq!(text(&app), "");
    }

    #[test]
    fn a_model_is_chosen_with_keys_or_the_mouse() {
        let mut app = with_task();
        assert_eq!(press(&mut app, 'M'), []);
        let shown = sized(&app, SIZE.0, SIZE.1);
        for text in [
            "default",
            "small (Claude, Haiku 5.5)",
            "Cheap, for clear tasks",
            "blender (Codex, gpt-6-sol)",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        press(&mut app, 'j');
        let enter = || Message::Key(KeyCode::Enter.into());
        assert_eq!(app.update(enter()), [chosen(Some("small"))]);
        assert!(app.model_list.is_none());

        press(&mut app, 'M');
        assert_eq!(app.update(enter()), [chosen(None)]);
        press(&mut app, 'M');
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.model_list.is_none());

        let (column, _, row) = button(&app, SIZE, " M model ");
        assert_eq!(click_at(&mut app, column, row), []);
        let shown = sized(&app, SIZE.0, SIZE.1);
        let row = shown
            .lines()
            .position(|line| line.contains("For most tasks"));
        let row = row.unwrap() as u16;
        assert_eq!(click_at(&mut app, 60, row), [chosen(Some("middle"))]);
    }

    #[test]
    fn a_task_that_has_started_keeps_its_model() {
        let mut app = with_task();
        press(&mut app, 'M');
        let mut plan = app.plan.clone();
        plan.states[0].progress = Progress::Assigned;
        event(&mut app, Event::PlanChanged { plan });
        assert!(app.model_list.is_none());
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(!shown.contains("M model"), "{shown}");
        assert_eq!(press(&mut app, 'M'), []);
        assert!(app.model_list.is_none());
    }
}
