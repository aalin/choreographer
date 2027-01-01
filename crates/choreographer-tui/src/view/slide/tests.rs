//! Tests of the whole movement. They set the time, so nothing waits.

use super::*;
use crate::animation::Animations;
use crate::app::Message;
use crate::app::tests::{event, planned_work, press, says};
use crate::board::tests::planned;
use crate::layout::PaneLayout;
use crate::mouse::Target;
use crate::view::draw;
use crate::view::tests::drag;
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::AssignmentState::Running;
use choreographer_core::protocol::{ClientSettings, Event, Speaker};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, MouseButton, MouseEventKind};
use std::time::{Duration, Instant};

const DOWN: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
/// When every movement is over.
const END: u64 = 180;
/// How long clicks are checked after a movement.
const CAUTION: u64 = 400;

type Size = (u16, u16);

/// An app at a time that only the test changes.
struct Stage {
    app: App,
    size: Size,
    start: Instant,
    now: u64,
}

impl Stage {
    fn new(mut app: App, size: Size) -> Self {
        app.animations = Animations::new(true);
        // The signs of running agents would ask for frames, too. They stand still without the focus.
        app.pulse.is_away = true;
        app.caution = Duration::from_millis(CAUTION);
        let mut stage = Self {
            app,
            size,
            start: Instant::now(),
            now: 0,
        };
        stage.draw();
        stage
    }

    /// Draws a frame after this many milliseconds.
    fn after(&mut self, milliseconds: u64) -> Buffer {
        self.now += milliseconds;
        self.draw()
    }

    fn draw(&mut self) -> Buffer {
        let now = self.start + Duration::from_millis(self.now);
        self.app.animations.set_time(now);
        frame(&self.app, self.size)
    }

    fn press(&mut self, key: char) -> Buffer {
        press(&mut self.app, key);
        self.draw()
    }

    fn click(&mut self, place: (u16, u16)) -> Buffer {
        drag(&mut self.app, DOWN, place);
        drag(&mut self.app, MouseEventKind::Up(MouseButton::Left), place);
        self.draw()
    }

    /// The columns of a side pane and its border that are visible.
    fn visible(&self, pane: Pane) -> Option<u16> {
        let now = self.app.animations.now()?;
        let mut sliding = self.app.slides.sliding(now).into_iter();
        sliding.find(|one| one.pane == pane).map(|one| one.visible)
    }

    fn is_moving(&self) -> bool {
        let now = self.app.animations.now().unwrap();
        let is_moving = self.app.panes.moving.get() != [false; 2];
        assert_eq!(self.app.animations.idle(now).is_some(), is_moving);
        is_moving
    }

    /// A row with the button that belongs to a task, and the first column of its pane.
    fn place_of(&self, wanted: impl Fn(Target) -> bool) -> Option<(u16, u16)> {
        let area = Rect::new(0, 0, self.size.0, self.size.1);
        let hits = self.app.hits.borrow();
        let mut places = area.positions();
        let place = places.find(|place| hits.target(*place).is_some_and(&wanted))?;
        Some((place.x, place.y))
    }
}

fn frame(app: &App, (width, height): Size) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let frame = terminal.draw(|frame| draw(frame, app)).unwrap();
    frame.buffer.clone()
}

/// Links that were not visible for a while get other numbers.
fn unnumbered(mut buffer: Buffer) -> Buffer {
    for cell in &mut buffer.content {
        if theme::link_number(cell.underline_color).is_some() {
            cell.underline_color = theme::link(1).underline_color.unwrap();
        }
    }
    buffer
}

/// Text with wide characters, links and colors in all panes. The middle one has the focus.
fn full() -> App {
    let mut app = planned_work(&[Running; 6]);
    for (index, task) in app.plan.graph.tasks.iter_mut().enumerate() {
        task.title = format!("{}漢字かな漢字かな漢字かな漢字", "x".repeat(index));
    }
    for id in 1..30 {
        let text = format!(
            "{}漢字かな漢字かな漢字かな漢字かな [漢字の](https://a.example/{id}) and **`code`**",
            "y".repeat(id as usize % 5)
        );
        says(&mut app, id, Speaker::Planner, &text);
    }
    press(&mut app, '2');
    app
}

