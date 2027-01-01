//! Steps of the mouse wheel that wait. A swipe on a trackpad sends many more than can be drawn, and
//! goes on after the fingers have left it. Those that say the same are handled together and drawn
//! once, so that a key or a click does not wait for a drawing of each of them.

use crate::Input;
use crate::app::{App, Message};
use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// What the main loop has to handle, in the order of arrival.
pub struct Inputs {
    receiver: Receiver<Input>,
    /// It ended a series, and is handled when the screen shows where that has led.
    next: Option<Input>,
}

impl Inputs {
    pub fn new(receiver: Receiver<Input>) -> Self {
        Self {
            receiver,
            next: None,
        }
    }

    pub fn recv_timeout(&mut self, timeout: Duration) -> Result<Input, RecvTimeoutError> {
        match self.next.take() {
            Some(input) => Ok(input),
            None => self.receiver.recv_timeout(timeout),
        }
    }

    /// Adds the steps that wait directly behind this one and are the same. Never waits for more.
    pub fn join(&mut self, message: Message, app: &App) -> Message {
        let Message::Mouse(mouse) = message else {
            return message;
        };
        if !is_step(&mouse) {
            return message;
        }
        let most = app.most_steps(&mouse);
        let mut steps = 1;
        while steps < most && self.next.is_none() {
            match self.receiver.try_recv() {
                Ok(Input::Message(other)) if is_same(&other, mouse) => {
                    steps += 1;
                }
                Ok(other) => self.next = Some(other),
                Err(_) => break,
            }
        }
        Message::Wheel { mouse, steps }
    }
}

fn is_step(mouse: &MouseEvent) -> bool {
    matches!(
        mouse.kind,
        MouseEventKind::ScrollDown
            | MouseEventKind::ScrollUp
            | MouseEventKind::ScrollLeft
            | MouseEventKind::ScrollRight
    )
}

