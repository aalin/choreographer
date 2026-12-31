use super::*;
use crate::app::Message;
use crate::app::tests::{event, press, respond};
use crate::board::tests::{group, hold, planned, work};
use crate::pointer::Shape;
use crate::view::tests::{at, click_at, sized};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::graph::Readiness;
use choreographer_core::protocol::{Event, Reply};

const SIZE: (u16, u16) = (200, 60);
const LEFT: MouseButton = MouseButton::Left;

fn order(app: &App, column: Column) -> Vec<i64> {
    let cards = Cards::of(app.known());
    let ids = cards.column(column).iter().map(|card| card.subject);
    ids.map(|one| match one {
        Selection::Task(task) => task.0,
        Selection::Work(work) => -work.0,
    })
    .collect()
}

/// Draws the board, so that the mouse knows where the cards are.
fn draw(app: &App) -> String {
    sized(app, SIZE.0, SIZE.1)
}

fn opened_board(app: &mut App) {
    press(app, 'b');
    draw(app);
}

/// The first line of the card at an index, and its last one.
fn card(app: &App, column: Column, index: usize) -> [Position; 2] {
    let shown = app.dragging.shown.borrow();
    let shown = shown.iter().find(|one| one.column == column).unwrap();
    let lines = &shown.cards[index].1;
    let line = |line: usize| {
        let y = shown.inner.y + (line - shown.first) as u16;
        Position::new(shown.inner.x + 4, y)
    };
    [line(lines.start), line(lines.end - 1)]
}

fn mouse(app: &mut App, position: Position, kind: MouseEventKind) -> Vec<Action> {
    let actions = app.update(at((position.x, position.y), kind));
    draw(app);
    actions
}

/// Lifts a card, and holds it above or below another one.
fn lift(app: &mut App, column: Column, from: usize, to: usize) -> Position {
    draw(app);
    let start = card(app, column, from)[0];
    let end = card(app, column, to)[usize::from(to > from)];
    mouse(app, start, MouseEventKind::Down(LEFT));
    mouse(app, end, MouseEventKind::Drag(LEFT));
    end
}

fn sent(actions: &[Action]) -> Option<(i64, Option<i64>)> {
    match actions {
        [] => None,
        [Action::Send(Command::MoveTask { task, before, .. })] => {
            Some((task.0, before.map(|before| before.0)))
        }
        _ => panic!("{actions:?}"),
    }
}

fn shift(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(KeyEvent::new(code, KeyModifiers::SHIFT)))
}

/// What the daemon announces after a move.
fn daemon_moves(app: &mut App, plan: &mut Plan, task: i64, before: i64) {
    let tasks = &mut plan.graph.tasks;
    let index = tasks.iter().position(|one| one.id.0 == task).unwrap();
    let moved = tasks.remove(index);
    let state = plan.states.remove(index);
    let place = tasks.iter().position(|one| one.id.0 == before).unwrap();
    tasks.insert(place, moved);
    plan.states.insert(place, state);
    event(app, Event::PlanChanged { plan: plan.clone() });
}

