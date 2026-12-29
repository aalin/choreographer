//! Where a worker is in its task, in its own words. Workers write these texts, so all of them are
//! wrapped or cut here.

use super::style::CURRENT;
use super::{cut, draw_selectable, from_top, wrap_lines};
use crate::app::App;
use crate::bars::BarKey;
use crate::selection::{Region, decoration};
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::progress::{Note, WorkProgress};
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// The columns of a bar. Every step gets the same share, so few steps can make it shorter.
const BAR: usize = 12;
/// The end of a bar while it grows, in eighths of a column.
const PARTS: [&str; 8] = [
    "", "\u{258f}", "\u{258e}", "\u{258d}", "\u{258c}", "\u{258b}", "\u{258a}", "\u{2589}",
];
/// Above the output, a note has at most this many lines.
const NOTE: usize = 3;

/// The step that a worker is at now: its number, and its name. Nothing if nobody works on it.
fn current<'a>(app: &App, work: &'a Assignment) -> Option<(usize, &'a str)> {
    // The daemon runs the commands of the project before and after the worker.
    let is_command = |line: &String| line.starts_with("$ ");
    if work.state != AssignmentState::Running || app.latest.get(&work.id).is_some_and(is_command) {
        return None;
    }
    let progress = &work.progress;
    let step = progress.steps.get(progress.done)?;
    Some((progress.done + 1, step))
}

/// The current step where there is little space, such as "3/6 Write the tests".
pub fn short(app: &App, work: &Assignment) -> Option<String> {
    let (number, step) = current(app, work)?;
    Some(format!("{number}/{} {step}", work.progress.steps.len()))
}

/// Shows the most important part above the output of a worker, as long as it works, and returns
/// the area that is left.
pub fn draw_above(frame: &mut Frame<'_>, app: &App, work: &Assignment, area: Rect) -> Rect {
    if work.state != AssignmentState::Running || work.progress.steps.is_empty() {
        return area;
    }
    // Most of the pane belongs to the output.
    let room = usize::from(area.height) * 2 / 5;
    let mut lines = above(app, work, area.width.into(), room.saturating_sub(1));
    if lines.is_empty() {
        return area;
    }
    let line = "\u{2500}".repeat(area.width.into());
    lines.push(decoration(line.fg(theme::LINE)).into());
    let height = Constraint::Length(lines.len() as u16);
    let [top, rest] = Layout::vertical([height, Constraint::Fill(1)]).areas(area);
    draw_selectable(frame, app, Region::Progress, &lines, 0, top);
    rest
}

/// What fits into so many lines: the step first, then the bar, the newest note, the list of steps,
/// and at last the earlier notes.
fn above(app: &App, work: &Assignment, width: usize, room: usize) -> Vec<Line<'static>> {
    let progress = &work.progress;
    let mut lines: Vec<_> = heading(app, work, width).into_iter().collect();
    lines.push(bar(app, work, width));
    lines.truncate(room);
    let mut left = room - lines.len();

    let time = TimeZone::system();
    let mut newest = progress.notes.iter().rev();
    // Without its end, a note still says more than the list.
    let first = newest.next().filter(|_| left > 0);
    let mut notes = first.map_or_else(Vec::new, |note| {
        note_lines(app, note, &time, width, left.min(NOTE))
    });
    left -= notes.len();
    let steps: Vec<_> = steps(app, work, width).collect();
    if steps.len() <= left {
        left -= steps.len();
        lines.extend(steps);
        for note in newest.map(|note| note_lines(app, note, &time, width, NOTE)) {
            if note.len() > left {
                break;
            }
            left -= note.len();
            notes.extend(note);
        }
    }
    lines.extend(notes);
    lines
}