fn text(buffer: &Buffer, row: u16) -> String {
    let cells = (0..buffer.area.width).map(|x| buffer[(x, row)].symbol());
    cells.collect()
}

/// The first row of the panes, and the first one below them.
fn rows_of_panes(stage: &Stage) -> std::ops::Range<u16> {
    let hits = stage.app.hits.borrow();
    let is_pane = |y: &u16| {
        let area = hits.area((stage.size.0 / 2, *y).into());
        matches!(area, Some(crate::mouse::Area::Pane(_)))
    };
    let first = (0..stage.size.1).find(is_pane).unwrap();
    let last = (0..stage.size.1).rfind(is_pane).unwrap();
    first..last + 1
}

/// Checks that a frame shows the pane, moved by what is hidden of it, over the panes without it.
fn check(stage: &Stage, now: &Buffer, pane: Pane, shown: &Buffer, hidden: &Buffer, visible: u16) {
    let width = stage.size.0;
    let (tasks, planner) = {
        let sliding = stage
            .app
            .slides
            .sliding(stage.app.animations.now().unwrap());
        let of = |pane| sliding.iter().find(|one| one.pane == pane);
        let span = |pane| of(pane).map_or(0, |one: &Sliding| one.width + GAP);
        (span(Pane::Tasks), span(Pane::Planner))
    };
    for y in rows_of_panes(stage) {
        for x in 0..width {
            // The corner with the button stays where it is, and the arrow says what it does next.
            let is_corner = match pane {
                Pane::Tasks => x < CORNER,
                _ => x >= width - CORNER,
            };
            if is_corner && y == rows_of_panes(stage).start {
                let is_arrow = [2, width - 3].contains(&x);
                assert_eq!(
                    is_arrow,
                    ["\u{2039}", "\u{203a}"].contains(&now[(x, y)].symbol())
                );
                if !is_arrow {
                    assert_eq!(&now[(x, y)], &shown[(x, y)], "{x}");
                }
                continue;
            }
            let expected = match pane {
                Pane::Tasks if x < visible => &shown[(x + tasks - visible, y)],
                Pane::Planner if x >= width - visible => &shown[(x + visible - planner, y)],
                _ => &hidden[(x, y)],
            };
            let cell = &now[(x, y)];
            let is_wide = Span::raw(expected.symbol()).width() > 1;
            let is_cut = is_wide
                && match pane {
                    Pane::Tasks => false,
                    _ => x + 1 == width || x + 1 == width - visible,
                };
            if is_cut {
                assert_eq!(cell.symbol(), " ", "{x} {y}");
                assert_eq!(cell.style(), expected.style());
            } else {
                assert_eq!(cell, expected, "{pane:?} {visible} at {x} {y}");
            }
        }
    }
}

#[test]
fn both_sides_slide_over_the_middle_without_changing_any_text() {
    for (size, pane, key) in [
        ((80, 24), Pane::Tasks, '<'),
        ((120, 40), Pane::Tasks, '<'),
        ((120, 40), Pane::Planner, '>'),
        ((200, 60), Pane::Tasks, '<'),
        ((200, 60), Pane::Planner, '>'),
    ] {
        let mut stage = Stage::new(full(), size);
        let shown = unnumbered(stage.draw());
        press(&mut stage.app, key);
        // Without a drawing before, there is no movement.
        stage.app.slides.stop(&stage.app.panes);
        let hidden = unnumbered(stage.draw());
        assert!(!stage.is_moving());

        for appears in [true, false] {
            stage.press(key);
            assert_eq!(stage.app.panes.is_visible(pane), appears);
            let span = {
                let now = stage.app.animations.now().unwrap();
                stage.app.slides.sliding(now)[0].width + GAP
            };
            let mut before = if appears { 0 } else { span };
            assert_eq!(stage.visible(pane), Some(before), "it starts where it was");
            for _ in 1..END / 5 {
                let now = unnumbered(stage.after(5));
                assert!(stage.is_moving());
                let visible = stage.visible(pane).unwrap();
                let is_forward = if appears {
                    visible >= before
                } else {
                    visible <= before
                };
                assert!(is_forward && visible <= span);
                check(&stage, &now, pane, &shown, &hidden, visible);
                before = visible;
            }
            let end = unnumbered(stage.after(5));
            assert!(!stage.is_moving());
            assert_eq!(&end, if appears { &shown } else { &hidden });
        }
    }
}