fn is_same(message: &Message, mouse: MouseEvent) -> bool {
    matches!(message, Message::Mouse(other) if *other == mouse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Action;
    use crate::app::tests::{choose, opened, planned_work, press, reviewing};
    use crate::review::Reviewing;
    use crate::view::tests::{at, sized};
    use choreographer_core::assignment::{AssignmentId, AssignmentState};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Command;
    use ratatui::crossterm::event::KeyCode;
    use std::sync::mpsc::channel;

    const DOWN: MouseEventKind = MouseEventKind::ScrollDown;
    const UP: MouseEventKind = MouseEventKind::ScrollUp;
    /// In the list of tasks, and in the middle.
    const LEFT: (u16, u16) = (5, 15);
    const MIDDLE: (u16, u16) = (60, 20);

    /// These messages wait, and nothing more comes.
    fn waiting(messages: impl IntoIterator<Item = Message>) -> Inputs {
        let (outbox, receiver) = channel();
        for message in messages {
            let _ = outbox.send(Input::Message(Box::new(message)));
        }
        Inputs::new(receiver)
    }

    fn steps(count: usize, place: (u16, u16), kind: MouseEventKind) -> Vec<Message> {
        (0..count).map(|_| at(place, kind)).collect()
    }

    fn draw(app: &App) -> String {
        sized(app, 120, 30)
    }

    fn next(inputs: &mut Inputs, app: &App) -> Option<Message> {
        match inputs.recv_timeout(Duration::ZERO) {
            Ok(Input::Message(message)) => Some(inputs.join(*message, app)),
            _ => None,
        }
    }

    /// Handles everything like the main loop. Returns what it did, and the screens.
    fn run(app: &mut App, messages: Vec<Message>) -> (Vec<Action>, Vec<String>) {
        let mut inputs = waiting(messages);
        let (mut actions, mut screens) = (Vec::new(), vec![draw(app)]);
        while let Some(message) = next(&mut inputs, app) {
            actions.extend(app.update(message));
            screens.push(draw(app));
        }
        (actions, screens)
    }

    /// The same without joining any steps.
    fn run_single(app: &mut App, messages: Vec<Message>) {
        draw(app);
        for message in messages {
            app.update(message);
            draw(app);
        }
    }

    #[test]
    fn the_same_steps_are_one_series_and_a_key_comes_next() {
        let app = opened(ProjectState::Active, &[]);
        let mut messages = steps(100, LEFT, DOWN);
        messages.push(Message::Key(KeyCode::Char('j').into()));
        messages.extend(steps(2, LEFT, DOWN));
        messages.extend(steps(1, MIDDLE, DOWN));
        let mut inputs = waiting(messages);
        let series = |message| match message {
            Some(Message::Wheel { mouse, steps }) => Some((mouse.column, steps)),
            _ => None,
        };
        assert_eq!(series(next(&mut inputs, &app)), Some((LEFT.0, 100)));
        assert!(matches!(next(&mut inputs, &app), Some(Message::Key(_))));
        assert_eq!(series(next(&mut inputs, &app)), Some((LEFT.0, 2)));
        assert_eq!(series(next(&mut inputs, &app)), Some((MIDDLE.0, 1)));
        assert!(next(&mut inputs, &app).is_none());
    }

    #[test]
    fn the_first_step_back_from_beyond_the_end_moves() {
        let mut app = opened(ProjectState::Active, &[]);
        // The complete help, which is longer than the screen.
        press(&mut app, '?');
        press(&mut app, '?');
        let mut messages = steps(1000, MIDDLE, DOWN);
        messages.extend(steps(1, MIDDLE, UP));
        let (_, screens) = run(&mut app, messages);
        let [start, end, back] = &screens[..] else {
            panic!("{} drawings", screens.len());
        };
        assert!(start != end && end != back);
        let (_, screens) = run(&mut app, steps(1, MIDDLE, DOWN));
        assert_eq!(screens.last(), Some(end), "it was one step");
    }

    #[test]
    fn a_series_over_tasks_asks_only_about_the_last_one() {
        let start = || {
            let mut app = planned_work(&[AssignmentState::Running; 40]);
            choose(&mut app, AssignmentId(11));
            app
        };
        let (mut app, mut single) = (start(), start());
        let (actions, screens) = run(&mut app, steps(25, LEFT, DOWN));
        run_single(&mut single, steps(25, LEFT, DOWN));
        assert_eq!(app.selected_id(), single.selected_id());
        let assignment = app.work().unwrap().id;
        assert_ne!(assignment, AssignmentId(11));
        assert_eq!(actions, [Action::Send(Command::Activity { assignment })]);
        assert_eq!(screens.len(), 2, "one drawing before and one after");
    }

    #[test]
    fn a_series_does_not_pass_long_lines_of_a_diff() {
        let start = || {
            let mut app = reviewing();
            let id = AssignmentId(1);
            let mut review = app.reviews[&id].review.clone();
            let line = |n| match n % 30 {
                0 => format!("+{}\n", "long ".repeat(600)),
                _ => format!("+Row {n}.\n"),
            };
            let lines: String = (1..=200).map(line).collect();
            review.diff = format!("diff --git a/a b/a\n@@ -0,0 +1,200 @@\n{lines}");
            app.reviews.insert(id, Reviewing::new(review, "", &[], &[]));
            app
        };
        let place = |app: &App| {
            let reviewing = app.diff().unwrap();
            (reviewing.cursor, reviewing.inside.get())
        };
        for count in [15, 40, 90] {
            let (mut app, mut single) = (start(), start());
            for kind in [DOWN, UP] {
                // Less far back, so that it does not end at the start.
                let count = if kind == UP { count / 2 } else { count };
                let (_, screens) = run(&mut app, steps(count, MIDDLE, kind));
                run_single(&mut single, steps(count, MIDDLE, kind));
                assert_eq!(place(&app), place(&single), "{count} steps, {kind:?}");
                assert_eq!(screens.len(), 2);
            }
        }
    }

    #[test]
    fn what_has_to_be_read_is_drawn_after_each_step() {
        let commands: Vec<_> = (0..60).map(|n| format!("command {n}")).collect();
        let commands: Vec<_> = commands.iter().map(String::as_str).collect();
        let mut app = opened(ProjectState::Active, &commands);
        let shown = draw(&app);
        let row = shown.lines().position(|line| line.contains("command 1"));
        let place = (20, row.unwrap() as u16);
        let (_, screens) = run(&mut app, steps(200, place, DOWN));
        assert!(screens.last().unwrap().contains("command 59"));
        let is_read = app.most_steps(&MouseEvent {
            kind: DOWN,
            column: place.0,
            row: place.1,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        });
        assert_eq!(is_read, usize::MAX);
        assert!(screens.len() < 100, "the end needs no more drawings");
    }
}
