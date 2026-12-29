//! The borders between the panes, and the buttons that hide and show the ones at the sides.

use super::style;
use crate::app::App;
use crate::mouse::{Area, Hits, Target};
use crate::panes::{Columns, GAP, Pane};
use crate::theme;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;

/// How many lines the handle has that shows that a border can be moved.
const HANDLE: u16 = 3;

/// Draws a handle on each border between two panes, or a line while the user moves it.
pub fn draw_borders(frame: &mut Frame<'_>, app: &App, panes: &[Rect]) {
    for (index, pair) in panes.windows(2).enumerate() {
        // The first border belongs to the tasks, if they are visible.
        let is_first = index == 0 && app.panes.is_settled(Pane::Tasks);
        let pane = if is_first { Pane::Tasks } else { Pane::Planner };
        let (left, right) = (pair[0], pair[1]);
        let border = Rect::new(left.right(), left.y, GAP, left.height);
        draw_handle(
            frame.buffer_mut(),
            border,
            app.panes.grabbed() == Some(pane),
        );
        let mut hits = app.hits.borrow_mut();
        hits.add(border, Target::Border(pane));
        // One column is hard to hit, so the free ones next to it belong to it, too.
        for x in [left.right() - 1, right.x] {
            for y in border.y..border.bottom() {
                let position = Position::new(x, y);
                let is_free = frame.buffer_mut()[position].symbol() == " "
                    && hits.target(position).is_none()
                    && matches!(hits.area(position), Some(Area::Pane(_)));
                if is_free {
                    hits.add(Rect::new(x, y, 1, 1), Target::Border(pane));
                }
            }
        }
    }
}

pub fn draw_handle(buffer: &mut Buffer, border: Rect, is_held: bool) {
    let handle = border.y + border.height.saturating_sub(HANDLE) / 2;
    for position in border.positions() {
        if is_held || (handle..handle + HANDLE).contains(&position.y) {
            let color = if is_held {
                theme::ACCENT
            } else {
                theme::SCROLLBAR
            };
            buffer[position].set_symbol("\u{2503}").set_fg(color);
        }
    }
}

/// Draws the button that hides or shows a side pane into the title at its edge, and returns what
/// is left of the line. The arrow says where the pane goes.
pub fn draw_toggle(
    frame: &mut Frame<'_>,
    hits: &mut Hits,
    pane: Pane,
    is_shown: bool,
    line: Rect,
) -> Rect {
    let is_left = pane == Pane::Tasks;
    let arrow = if is_left == is_shown {
        "\u{2039}"
    } else {
        "\u{203a}"
    };
    let button = style::switch(None, arrow, false);
    let width = style::width(&button);
    // Also the free column next to it.
    if line.width <= width + 1 {
        return line;
    }
    let (x, rest) = if is_left {
        (line.x + 1, line.x + width + 1)
    } else {
        (line.right() - width, line.x)
    };
    let place = Rect::new(x, line.y, width, 1);
    hits.add(place, Target::Toggle(pane));
    frame.render_widget(Line::from(button), place);
    Rect {
        x: rest,
        width: line.width - width - 1,
        ..line
    }
}