#[test]
fn it_starts_fast() {
    let mut stage = Stage::new(full(), (200, 60));
    stage.press('<');
    stage.after(END / 2);
    let visible = stage.visible(Pane::Tasks).unwrap();
    assert!(visible < (52 + GAP) / 4, "{visible}");
}

#[test]
fn a_pane_turns_around_where_it_is() {
    for (pane, key) in [(Pane::Tasks, '<'), (Pane::Planner, '>')] {
        let mut stage = Stage::new(full(), (120, 40));
        stage.press(key);
        for time in [20, 50, 10, 70] {
            let before = stage.after(time);
            let visible = stage.visible(pane);
            let after = stage.press(key);
            assert_eq!(stage.visible(pane), visible, "no jump");
            // Only the arrow of the button differs.
            let differs = before.content.iter().zip(&after.content);
            assert_eq!(differs.filter(|(one, other)| one != other).count(), 1);
        }
        // Twice between two frames changes nothing.
        let visible = stage.visible(pane);
        press(&mut stage.app, key);
        stage.press(key);
        assert_eq!(stage.visible(pane), visible);
        stage.after(END);
        assert!(!stage.is_moving() && !stage.app.panes.is_visible(pane));
    }
}

#[test]
fn both_sides_can_slide_at_once() {
    let mut stage = Stage::new(full(), (120, 40));
    stage.press('<');
    stage.after(30);
    stage.press('>');
    stage.after(30);
    let (tasks, planner) = (stage.visible(Pane::Tasks), stage.visible(Pane::Planner));
    assert!(tasks.unwrap() < 31 && planner.unwrap() < 39);
    stage.after(END - 60);
    assert_eq!(stage.visible(Pane::Tasks), None);
    assert!(stage.visible(Pane::Planner).is_some());
    stage.after(30);
    assert!(!stage.is_moving());
}

#[test]
fn it_does_not_matter_what_shows_or_hides_a_pane() {
    let hidden = |key| {
        let mut stage = Stage::new(full(), (120, 40));
        stage.press(key);
        stage.after(END);
        assert!(!stage.is_moving());
        stage
    };
    // A key for the focus.
    let mut stage = hidden('<');
    stage.press('1');
    assert_eq!(stage.visible(Pane::Tasks), Some(0));
    // The text box needs the conversation.
    let mut stage = hidden('>');
    stage.press('m');
    assert_eq!(stage.visible(Pane::Planner), Some(0));
    // The buttons at the edges, both ways.
    for (pane, x) in [(Pane::Tasks, 2), (Pane::Planner, 117)] {
        let mut stage = Stage::new(full(), (120, 40));
        let row = rows_of_panes(&stage).start;
        for is_visible in [false, true] {
            stage.click((x, row));
            assert_eq!(stage.app.panes.is_visible(pane), is_visible);
            assert!(stage.is_moving());
            stage.after(END);
            assert!(!stage.is_moving());
        }
    }
    // The tab of a hidden pane.
    let mut stage = hidden('<');
    let tab = stage.place_of(|target| target == Target::Pane(Pane::Tasks));
    stage.after(CAUTION);
    stage.click(tab.unwrap());
    assert_eq!(stage.visible(Pane::Tasks), Some(0));
}

#[test]
fn nothing_slides_if_panes_only_change_places() {
    // Two columns show the conversation in place of the details, and one shows a single pane.
    for (size, keys) in [
        ((80, 24), "3>>231"),
        ((50, 24), "123<>1>2"),
        ((120, 40), "123"),
    ] {
        let mut stage = Stage::new(full(), size);
        for key in keys.chars() {
            stage.press(key);
            assert!(!stage.is_moving(), "{key} at {size:?}");
        }
    }
}