#[test]
fn a_card_gets_to_the_place_that_the_user_sees() {
    use Column::{Next, OnHold};
    let free = || planned(&[&[], &[], &[], &[]]);
    // 2 is being worked on, and 4 is on hold.
    let mixed = || {
        let mut app = planned(&[&[], &[], &[], &[], &[], &[]]);
        work(&mut app, 2, AssignmentState::Running);
        hold(&mut app, 4, "later");
        app
    };
    let held = || {
        let mut app = planned(&[&[], &[], &[], &[1]]);
        for task in [1, 3] {
            hold(&mut app, task, "later");
        }
        app
    };
    // 2 needs 1, and 4 needs 3, which is being worked on.
    let blocked = || {
        let mut app = planned(&[&[], &[1], &[], &[3], &[]]);
        work(&mut app, 3, AssignmentState::Running);
        app
    };
    let interrupted = || {
        let mut app = planned(&[&[], &[], &[]]);
        work(&mut app, 3, AssignmentState::Queued);
        app
    };
    // 1 and 3 change the same code.
    let same_code = || {
        let mut app = planned(&[&[], &[], &[]]);
        for index in [0, 2] {
            app.plan.graph.tasks[index].paths = ["src/".to_owned()].into();
        }
        app
    };
    type Case = (
        fn() -> App,
        Column,
        (usize, usize),
        Option<(i64, Option<i64>)>,
        Vec<i64>,
        Option<&'static str>,
    );
    let cases: [Case; 14] = [
        (
            free,
            Next,
            (3, 0),
            Some((4, Some(1))),
            vec![4, 1, 2, 3],
            None,
        ),
        (
            free,
            Next,
            (0, 1),
            Some((1, Some(3))),
            vec![2, 1, 3, 4],
            None,
        ),
        (free, Next, (0, 3), Some((1, None)), vec![2, 3, 4, 1], None),
        // [1, 3, 5, 6], with others between them in the plan.
        (
            mixed,
            Next,
            (0, 1),
            Some((1, Some(5))),
            vec![3, 1, 5, 6],
            None,
        ),
        (
            mixed,
            Next,
            (3, 1),
            Some((6, Some(3))),
            vec![1, 6, 3, 5],
            None,
        ),
        (
            mixed,
            Next,
            (1, 0),
            Some((3, Some(1))),
            vec![3, 1, 5, 6],
            None,
        ),
        // [1, 3, 4], where 4 waits for 1.
        (
            held,
            OnHold,
            (1, 0),
            Some((3, Some(1))),
            vec![3, 1, 4],
            None,
        ),
        (
            held,
            OnHold,
            (2, 0),
            None,
            vec![1, 3, 4],
            Some("#4 still waits for #1"),
        ),
        (
            held,
            OnHold,
            (1, 2),
            None,
            vec![1, 3, 4],
            Some("#4 still waits for #1"),
        ),
        // [1, 5, 2, 4]
        (
            blocked,
            Next,
            (2, 0),
            None,
            vec![1, 5, 2, 4],
            Some("#2 still waits for #1"),
        ),
        (
            blocked,
            Next,
            (3, 0),
            Some((4, Some(2))),
            vec![1, 5, 4, 2],
            Some("#4 still waits for #3"),
        ),
        (
            blocked,
            Next,
            (0, 3),
            Some((1, None)),
            vec![5, 1, 2, 4],
            Some("#2 still waits for #1"),
        ),
        // [3, 1, 2]
        (
            interrupted,
            Next,
            (2, 0),
            Some((2, Some(1))),
            vec![3, 2, 1],
            Some("#3 goes first, because its work has begun"),
        ),
        // [1, 2, 3]: before 1, it does not have to wait for it any more.
        (
            same_code,
            Next,
            (2, 0),
            Some((3, Some(1))),
            vec![3, 2, 1],
            None,
        ),
    ];
    for (index, (app, column, (from, to), expected, after, reason)) in cases.into_iter().enumerate()
    {
        let mut app = app();
        opened_board(&mut app);
        let end = lift(&mut app, column, from, to);
        let landing = app.dragging.held().unwrap().landing.unwrap();
        assert_eq!(landing.reason.as_deref(), reason, "case {index}");
        let shown = draw(&app);
        assert!(reason.is_none_or(|one| shown.contains(one)), "{shown}");
        assert!(shown.contains('\u{2501}'), "case {index}\n{shown}");
        assert_eq!(app.pointer.shape(), Shape::Grabbing);
        let before = order(&app, column);
        let actions = mouse(&mut app, end, MouseEventKind::Up(LEFT));
        assert_eq!(sent(&actions), expected, "case {index}");
        assert_eq!(order(&app, column), after, "case {index}");
        // The line was where the card is now.
        assert_eq!(after[landing.index], before[from], "case {index}");
        assert_eq!(app.selection, None);
    }
}