/// Draws the buttons at the outer edges of a title, and returns what is left of the line. A side
/// pane is hidden and shown at the same place.
pub fn draw_toggles(
    frame: &mut Frame<'_>,
    app: &App,
    hits: &mut Hits,
    shown: Pane,
    line: Rect,
) -> Rect {
    let columns = app.panes.columns.get();
    let mut rest = line;
    if columns == Columns::One {
        return rest;
    }
    let is_settled = |pane| app.panes.is_settled(pane);
    if shown == Pane::Tasks {
        rest = draw_toggle(frame, hits, Pane::Tasks, true, rest);
    } else if !is_settled(Pane::Tasks) && line.x == 0 {
        rest = draw_toggle(frame, hits, Pane::Tasks, false, rest);
    }
    // Two panes have no place for the conversation of its own, only a tab.
    if columns == Columns::Three {
        match shown {
            Pane::Planner => rest = draw_toggle(frame, hits, Pane::Planner, true, rest),
            Pane::Details if !is_settled(Pane::Planner) => {
                rest = draw_toggle(frame, hits, Pane::Planner, false, rest);
            }
            _ => {}
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use crate::app::tests::{planned_work, press, says};
    use crate::app::{App, Message, View};
    use crate::panes::Pane;
    use crate::theme;
    use crate::view::tests::{button, cells, click_at, drag, planned, sized};
    use choreographer_core::assignment::AssignmentState::Running;
    use choreographer_core::protocol::Speaker;
    use ratatui::crossterm::event::{KeyCode, MouseButton, MouseEventKind};

    const DOWN: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
    const DRAG: MouseEventKind = MouseEventKind::Drag(MouseButton::Left);
    const UP: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

    /// Presses the button at the first place, moves over the others, and releases it.
    fn drag_over(app: &mut App, size: (u16, u16), places: &[(u16, u16)]) {
        for (index, place) in places.iter().enumerate() {
            sized(app, size.0, size.1);
            drag(app, if index == 0 { DOWN } else { DRAG }, *place);
        }
        drag(app, UP, places[places.len() - 1]);
        sized(app, size.0, size.1);
    }

    /// How many cells of the border in a column have a line, and whether it is highlighted.
    fn line(app: &App, size: (u16, u16), column: u16) -> (usize, bool) {
        let rows = cells(app, size.0, size.1);
        let cells = rows.iter().map(|row| &row[usize::from(column)]);
        let line: Vec<_> = cells.filter(|cell| cell.symbol() == "\u{2503}").collect();
        let is_held = line.iter().any(|cell| cell.fg == theme::ACCENT);
        (line.len(), is_held)
    }

    #[test]
    fn every_border_can_be_dragged() {
        for (size, from, to, widths) in [
            ((80, 24), 28, 40, (40, 0)),
            ((200, 60), 52, 40, (40, 64)),
            ((200, 60), 135, 120, (52, 79)),
        ] {
            let mut app = planned_work(&[Running]);
            assert_eq!(line(&app, size, from), (3, false));
            drag(&mut app, DOWN, (from, 12));
            assert!(line(&app, size, from).1);
            // Over other panes, and to another line.
            for column in [from + 3, to] {
                drag(&mut app, DRAG, (column, 5));
                let (length, is_held) = line(&app, size, column);
                assert!(length > 10 && is_held, "it follows at once");
            }
            drag(&mut app, UP, (to, 5));
            assert_eq!(line(&app, size, to), (3, false));
            assert_eq!(app.panes.widths(size.0), widths);
            assert_eq!(app.panes.focused(), Pane::Tasks);
        }
    }

    #[test]
    fn only_free_columns_beside_a_border_belong_to_it() {
        let size = (120, 30);
        let mut app = planned_work(&[Running; 2]);
        sized(&app, size.0, size.1);
        for column in [29, 30, 31] {
            drag(&mut app, DOWN, (column, 20));
            assert_eq!(app.panes.grabbed(), Some(Pane::Tasks), "{column}");
            drag(&mut app, UP, (column, 20));
        }
        // A scrollbar, a row that can be selected, and the title.
        let mut app = planned_work(&[Running; 30]);
        for row in [3, 8, 20] {
            sized(&app, size.0, size.1);
            drag(&mut app, DOWN, (29, row));
            assert_eq!(app.panes.grabbed(), None, "{row}");
        }
    }

    #[test]
    fn a_drag_does_only_what_it_started_with() {
        let size = (120, 30);
        let mut app = planned(&[&[], &[1], &[2], &[3]]);
        app.panes.focus(Pane::Tasks);
        sized(&app, size.0, size.1);
        let (pan, selection) = (app.pan.get(), app.selection);
        drag_over(&mut app, size, &[(30, 15), (60, 12), (5, 3), (35, 20)]);
        assert_eq!(app.panes.widths(size.0).0, 35);
        assert_eq!((app.pan.get(), app.selection), (pan, selection));
        assert_eq!(app.view(), View::Graph);
        assert_eq!(app.panes.focused(), Pane::Tasks);

        // The other way round, over both borders.
        drag_over(&mut app, size, &[(60, 15), (35, 15), (20, 15), (81, 15)]);
        assert_eq!(app.panes.widths(size.0).0, 35);
        // After the end, the mouse holds nothing.
        drag(&mut app, DRAG, (50, 15));
        assert_eq!(app.panes.widths(size.0).0, 35);
    }

    #[test]
    fn a_text_box_survives_a_drag() {
        for size in [(120, 30), (80, 24)] {
            let mut app = planned_work(&[Running]);
            press(&mut app, 'm');
            app.update(Message::Paste("one two".into()));
            let border = {
                sized(&app, size.0, size.1);
                app.panes.widths(size.0).0
            };
            drag_over(&mut app, size, &[(border, 12), (100, 27), (border + 5, 12)]);
            assert_eq!(app.panes.widths(size.0).0, border + 5);
            assert!(app.drafts.is_empty());
            // Nothing is selected, or this would replace it.
            press(&mut app, '=');
            assert_eq!(app.form.as_ref().unwrap().text(), "one two=");
            // Hiding the tasks is not about the message either.
            let (first, _, row) = button(&app, size, " \u{2039} ");
            click_at(&mut app, first, row);
            assert!(!app.panes.is_visible(Pane::Tasks));
            assert_eq!(app.form.as_ref().unwrap().text(), "one two=");
        }
        // Its own pane can only be hidden without it.
        let mut app = planned_work(&[Running]);
        press(&mut app, 'm');
        app.update(Message::Paste("one".into()));
        let (first, _, row) = button(&app, (120, 30), " \u{203a} ");
        click_at(&mut app, first, row);
        assert!(!app.panes.is_visible(Pane::Planner));
        assert_eq!(app.form, None);
        press(&mut app, 'm');
        assert_eq!(app.form.unwrap().text(), "one");
    }

    #[test]
    fn a_double_click_resets_a_border() {
        let mut app = planned_work(&[Running]);
        drag_over(&mut app, (120, 30), &[(81, 15), (75, 15)]);
        assert_eq!(app.panes.widths(120), (30, 44));
        for _ in 0..2 {
            drag_over(&mut app, (120, 30), &[(75, 15)]);
        }
        assert_eq!(app.panes.widths(120), (30, 38));
    }

    #[test]
    fn a_question_is_not_answered_by_a_drag() {
        let mut app = planned_work(&[Running]);
        press(&mut app, 'j');
        press(&mut app, 'c');
        assert!(app.confirming.is_some());
        drag_over(&mut app, (120, 30), &[(30, 20), (35, 20)]);
        assert!(app.confirming.is_some());
        assert_eq!(app.panes.widths(120).0, 35);
    }

    #[test]
    fn keys_resize_the_panes_and_say_when_they_cannot() {
        let mut app = planned_work(&[Running]);
        sized(&app, 120, 30);
        press(&mut app, '+');
        assert_eq!(app.panes.widths(120), (32, 38));
        for _ in 0..4 {
            assert_eq!(app.notice, None);
            press(&mut app, '-');
        }
        assert_eq!(app.panes.widths(120), (25, 38));
        press(&mut app, '-');
        assert!(app.notice.as_ref().unwrap().contains("narrower"));
        press(&mut app, '=');
        assert_eq!((app.panes.widths(120), &app.notice), ((30, 38), &None));
        press(&mut app, 'b');
        press(&mut app, '+');
        press(&mut app, 'b');
        assert_eq!(app.panes.widths(120).0, 30, "the board has no such panes");
    }

    #[test]
    fn there_is_no_border_without_two_panes() {
        let size = (120, 30);
        let mut app = planned_work(&[Running]);
        for key in ['b', '?'] {
            press(&mut app, key);
            sized(&app, size.0, size.1);
            for column in 0..size.0 {
                let target = app.hits.borrow().target((column, 15).into());
                assert!(!matches!(target, Some(super::Target::Border(_))), "{key}");
            }
            app.update(Message::Key(KeyCode::Esc.into()));
        }
        assert_eq!((0..50).map(|x| line(&app, (50, 30), x).0).sum::<usize>(), 0);
    }

    #[test]
    fn the_buttons_hide_and_show_the_sides_at_the_same_place() {
        for size in [(60, 24), (80, 24), (120, 40), (200, 60)] {
            let mut app = planned_work(&[Running]);
            press(&mut app, '2');
            says(&mut app, 1, Speaker::Planner, "Hello.");
            let mut sides = vec![(Pane::Tasks, "\u{2039}", "\u{203a}")];
            if size.0 >= 120 {
                sides.push((Pane::Planner, "\u{203a}", "\u{2039}"));
            }
            // Hidden one after the other, so that both are hidden once.
            let mut places = Vec::new();
            for (pane, hide, _) in &sides {
                let rows = cells(&app, size.0, size.1);
                assert!(
                    rows.iter()
                        .any(|row| row.iter().any(|c| c.symbol() == *hide))
                );
                let x = if *pane == Pane::Tasks { 2 } else { size.0 - 3 };
                let is_title =
                    |row: &Vec<ratatui::buffer::Cell>| row[usize::from(x)].symbol() == *hide;
                let row = rows.iter().position(is_title).unwrap() as u16;
                click_at(&mut app, x, row);
                assert!(!app.panes.is_visible(*pane));
                button(&app, size, " b Board ");
                button(&app, size, " \u{25b8}2 Details ");
                places.push((x, row));
            }
            for ((pane, _, show), (x, row)) in sides.iter().zip(places) {
                let rows = cells(&app, size.0, size.1);
                assert_eq!(rows[usize::from(row)][usize::from(x)].symbol(), *show);
                click_at(&mut app, x, row);
                assert!(app.panes.is_visible(*pane));
                assert_eq!(app.panes.focused(), Pane::Details);
            }
        }
    }

    #[test]
    fn all_titles_and_buttons_fit_into_the_narrowest_panes() {
        for size in [(60, 24), (80, 24), (120, 40), (200, 60)] {
            for hidden in [None, Some('<'), Some('>')] {
                for focus in ['1', '2', '3'] {
                    let mut app = planned_work(&[Running]);
                    // The middle takes all it can get, and then gives all it can.
                    for key in ['+', '-'] {
                        press(&mut app, '2');
                        sized(&app, size.0, size.1);
                        (0..100).for_each(|_| drop(press(&mut app, key)));
                        press(&mut app, focus);
                        let before = app.panes.layout();
                        if let Some(hidden) = hidden.filter(|key| *key == '<' || size.0 >= 120) {
                            press(&mut app, hidden);
                        }
                        button(&app, size, " b Board ");
                        let shown = sized(&app, size.0, size.1);
                        for name in ["1 Tasks", "2 Details", "3 Planner"] {
                            assert!(shown.contains(&format!("{name} ")), "{name} in\n{shown}");
                        }
                        app.panes.restore(before);
                    }
                }
            }
        }
    }
}
