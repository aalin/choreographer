use super::*;
use crate::app::tests::{event, opened, press, respond, says};
use crate::app::{App, Message};
use crate::view::tests::{cells, texts};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Reply, Speaker};
use ratatui::crossterm::event::KeyCode;

/// A conversation with a clock that only the test moves.
struct Stage {
    app: App,
    now: Instant,
}

impl Stage {
    fn new() -> Self {
        let mut app = opened(ProjectState::Active, &[]);
        app.animations = Animations::new(true);
        app.pulse.has_shades = true;
        says(&mut app, 10, Speaker::User, "Earlier");
        let now = Instant::now();
        Self { app, now }
    }

    fn wait(&mut self, milliseconds: u64) {
        self.now += Duration::from_millis(milliseconds);
    }

    /// Draws a frame. Returns whether it asks for another one.
    fn draw(&self) -> bool {
        self.app.animations.set_time(self.now);
        cells(&self.app, 120, 30);
        self.app.animations.idle(self.now).is_some()
    }

    /// The colors of the text and the background where this text starts, which must be there.
    fn colors(&self, text: &str) -> (Color, Color) {
        self.app.animations.set_time(self.now);
        let rows = cells(&self.app, 120, 30);
        let lines = texts(&rows);
        let mut found = lines.iter().zip(&rows).filter_map(|(line, row)| {
            let start = line.rfind(text)?;
            let cell = &row[line[..start].chars().count()];
            Some((cell.fg, cell.bg))
        });
        let found = found.next_back();
        found.unwrap_or_else(|| panic!("no {text} in\n{}", lines.join("\n")))
    }

    fn says(&mut self, id: i64, text: &str) {
        says(&mut self.app, id, Speaker::Planner, text);
    }

    fn writes(&mut self, from: usize, text: &str) {
        let text = text.into();
        event(&mut self.app, Event::PlannerText { from, text });
    }

    /// The user sends a message.
    fn sends(&mut self, text: &str) {
        press(&mut self.app, 'm');
        self.app.update(Message::Paste(text.into()));
        self.app.update(Message::Key(KeyCode::Enter.into()));
        self.app.requested(Some(5));
    }
}

const FINISHED: (Color, Color) = (theme::TEXT, theme::PLANNER_MESSAGE);

#[test]
fn a_new_message_gets_its_colors_softly() {
    let mut stage = Stage::new();
    assert!(!stage.draw());
    stage.says(11, "Fresh words");
    // The text is there, but still looks like the pane.
    let (text, background) = stage.colors("Fresh words");
    assert_eq!(text, background);
    assert!([theme::PANE, theme::PANE_FOCUSED].contains(&background));
    assert_eq!(stage.colors("Earlier").1, theme::USER_MESSAGE);
    assert!(stage.draw());
    stage.wait(125);
    let middle = stage.colors("Fresh words");
    assert!(![text, theme::TEXT].contains(&middle.0));
    assert!(![background, theme::PLANNER_MESSAGE].contains(&middle.1));
    assert!(stage.draw());
    stage.wait(125);
    assert_eq!(stage.colors("Fresh words"), FINISHED);
    assert!(!stage.draw());
}

#[test]
fn what_is_not_new_does_not_appear_softly() {
    type Case = (&'static str, fn(&mut Stage));
    let cases: [Case; 10] = [
        ("the first state", |stage| {
            let project = stage.app.project.clone().unwrap();
            let mut reply = crate::app::tests::nothing_yet(project);
            reply.chat = stage.app.chat.messages.clone();
            reply.chat[0].id = 20;
            respond(&mut stage.app, 1, Reply::Opened(Box::new(reply)));
        }),
        ("a conversation that was hidden", |stage| {
            press(&mut stage.app, '?');
            press(&mut stage.app, '?');
            stage.draw();
            stage.says(11, "New");
            stage.draw();
            press(&mut stage.app, '?');
        }),
        ("earlier messages", |stage| {
            let mut earlier = stage.app.chat.messages[0].clone();
            earlier.id = 1;
            stage.app.chat.messages.insert(0, earlier);
        }),
        ("a sent message that arrives", |stage| {
            stage.sends("Hello");
            assert!(stage.draw(), "it is new when it is sent");
            stage.wait(250);
            stage.draw();
            says(&mut stage.app, 11, Speaker::User, "Hello");
        }),
        ("text that grows and is complete", |stage| {
            stage.writes(0, "Some");
            assert!(stage.draw(), "its start is new");
            stage.wait(250);
            stage.writes(4, " words\n\nand more");
            assert!(!stage.draw());
            stage.says(11, "Some words\n\nand more");
        }),
        ("many messages in one frame", |stage| {
            (11..15).for_each(|id| stage.says(id, "New"));
        }),
        ("many messages in several frames", |stage| {
            for id in 11..16 {
                stage.says(id, "New");
                stage.draw();
                stage.wait(10);
            }
        }),
        ("a message below the visible part", |stage| {
            stage.says(11, &"Line\n\n".repeat(50));
            stage.draw();
            stage.wait(250);
            stage.app.chat.follow.move_by(-30);
            stage.draw();
            stage.says(12, "New");
        }),
        ("a terminal without shades", |stage| {
            stage.app.pulse.has_shades = false;
            stage.says(11, "New");
        }),
        ("animations are off", |stage| {
            stage.app.animations.turn(false);
            stage.says(11, "New");
            assert_eq!(stage.colors("New"), FINISHED);
        }),
    ];
    for (name, change) in cases {
        let mut stage = Stage::new();
        stage.draw();
        change(&mut stage);
        assert!(!stage.draw(), "{name}");
    }
}

#[test]
fn a_message_that_is_complete_early_goes_on_appearing() {
    let mut stage = Stage::new();
    stage.draw();
    stage.writes(0, "Short");
    stage.draw();
    stage.wait(100);
    let before = stage.colors("Short");
    stage.says(11, "Short");
    assert_eq!(stage.colors("Short"), before);
    // The next text is another message, although no frame was without one.
    stage.wait(250);
    stage.writes(0, "Next");
    assert!(stage.draw());
    assert_eq!(stage.colors("Short"), FINISHED);
}

#[test]
fn a_new_message_gets_its_colors_from_the_theme() {
    for theme in theme::built_in() {
        let mut stage = Stage::new();
        stage.app.themes.keep(theme);
        stage.draw();
        stage.says(11, "Fresh words");
        let behind = theme.color(stage.colors("Fresh words").1);
        stage.wait(125);
        let (text, background) = stage.colors("Fresh words");
        // It is on the way from the pane to the bubble of this theme.
        let distance = |color| theme::tests::contrast(theme.color(color), behind);
        let name = &theme.name;
        for (now, end) in [(text, FINISHED.0), (background, FINISHED.1)] {
            assert!(theme::tests::is_exact(now), "{name}: it is no mixture");
            assert!(
                distance(now) > 1.0 && distance(now) < distance(end),
                "{name}"
            );
        }
        stage.wait(250);
        assert_eq!(stage.colors("Fresh words"), FINISHED);
    }
}