#[test]
fn a_click_still_selects() {
    let mut app = planned(&[&[], &[], &[]]);
    opened_board(&mut app);
    let [first, last] = card(&app, Column::Next, 1);
    // Along the same line, it is no drag, and also no click.
    mouse(&mut app, first, MouseEventKind::Down(LEFT));
    let beside = Position::new(first.x + 2, first.y);
    mouse(&mut app, beside, MouseEventKind::Drag(LEFT));
    assert!(app.dragging.held().is_none());
    assert_eq!(mouse(&mut app, beside, MouseEventKind::Up(LEFT)), []);
    assert_eq!(app.selection, None);
    // Back at its own place, nothing happens either.
    mouse(&mut app, first, MouseEventKind::Down(LEFT));
    mouse(&mut app, last, MouseEventKind::Drag(LEFT));
    assert!(app.dragging.held().is_some());
    assert_eq!(mouse(&mut app, first, MouseEventKind::Up(LEFT)), []);
    assert_eq!(
        (app.selection, order(&app, Column::Next)),
        (None, vec![1, 2, 3])
    );
    click_at(&mut app, first.x, first.y);
    assert_eq!(app.selection, Some(Selection::Task(TaskId(2))));
}

#[test]
fn a_drag_can_end_without_a_move() {
    let unchanged = |app: &App| assert_eq!(order(app, Column::Next), [1, 2, 3]);
    let start = || {
        let mut app = planned(&[&[], &[], &[], &[]]);
        work(&mut app, 4, AssignmentState::Running);
        opened_board(&mut app);
        let end = lift(&mut app, Column::Next, 2, 0);
        (app, end)
    };
    for code in [KeyCode::Esc, KeyCode::Char('b'), KeyCode::Down] {
        let (mut app, end) = start();
        assert_eq!(app.update(Message::Key(code.into())), []);
        assert!(app.board.is_open() && app.dragging.held().is_none());
        // The button is still pressed.
        assert_eq!(mouse(&mut app, end, MouseEventKind::Drag(LEFT)), []);
        assert_ne!(app.pointer.shape(), Shape::Grabbing);
        assert_eq!(mouse(&mut app, end, MouseEventKind::Up(LEFT)), []);
        assert_eq!(app.selection, None);
        unchanged(&app);
    }
    // Over another column.
    let (mut app, _) = start();
    let other = card(&app, Column::Working, 0)[0];
    mouse(&mut app, other, MouseEventKind::Drag(LEFT));
    assert_eq!(app.dragging.held().unwrap().landing, None);
    assert!(!draw(&app).contains('\u{2501}'));
    assert_eq!(mouse(&mut app, other, MouseEventKind::Up(LEFT)), []);
    unchanged(&app);
    // Another size.
    let (mut app, end) = start();
    sized(&app, 160, 50);
    assert!(app.dragging.held().is_none());
    assert_eq!(app.update(at((end.x, end.y), MouseEventKind::Up(LEFT))), []);
    unchanged(&app);
    // A worker takes the task.
    let (mut app, end) = start();
    work(&mut app, 3, AssignmentState::Running);
    assert!(app.dragging.held().is_none());
    let notice = app.notice.clone().unwrap();
    assert_eq!(notice, "#3 was not moved: a worker has started it");
    assert_eq!(mouse(&mut app, end, MouseEventKind::Up(LEFT)), []);
    // Its card is in a column without an order now.
    let start = card(&app, Column::Working, 0)[0];
    mouse(&mut app, start, MouseEventKind::Down(LEFT));
    let below = Position::new(start.x, start.y + 3);
    mouse(&mut app, below, MouseEventKind::Drag(LEFT));
    assert!(app.dragging.held().is_none());
}

#[test]
fn a_column_scrolls_while_a_card_is_at_its_edge() {
    let mut app = planned(&[&[][..]; 60]);
    opened_board(&mut app);
    lift(&mut app, Column::Next, 0, 2);
    let (x, inner) = {
        let shown = app.dragging.shown.borrow();
        let shown = shown.iter().find(|one| one.column == Column::Next).unwrap();
        (shown.inner.x, shown.inner)
    };
    let start = Instant::now();
    assert_eq!(app.drag_idle(start), None);
    // How far it gets in the same time.
    let scrolls = |app: &mut App, y: u16| {
        mouse(app, Position::new(x, y), MouseEventKind::Drag(LEFT));
        let before = app.board.top(Column::Next).get() as isize;
        app.dragging.scrolled = None;
        for step in 0..=40 {
            app.scroll_dragged(start + STEP * step);
            draw(app);
        }
        app.board.top(Column::Next).get() as isize - before
    };
    let slow = scrolls(&mut app, inner.bottom() - 2);
    let fast = scrolls(&mut app, inner.bottom() - 1);
    assert_eq!((slow, fast), (20, 40));
    assert_eq!(scrolls(&mut app, inner.y + 20), 0);
    assert_eq!(scrolls(&mut app, inner.y), -40);
    // At the start, there is nothing left to scroll.
    assert_eq!(scrolls(&mut app, inner.y), -20);
    assert_eq!(app.drag_idle(start), None);
}