#[test]
fn keys_and_text_act_on_the_final_state_at_once() {
    let mut stage = Stage::new(full(), (120, 40));
    stage.press('>');
    stage.after(END);
    stage.press('m');
    assert_eq!(stage.app.panes.focused(), Pane::Planner);
    for character in "Hello".chars() {
        stage.after(10);
        assert!(stage.is_moving());
        stage.press(character);
    }
    stage.app.update(Message::Paste(" you".into()));
    assert_eq!(stage.app.form.as_ref().unwrap().text(), "Hello you");
    let end = stage.after(END);
    let shows = |text_: &str| (0..40).any(|row| text(&end, row).contains(text_));
    assert!(shows("Hello you"));

    // The focus is in the list that slides in, so the arrows select there.
    let mut stage = Stage::new(full(), (120, 40));
    stage.press('<');
    stage.after(END);
    let before = stage.app.selection;
    stage.press('1');
    stage.after(20);
    stage.press('j');
    assert!(stage.is_moving());
    assert_ne!(stage.app.selection, before);
    // Hiding it moves the focus at once, too.
    stage.press('<');
    assert_eq!(stage.app.panes.focused(), Pane::Details);
}

#[test]
fn a_task_can_be_put_on_hold_while_the_list_slides_in() {
    let mut app = planned(&[&[], &[1]]);
    press(&mut app, '1');
    press(&mut app, 'j');
    press(&mut app, '<');
    let mut stage = Stage::new(app, (120, 40));
    stage.press('1');
    stage.after(20);
    assert!(stage.is_moving());
    assert!(stage.app.holdable().is_some());
}

#[test]
fn a_second_click_on_the_same_button_works_at_any_time() {
    for (pane, x) in [(Pane::Tasks, 2), (Pane::Planner, 117)] {
        for time in [0, 1, 30, 90, 179, 180, 200, 700] {
            let mut stage = Stage::new(full(), (120, 40));
            let row = rows_of_panes(&stage).start;
            for is_visible in [false, true, false, true] {
                stage.click((x, row));
                assert_eq!(stage.app.panes.is_visible(pane), is_visible, "{time}");
                stage.after(time);
            }
        }
    }
}

#[test]
fn a_click_never_hits_what_is_hidden_or_has_just_arrived() {
    let is_task = |target| matches!(target, Target::Select(_));
    // The place of a task that is not selected, while the list is visible.
    let mut stage = Stage::new(full(), (120, 40));
    let selection = stage.app.selection;
    let hits = |stage: &Stage, y| stage.app.hits.borrow().target((10, y).into());
    let y = (0..40)
        .find(|y| {
            hits(&stage, *y).is_some_and(|t| is_task(t) && Some(t) != selection.map(Target::Select))
        })
        .unwrap();
    let place = (10, y);

    // The list leaves. A click on it does nothing, and none on what it uncovers.
    stage.press('<');
    for time in [0, 10, 20, 60, 90, 100, 250] {
        stage.after(time);
        stage.click(place);
        assert_eq!(stage.app.selection, selection);
        assert_eq!(stage.app.panes.focused(), Pane::Details);
        assert!(!stage.app.panes.is_visible(Pane::Tasks));
    }
    // It comes back. What it covers is not clicked, and neither is the list, until the user had
    // the time to see it.
    stage.after(END + CAUTION);
    stage.press('<');
    for time in [0, 10, 20, 60, 90, 100, 250] {
        stage.after(time);
        stage.click(place);
        assert_eq!(stage.app.selection, selection);
        assert_eq!(stage.app.panes.focused(), Pane::Details);
    }
    stage.after(CAUTION);
    stage.click(place);
    assert_ne!(stage.app.selection, selection);
}

#[test]
fn what_does_not_change_can_be_clicked_during_the_movement() {
    let mut stage = Stage::new(full(), (200, 60));
    stage.press('<');
    stage.after(END + CAUTION);
    // The tab of the middle pane does not move while the conversation leaves.
    let tab = stage.place_of(|target| target == Target::Pane(Pane::Tasks));
    stage.press('>');
    stage.after(20);
    stage.click(tab.unwrap());
    assert_eq!(stage.app.panes.focused(), Pane::Tasks);
    // Buttons outside of the panes work, too.
    let mut stage = Stage::new(full(), (200, 60));
    stage.press('>');
    stage.after(20);
    let help = stage.place_of(|target| target == Target::Key(KeyCode::Char('?').into()));
    stage.click(help.unwrap());
    assert!(stage.app.help.is_open());
}