/// Everything that the worker reported.
pub fn draw_progress(
    frame: &mut Frame<'_>,
    app: &App,
    work: &Assignment,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width.into();
    let mut lines: Vec<_> = heading(app, work, width).into_iter().collect();
    lines.push(bar(app, work, width));
    lines.push(Line::default());
    lines.extend(steps(app, work, width));
    lines.push(Line::default());
    lines.push(
        cut("Notes, newest first", width)
            .fg(theme::HEADING)
            .bold()
            .into(),
    );
    let time = TimeZone::system();
    let notes = work.progress.notes.iter().rev();
    lines.extend(notes.flat_map(|note| note_lines(app, note, &time, width, usize::MAX)));
    let first = from_top(lines.len(), &app.details_scroll, area);
    draw_selectable(frame, app, Region::Details, &lines, first, area)
}

fn heading(app: &App, work: &Assignment, width: usize) -> Option<Line<'static>> {
    let (number, step) = current(app, work)?;
    let text = format!("Step {number} of {}: {step}", work.progress.steps.len());
    Some(cut(&text, width).fg(theme::WORKING).bold().into())
}

/// The filled part of a bar of `cells` columns, where `eighths` counts eighths of a column: full
/// blocks in `color`, one partial block from `PARTS`, and the rest in the color of lines.
pub fn bar_spans(eighths: usize, cells: usize, color: theme::Color) -> [Span<'static>; 3] {
    let (full, part) = (eighths / 8, eighths % 8);
    let rest = cells - full - usize::from(part > 0);
    [
        "\u{2588}".repeat(full).fg(color),
        PARTS[part].fg(color),
        "\u{2591}".repeat(rest).fg(theme::LINE),
    ]
}

/// Counts finished steps. It says nothing about the time.
fn bar(app: &App, work: &Assignment, width: usize) -> Line<'static> {
    let WorkProgress { steps, done, .. } = &*work.progress;
    let (count, done) = (steps.len(), (*done).min(steps.len()));
    let share = (BAR / count.max(1)).max(1);
    let color = if current(app, work).is_some() {
        theme::WORKING
    } else if done == count {
        theme::DONE
    } else {
        theme::SECONDARY
    };
    let text = format!("{done} of {count} steps done");
    let columns = share * count;
    if columns + 1 + text.len() > width {
        return cut(&text, width).fg(theme::SECONDARY).into();
    }
    let key = BarKey::Steps(work.id);
    let filled = app.bars.grow(&app.animations, key, columns, share * done);
    let [full, part, rest] = bar_spans((filled * 8.0) as usize, columns, color);
    Line::from(vec![
        decoration(full),
        decoration(part),
        decoration(rest),
        decoration(" "),
        text.fg(theme::SECONDARY),
    ])
}

fn steps(app: &App, work: &Assignment, width: usize) -> impl Iterator<Item = Line<'static>> {
    let current = current(app, work).map(|(number, _)| number);
    let done = work.progress.done;
    let steps = (1..).zip(&work.progress.steps);
    steps.flat_map(move |(number, step)| {
        let (mark, color) = if number <= done {
            ("\u{2713}".fg(theme::DONE), theme::SECONDARY)
        } else if current == Some(number) {
            (CURRENT.fg(theme::WORKING).bold(), theme::TEXT)
        } else {
            ("\u{25cb}".fg(theme::WAITING), theme::SECONDARY)
        };
        beside(mark, step, color, width)
    })
}

/// The time of a note, and its text beside it in at most so many lines. Notes are Markdown, like
/// everything that agents write.
fn note_lines(
    app: &App,
    note: &Note,
    zone: &TimeZone,
    width: usize,
    most: usize,
) -> Vec<Line<'static>> {
    let at = Timestamp::from_millisecond(note.at).unwrap_or_default();
    let at = at.to_zoned(zone.clone());
    let is_today = at.date() == Timestamp::now().to_zoned(zone.clone()).date();
    let format = if is_today { "%H:%M" } else { "%b %d %H:%M" };
    let time = at.strftime(format).to_string();
    let width = width.saturating_sub(time.len() + 1);
    let mut lines = app.markdown.format(&note.text, width).to_vec();
    if lines.len() > most {
        // The mark for the rest needs a column.
        let narrower = width.saturating_sub(1);
        lines = app.markdown.format(&note.text, narrower).to_vec();
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            last.push_span("…");
        }
    }
    let empty = " ".repeat(time.len() + 1);
    for (index, line) in lines.iter_mut().enumerate() {
        let start = match index {
            0 => format!("{time} ").fg(theme::HEADING),
            _ => decoration(empty.clone()),
        };
        line.spans.insert(0, start);
    }
    lines
}