#[test]
fn quick_presses_add_up_before_the_daemon_answers() {
    let mut app = planned(&[&[], &[], &[], &[]]);
    let mut plan = app.plan.clone();
    opened_board(&mut app);
    assert!(!draw(&app).contains("change order"));
    press(&mut app, 'j');
    assert!(draw(&app).contains("change order"));
    assert_eq!(shift(&mut app, KeyCode::Up), []);
    for (request, before, after) in [(5, 3, [2, 1, 3, 4]), (6, 4, [2, 3, 1, 4])] {
        let actions = shift(&mut app, KeyCode::Down);
        assert_eq!(sent(&actions), Some((1, Some(before))));
        app.move_requested(Some(request));
        assert_eq!(order(&app, Column::Next), after);
        assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
    }
    // The first answer does not bring back the first place.
    daemon_moves(&mut app, &mut plan, 1, 3);
    assert_eq!(order(&app, Column::Next), [2, 3, 1, 4]);
    respond(&mut app, 5, Reply::Done);
    assert_eq!(order(&app, Column::Next), [2, 3, 1, 4]);
    daemon_moves(&mut app, &mut plan, 1, 4);
    respond(&mut app, 6, Reply::Done);
    assert_eq!(order(&app, Column::Next), [2, 3, 1, 4]);
    assert!(app.dragging.moves.is_empty());
    // In a text box, the keys select text.
    press(&mut app, 'm');
    assert_eq!(shift(&mut app, KeyCode::Down), []);
    assert_eq!(order(&app, Column::Next), [2, 3, 1, 4]);
}

#[test]
fn a_refused_move_goes_back() {
    let mut app = planned(&[&[], &[], &[]]);
    opened_board(&mut app);
    let end = lift(&mut app, Column::Next, 2, 0);
    let actions = mouse(&mut app, end, MouseEventKind::Up(LEFT));
    assert_eq!(sent(&actions), Some((3, Some(1))));
    app.move_requested(Some(5));
    assert_eq!(order(&app, Column::Next), [3, 1, 2]);
    let message = "it has started".to_owned();
    respond(&mut app, 5, Reply::Error { message });
    assert_eq!(order(&app, Column::Next), [1, 2, 3]);
    let notice = app.notice.clone().unwrap();
    assert_eq!(notice, "#3 was not moved: it has started");
}

#[test]
fn a_task_on_hold_stays_on_hold() {
    let mut app = planned(&[&[], &[]]);
    hold(&mut app, 1, "a");
    hold(&mut app, 2, "b");
    opened_board(&mut app);
    press(&mut app, 'j');
    assert_eq!(sent(&shift(&mut app, KeyCode::Down)), Some((1, None)));
    assert_eq!(order(&app, Column::OnHold), [2, 1]);
    let is_held =
        |state: &choreographer_core::protocol::TaskState| state.readiness == Readiness::OnHold;
    assert!(app.plan.states.iter().all(is_held));
}

#[test]
fn a_group_moves_as_a_whole() {
    let mut app = planned(&[&[], &[], &[], &[]]);
    group(&mut app, &[2, 3]);
    opened_board(&mut app);
    // Any card of the group stands for all of it.
    for task in [2, 3] {
        for (code, before, after) in [
            (KeyCode::Up, Some(1), [2, 3, 1, 4]),
            (KeyCode::Down, None, [1, 4, 2, 3]),
        ] {
            app.selection = Some(Selection::Task(TaskId(task)));
            assert_eq!(sent(&shift(&mut app, code)), Some((task, before)));
            assert_eq!(order(&app, Column::Next), after);
            app.lose_moves();
        }
    }
    let end = lift(&mut app, Column::Next, 2, 0);
    let actions = mouse(&mut app, end, MouseEventKind::Up(LEFT));
    assert_eq!(sent(&actions), Some((3, Some(1))));
    assert_eq!(order(&app, Column::Next), [2, 3, 1, 4]);
}