#[test]
fn a_link_in_a_moving_pane_is_visible_but_does_not_open() {
    let mut stage = Stage::new(full(), (120, 40));
    stage.press('>');
    let now = stage.after(20);
    let visible = stage.visible(Pane::Planner).unwrap();
    let is_link = |place: &ratatui::layout::Position| {
        let mark = now[*place].underline_color;
        theme::link_number(mark).is_some() && place.x >= 120 - visible
    };
    let link = now.area.positions().find(is_link).unwrap();
    let up = MouseEventKind::Up(MouseButton::Left);
    drag(&mut stage.app, DOWN, (link.x, link.y));
    drag(&mut stage.app, up, (link.x, link.y));
    assert_eq!(stage.app.confirming, None);
}

#[test]
fn other_changes_of_the_layout_end_a_movement_and_start_none() {
    let sliding = || {
        let mut stage = Stage::new(full(), (200, 60));
        stage.press('<');
        stage.after(30);
        assert!(stage.is_moving());
        stage
    };
    for size in [(199, 60), (200, 50), (130, 40), (80, 24), (50, 20)] {
        let mut stage = sliding();
        stage.size = size;
        stage.draw();
        assert!(!stage.is_moving(), "{size:?}");
    }
    let mut stage = sliding();
    drag(&mut stage.app, DOWN, (135, 20));
    assert_eq!(stage.app.panes.grabbed(), Some(Pane::Planner));
    stage.draw();
    assert!(!stage.is_moving(), "a border is held");
    drag(
        &mut stage.app,
        MouseEventKind::Drag(MouseButton::Left),
        (120, 20),
    );
    stage.draw();
    assert!(!stage.is_moving());

    let mut stage = sliding();
    stage.press('+');
    assert!(!stage.is_moving(), "another width");
    for key in ['b', '?'] {
        let mut stage = sliding();
        stage.press(key);
        if key == '?' {
            // The first one is only a box above the panes.
            stage.press(key);
        }
        assert!(!stage.is_moving(), "the panes are covered");
        stage.app.panes.toggle(Pane::Planner);
        stage.press(key);
        assert!(!stage.is_moving());
    }
    let mut stage = sliding();
    stage.app.panes.restore(PaneLayout {
        planner_hidden: true,
        ..PaneLayout::default()
    });
    stage.draw();
    assert!(!stage.is_moving(), "an earlier layout appears at once");
}

#[test]
fn a_movement_ends_at_its_target_if_animations_are_turned_off() {
    let begun = || {
        let mut stage = Stage::new(full(), (120, 40));
        stage.press('<');
        stage.after(50);
        stage
    };
    let mut stage = begun();
    assert!(stage.is_moving());
    let animate = |stage: &mut Stage, animations| {
        let settings = ClientSettings {
            has_architect: false,
            animations,
            notifications: true,
            models: Vec::new(),
            approach_first: ApproachSetting::Marked,
            theme: None,
            focus_mode: false,
        };
        event(&mut stage.app, Event::SettingsChanged { settings });
    };
    animate(&mut stage, false);
    let now = unnumbered(stage.draw());
    assert_eq!(stage.app.panes.moving.get(), [false; 2]);
    assert_eq!(stage.app.animations.idle(stage.start), None);
    let mut target = begun();
    assert!(now == unnumbered(target.after(1000)));

    animate(&mut stage, true);
    stage.draw();
    assert!(!stage.is_moving(), "nothing has changed since");
    stage.press('<');
    assert!(stage.is_moving());
}

#[test]
fn nothing_slides_if_it_is_turned_off() {
    let mut stage = Stage::new(full(), (120, 40));
    stage.app.animations = Animations::new(false);
    for key in ['<', '>', '<', '>'] {
        stage.press(key);
        assert_eq!(stage.app.panes.moving.get(), [false; 2]);
        assert_eq!(stage.app.animations.idle(stage.start), None);
    }
    let mut usual = full();
    for key in ['<', '>', '<', '>'] {
        press(&mut usual, key);
    }
    let now = unnumbered(stage.draw());
    assert!(now == unnumbered(frame(&usual, (120, 40))));
}

