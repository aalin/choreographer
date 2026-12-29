//! What is below the mouse pointer, and the link that was selected with the keys. Both change
//! colors of a frame that is complete.

use crate::app::App;
use crate::theme;
use ratatui::Frame;
use ratatui::layout::Position;

pub fn draw_pointed(frame: &mut Frame<'_>, app: &App) {
    let under = app.draw_under();
    let hits = app.hits.borrow();
    let screen = frame.area();
    for position in under
        .cells
        .iter()
        .flat_map(|area| area.intersection(screen).positions())
    {
        // Something can be above a part of it.
        if under.target.is_none() || hits.target(position) == under.target {
            theme::point(&mut frame.buffer_mut()[position], app.pulse.has_shades);
        }
    }
}

pub fn draw_linked(frame: &mut Frame<'_>, app: &App) {
    let Some(linked) = &app.linked else {
        return;
    };
    let cells: Vec<Position> = app.hits.borrow().marked(linked.mark).collect();
    for position in cells {
        frame.buffer_mut()[position].set_bg(theme::SELECTED_TEXT);
    }
}