/// Text that starts after a mark, also in its other lines.
fn beside(
    mark: Span<'static>,
    text: &str,
    color: theme::Color,
    width: usize,
) -> Vec<Line<'static>> {
    let start = mark.width() + 1;
    let text = text.replace(char::is_control, " ");
    let width = width.saturating_sub(start);
    let lines = wrap_lines(&text, width, Style::new().fg(color)).into_iter();
    let mut mark = Some([mark, " ".into()]);
    let lines = lines.map(|mut line| {
        let empty = || [decoration(" ".repeat(start - 1)), decoration(" ")];
        let mark = mark.take().unwrap_or_else(empty);
        line.spans.splice(0..0, mark);
        line
    });
    lines.collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::View;
    use crate::app::tests::{activity, event, planned_work, press};
    use crate::view::tests::{button, sized};
    use choreographer_core::protocol::Event;

    const SIZES: [(u16, u16); 5] = [(200, 60), (120, 40), (80, 24), (60, 20), (50, 15)];
    const STEPS: [&str; 4] = [
        "Read the code",
        "Add the table",
        "Write the tests",
        "Check it",
    ];

    fn note(at: i64, text: &str) -> Note {
        let text = text.into();
        Note { at, text }
    }

    /// Lets the worker of task 1 report that so many steps are done.
    pub fn report(app: &mut App, done: usize) {
        let mut assignment = app.assignments[0].clone();
        *assignment.progress = WorkProgress {
            steps: STEPS.map(str::to_owned).to_vec(),
            done,
            notes: vec![
                note(86_400_000 * 2, "First note."),
                note(86_400_000 * 9, "Newest note."),
            ],
        };
        event(app, Event::AssignmentChanged { assignment });
    }

    /// The selected task 1, with some output, in the details.
    pub fn reported(state: AssignmentState, done: usize) -> App {
        let mut app = planned_work(&[state]);
        report(&mut app, done);
        press(&mut app, 'j');
        press(&mut app, '2');
        event(&mut app, activity(11, "> Bash: cargo test"));
        app
    }

    fn choose(app: &mut App, view: View) {
        for _ in 0..5 {
            if app.view() == view {
                return;
            }
            press(app, 'v');
        }
        panic!("{view:?} is missing");
    }

    fn position(shown: &str, text: &str) -> usize {
        let position = shown.lines().position(|line| line.contains(text));
        position.unwrap_or_else(|| panic!("{text} is missing in\n{shown}"))
    }

    #[test]
    fn the_current_step_is_above_the_output_and_in_the_row_now() {
        for (width, height) in SIZES {
            let app = reported(AssignmentState::Running, 2);
            let shown = sized(&app, width, height);
            let now = position(&shown, " NOW ");
            let row = shown.lines().nth(now).unwrap();
            assert!(
                row.contains("\u{25cf} Task 1: 3/4 Write the tests"),
                "{shown}"
            );
            let step = position(&shown, "Step 3 of 4: Write the tests");
            assert!(step < position(&shown, "Bash cargo test"), "{shown}");
            if height >= 24 {
                position(
                    &shown,
                    "\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 2 of 4 steps done",
                );
                position(&shown, "Newest note.");
            }
            assert_eq!(shown.contains("\u{25b8} Write the tests"), height >= 40);
            assert!(!shown.contains('%'), "{shown}");
        }
    }

    #[test]
    fn a_bar_grows_in_parts_of_a_column() {
        use std::time::{Duration, Instant};
        let mut app = reported(AssignmentState::Running, 1);
        app.animations = crate::animation::Animations::new(true);
        let start = Instant::now();
        let mut draw = |time, done| {
            report(&mut app, done);
            app.animations.set_time(start + Duration::from_millis(time));
            let shown = sized(&app, 120, 40);
            let line = shown.lines().find(|line| line.contains("steps done"));
            let line = line.unwrap().to_owned();
            assert!(line.contains(&format!("{done} of 4 steps done")), "{line}");
            let end = line.split(" steps done").next().unwrap();
            let end = end.chars().rev().skip(" of 4".len() + 2);
            end.take(12).collect::<Vec<_>>().into_iter().rev().collect()
        };
        let bar = |full: usize| "\u{2588}".repeat(full) + &"\u{2591}".repeat(12 - full);
        assert_eq!([draw(0, 1), draw(10, 2)], [bar(3), bar(3)]);
        let middle: String = draw(60, 2);
        let part = middle
            .chars()
            .any(|c| PARTS.contains(&c.to_string().as_str()));
        assert!(part, "{middle}");
        assert_eq!(draw(310, 2), bar(6));
    }

    #[test]
    fn a_card_shows_the_step_in_its_only_line() {
        for (width, height) in [(200, 60), (120, 40), (80, 24), (50, 24)] {
            let mut app = reported(AssignmentState::Running, 2);
            press(&mut app, 'b');
            position(&sized(&app, width, height), "\u{25cf} 3/4 Write the");
            // After the last step, and while the project's own commands run, that says more.
            report(&mut app, 4);
            position(&sized(&app, width, height), "\u{25cf} runs cargo test");
            report(&mut app, 3);
            event(&mut app, activity(11, "$ ./check"));
            position(&sized(&app, width, height), "\u{25cf} runs ./check");
        }
    }

    #[test]
    fn the_view_has_all_steps_and_notes_with_the_newest_first() {
        for (width, height) in SIZES {
            let mut app = reported(AssignmentState::Running, 2);
            press(&mut app, '2');
            press(&mut app, 'v');
            press(&mut app, 'v');
            assert_eq!(app.view(), View::Progress);
            if height >= 24 {
                button(&app, (width, height), " \u{25b8}Progress ");
            }
            let mut shown = sized(&app, width, height);
            let current = position(&shown, "Step 3 of 4: Write the tests");
            if height >= 24 {
                let lines = [
                    "\u{2713} Add the table",
                    "\u{25b8} Write the tests",
                    "\u{25cb} Check it",
                    "Notes, newest first",
                    "Newest note.",
                ];
                let mut last = current;
                for line in lines {
                    let next = position(&shown, line);
                    assert!(next > last, "{line} in\n{shown}");
                    last = next;
                }
            }
            // The rest can be reached.
            for _ in 0..30 {
                press(&mut app, 'j');
            }
            shown = sized(&app, width, height);
            position(&shown, "First note.");
            position(&shown, "Jan ");
        }
    }

    #[test]
    fn nothing_looks_current_when_nobody_works() {
        use AssignmentState::{Cancelled, Done, Failed, InReview, NeedsInput, Queued, Reviewing};
        for state in [
            Queued, NeedsInput, Reviewing, InReview, Done, Failed, Cancelled,
        ] {
            for (width, height) in SIZES {
                for done in [2, 4] {
                    let mut app = reported(state, done);
                    choose(&mut app, View::Output);
                    let output = sized(&app, width, height);
                    assert!(!output.contains("steps done"), "{output}");
                    choose(&mut app, View::Progress);
                    let progress = sized(&app, width, height);
                    position(&progress, &format!("{done} of 4 steps done"));
                    for shown in [output, progress] {
                        for text in ["Step 3", "3/4", "\u{25b8} Write"] {
                            assert!(!shown.contains(text), "{text} with {state:?}\n{shown}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn without_a_report_nothing_changes() {
        for (width, height) in SIZES {
            let mut app = planned_work(&[AssignmentState::Running]);
            press(&mut app, 'j');
            event(&mut app, activity(11, "> Bash: cargo test"));
            assert!(!app.views().contains(&View::Progress));
            let shown = sized(&app, width, height);
            for text in ["Progress", "steps", "\u{2588}", "\u{2591}", "nknown"] {
                assert!(!shown.contains(text), "{text} in\n{shown}");
            }
            position(&shown, "Task 1 worker: runs cargo test");
            let area = Rect::new(0, 0, width, height);
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            let draw = |frame: &mut Frame<'_>| {
                assert_eq!(draw_above(frame, &app, &app.assignments[0], area), area);
            };
            terminal.draw(draw).unwrap();
        }
    }

    #[test]
    fn no_text_breaks_the_layout() {
        for text in [
            "word ".repeat(90),
            "x".repeat(500),
            "\u{6a21}\u{1f389}".repeat(200),
            "a\u{1b}[2J\n\nb\u{7}\tc\r".repeat(20),
            "e\u{301}\u{301}".repeat(100),
        ] {
            for state in [AssignmentState::Running, AssignmentState::Done] {
                let mut app = reported(state, 1);
                let progress = &mut app.assignments[0].progress;
                progress.steps = vec![text.clone(); 12];
                progress.notes = vec![note(i64::MAX, &text), note(-1, &text)];
                for key in ["", "v", "b"] {
                    key.chars().for_each(|key| drop(press(&mut app, key)));
                    for (width, height) in [(120, 40), (80, 24), (50, 15), (12, 8), (1, 1)] {
                        let shown = sized(&app, width, height);
                        assert!(!shown.contains('\u{1b}'));
                        assert_eq!(shown.lines().count(), usize::from(height));
                    }
                }
            }
        }
    }

    #[test]
    fn a_bar_counts_steps_and_fits() {
        let mut app = reported(AssignmentState::Running, 2);
        let text = |app: &App, width| bar(app, &app.assignments[0], width).to_string();
        assert_eq!(
            text(&app, 40),
            "\u{2588}".repeat(6) + &"\u{2591}".repeat(6) + " 2 of 4 steps done"
        );
        assert_eq!(text(&app, 20), "2 of 4 steps done");
        for (count, done, filled, size) in
            [(1, 0, 0, 12), (5, 1, 2, 10), (7, 6, 6, 7), (12, 12, 12, 12)]
        {
            let progress = &mut app.assignments[0].progress;
            (progress.steps, progress.done) = (vec!["x".into(); count], done);
            let shown = text(&app, 80);
            assert_eq!(shown.matches('\u{2588}').count(), filled);
            assert_eq!(shown.matches(['\u{2588}', '\u{2591}']).count(), size);
        }
    }

    #[test]
    fn a_note_that_is_cut_says_so() {
        let mut app = reported(AssignmentState::Running, 2);
        app.assignments[0].progress.notes = vec![note(0, &"word ".repeat(40))];
        let ends = |room| {
            let lines = above(&app, &app.assignments[0], 40, room);
            assert!(lines.len() <= room);
            lines
                .last()
                .map(|line| line.to_string().ends_with('\u{2026}'))
        };
        assert_eq!(ends(0), None);
        assert_eq!(ends(2), Some(false));
        assert_eq!([ends(3), ends(4), ends(5), ends(20)], [Some(true); 4]);
    }

    #[test]
    fn notes_are_markdown() {
        let mut app = reported(AssignmentState::Running, 2);
        let text = "I changed `a.rs`, see [the docs](https://a.example/docs).";
        app.assignments[0].progress.notes = vec![note(0, text)];
        for view in [View::Output, View::Progress] {
            while app.view() != view {
                press(&mut app, 'v');
            }
            let shown = sized(&app, 200, 60);
            position(&shown, "I changed a.rs, see the docs.");
        }
    }

    #[test]
    fn the_time_of_a_note_has_a_date_if_it_is_not_from_today() {
        let app = reported(AssignmentState::Running, 0);
        let time = |at| note_lines(&app, &note(at, "x"), &TimeZone::UTC, 40, 1)[0].to_string();
        assert_eq!(time(0), "Jan 01 00:00 x");
        assert_eq!(
            time(Timestamp::now().as_millisecond()).len(),
            "00:00 x".len()
        );
    }
}