#[test]
fn a_pane_keeps_its_width_if_there_is_not_enough_room_for_all() {
    let mut app = full();
    let layout = PaneLayout {
        planner: Some(crate::layout::Share {
            columns: 70,
            of: 120,
        }),
        ..PaneLayout::default()
    };
    app.panes.restore(layout);
    let mut stage = Stage::new(app, (120, 40));
    let (tasks, _) = stage.app.panes.widths(120);
    stage.press('<');
    let now = stage.app.animations.now().unwrap();
    assert_eq!(stage.app.slides.sliding(now)[0].width, tasks);
    // The conversation gets its new width at once, and only once.
    let (_, planner) = stage.app.panes.widths(120);
    assert_eq!(stage.app.panes.settled_widths(), (0, planner));
    stage.after(40);
    stage.press('<');
    assert_eq!(stage.app.panes.settled_widths(), (0, planner));
    stage.after(END);
    assert_eq!(stage.app.panes.settled_widths().0, tasks);
}

#[test]
fn a_press_before_a_movement_does_not_hit_what_is_there_at_the_release() {
    let up = MouseEventKind::Up(MouseButton::Left);
    // Both on a task and on a free row of the list, which would bring it back.
    for wants_task in [true, false] {
        let mut stage = Stage::new(full(), (120, 40));
        let selection = stage.app.selection;
        let rows = rows_of_panes(&stage);
        let place = rows.rev().skip(1).map(|y| (10, y)).find(|place| {
            let target = stage.app.hits.borrow().target((*place).into());
            let is_other = target != selection.map(Target::Select);
            matches!(target, Some(Target::Select(_))) == wants_task && is_other
        });
        drag(&mut stage.app, DOWN, place.unwrap());
        stage.press('<');
        stage.after(20);
        drag(&mut stage.app, up, place.unwrap());
        assert_eq!(stage.app.selection, selection);
        assert!(!stage.app.panes.is_visible(Pane::Tasks));
    }
}

#[test]
fn text_can_be_selected_where_it_is_but_not_in_a_moving_pane() {
    let up = MouseEventKind::Up(MouseButton::Left);
    let select = |stage: &mut Stage, y| {
        drag(&mut stage.app, DOWN, (100, y));
        drag(
            &mut stage.app,
            MouseEventKind::Drag(MouseButton::Left),
            (110, y),
        );
        drag(&mut stage.app, up, (110, y));
        stage.app.copied.take().is_some()
    };
    let copies = |stage: &mut Stage| {
        let rows = rows_of_panes(stage);
        rows.skip(1).any(|y| select(stage, y))
    };
    let mut stage = Stage::new(full(), (120, 40));
    assert!(copies(&mut stage));
    // The middle pane shows nothing there that could be copied.
    stage.press('>');
    for time in [1, 30, 60, 80] {
        stage.after(time);
        assert!(stage.is_moving());
        assert!(!copies(&mut stage), "{time}");
    }
    stage.after(END + CAUTION);
    stage.press('>');
    stage.after(5);
    assert!(!copies(&mut stage));
    stage.after(END + CAUTION);
    assert!(copies(&mut stage));
}

#[test]
fn a_selection_in_the_conversation_slides_with_it() {
    let mut stage = Stage::new(full(), (120, 40));
    let middle = (90, 20);
    drag(&mut stage.app, DOWN, middle);
    drag(
        &mut stage.app,
        MouseEventKind::Drag(MouseButton::Left),
        (110, 22),
    );
    drag(
        &mut stage.app,
        MouseEventKind::Up(MouseButton::Left),
        (110, 22),
    );
    let selected = |buffer: &Buffer| {
        let background = theme::selection().bg.unwrap();
        let cells = buffer.content.iter();
        cells.filter(|cell| cell.bg == background).count()
    };
    let before = selected(&stage.draw());
    assert!(before > 0);
    stage.press('>');
    let part = selected(&stage.after(30));
    assert!(0 < part && part < before, "{part} of {before}");
    stage.press('>');
    assert_eq!(selected(&stage.after(END)), before);
}
