use super::*;
use crate::animation::Animations;
use crate::app::help::Help;
use crate::app::related::Row;
use crate::app::tests::{opened, planned_work, press};
use crate::app::{Action, App, Confirm, Message, Selection, View};
use crate::form::{Form, Purpose};
use crate::links::LinkBackend;
use crate::mouse::Target;
use crate::panes::Pane;
use crate::pointer::Shape;
use crate::theme;
use crate::view;
use crate::view::tests::{cells, click_at, sized};
use choreographer_client::images::Draft;
use choreographer_core::assignment::AssignmentState;
use choreographer_core::image::{Image, ImageId};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{ChatMessage, Event, ServerMessage, Speaker};
use image::{ImageFormat, Rgba, RgbaImage};
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::{Terminal, TerminalOptions, Viewport};
use std::io::{self, Write};
use std::rc::Rc;
use std::time::Instant;
use tempfile::TempDir;

pub const SIZE: (u16, u16) = (120, 40);

fn attached(id: i64, file: &str) -> Image {
    Image {
        id: ImageId(id),
        name: format!("shot {id}.png"),
        file: file.into(),
    }
}

/// Writes an image of 320 to 160 pixels, which needs 30 to 8 cells.
pub fn write(directory: &Path, file: &str) {
    let format = ImageFormat::from_path(file).unwrap();
    let picture = DynamicImage::from(RgbaImage::from_pixel(320, 160, Rgba([200, 9, 9, 255])));
    let picture = match format {
        ImageFormat::Jpeg => picture.into_rgb8().into(),
        _ => picture,
    };
    picture
        .save_with_format(directory.join(file), format)
        .unwrap();
}

fn message(id: i64, text: &str, images: Vec<Image>) -> ChatMessage {
    ChatMessage {
        id,
        speaker: Speaker::User,
        text: text.into(),
        at: 0,
        is_unfinished: false,
        for_architect: false,
        asks: Vec::new(),
        closes: None,
        settled_by: None,
        agent: None,
        revision: None,
        images,
    }
}

/// A conversation in a terminal that can show images, with the directory for them.
fn chat(messages: Vec<ChatMessage>) -> (TempDir, App) {
    let temp = tempfile::tempdir().unwrap();
    let mut app = opened(ProjectState::Active, &[]);
    app.previews.support();
    app.previews.open(temp.path().into());
    app.chat.messages = messages;
    app.panes.focus(Pane::Planner);
    (temp, app)
}

/// Draws until every image that is near is in the terminal. Returns what was written for them.
pub fn settle(app: &App) -> String {
    let mut written = String::new();
    loop {
        written.push_str(&app.previews.send());
        sized(app, SIZE.0, SIZE.1);
        let (removed, loads) = app.previews.settle();
        written.push_str(&removed);
        let is_done = loads.is_empty() && app.previews.idle().is_none();
        for load in loads {
            app.previews.loaded(load.run());
        }
        if is_done {
            return written;
        }
    }
}

/// The first cell of every row of a preview.
pub fn rows(app: &App) -> Vec<(u16, u16)> {
    let mut found = Vec::new();
    for (y, row) in (0..).zip(cells(app, SIZE.0, SIZE.1)) {
        let mut row = row.iter();
        let x = row.position(|cell| graphics::is_placeholder(cell.symbol()));
        found.extend(x.map(|x| (x as u16, y)));
    }
    found
}

/// The text of the screen without what images and their places look like.
fn others(app: &App) -> Vec<String> {
    let rows = cells(app, SIZE.0, SIZE.1);
    let rows = rows.iter().map(|row| {
        let symbols = row.iter().map(|cell| match cell.symbol() {
            symbol if graphics::is_placeholder(symbol) => " ",
            symbol => symbol,
        });
        symbols.collect()
    });
    rows.collect()
}

pub fn find(app: &App, text: &str) -> (u16, u16) {
    let shown = others(app);
    let place = (0..).zip(&shown).find_map(|(y, row)| {
        let start = row.find(text)?;
        Some((row[..start].chars().count() as u16, y))
    });
    place.unwrap_or_else(|| panic!("no {text:?} in\n{}", shown.join("\n")))
}

#[test]
fn a_preview_keeps_its_proportions_and_is_never_larger_than_the_image() {
    let fit =
        |size, room| Fit::new(size, (8, 16), LARGEST, room).map(|fit| (fit.columns, fit.rows));
    for (size, room, expected) in [
        ((3000, 1000), 80, Some((30, 5))),
        ((1000, 3000), 80, Some((6, 8))),
        ((320, 160), 80, Some((30, 8))),
        ((320, 160), 10, Some((10, 3))),
        ((16, 16), 80, Some((2, 1))),
        ((1, 100_000), 80, Some((1, 8))),
        ((320, 160), 3, None),
        ((0, 5), 80, None),
    ] {
        assert_eq!(fit(size, room), expected, "{size:?} in {room}");
    }
}

#[test]
fn all_formats_are_scaled() {
    let temp = tempfile::tempdir().unwrap();
    for file in ["a.png", "a.jpg", "a.gif", "a.webp"] {
        write(temp.path(), file);
        let path = temp.path().join(file);
        let fit = Fit::new(size(&path).unwrap(), (8, 16), LARGEST, 80).unwrap();
        let pixels = decode(&path, fit).unwrap();
        assert_eq!((pixels.width, pixels.height), (240, 120), "{file}");
        assert_eq!(pixels.rgba.len(), 240 * 120 * 4);
        assert!(pixels.rgba[0] > 150 && pixels.rgba[1] < 60, "{file}");
    }
}

#[test]
fn a_place_has_the_same_height_before_and_after_loading() {
    let images = vec![attached(1, "a.png"), attached(2, "b.png")];
    let (temp, app) = chat(vec![
        message(1, "Before", Vec::new()),
        message(2, "Look", images),
        message(3, "After", Vec::new()),
    ]);
    write(temp.path(), "a.png");
    write(temp.path(), "b.png");
    let before = others(&app);
    assert!(rows(&app).is_empty(), "nothing is there yet");
    let written = settle(&app);
    assert_eq!(others(&app), before);
    assert_eq!(rows(&app).len(), 16);
    assert_eq!(written.matches("a=T").count(), 2, "each is sent once");
    assert_eq!(settle(&app), "");
}

#[derive(Clone, Default)]
struct Output(Rc<RefCell<Vec<u8>>>);
impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Every cell of a picture has the color that says which one it is.
fn assert_colored(written: &str) {
    assert!(written.contains('\u{10eeee}'));
    let [_, r, g, b] = theme::link_number(graphics::color()).unwrap().to_be_bytes();
    for (start, _) in written.match_indices('\u{10eeee}') {
        let before = &written[..start];
        let color = &before[before.rfind("38;2;").unwrap()..];
        assert!(color.starts_with(&format!("38;2;{r};{g};{b}")), "{color:?}");
    }
}

#[test]
fn an_image_shares_a_message_with_a_link() {
    let text = "See [the docs](https://a.example/x)";
    let (temp, app) = chat(vec![message(1, text, vec![attached(1, "a.png")])]);
    write(temp.path(), "a.png");
    settle(&app);
    // The mouse changes the colors of what is below it, but never those of a picture.
    let (x, y) = rows(&app)[0];
    let mut app = app;
    app.point((x, y).into());

    let output = Output::default();
    let backend = LinkBackend::new(output.clone(), app.markdown.links().clone());
    let viewport = Viewport::Fixed(Rect::new(0, 0, SIZE.0, SIZE.1));
    let mut terminal = Terminal::with_options(backend, TerminalOptions { viewport }).unwrap();
    terminal.draw(|frame| view::draw(frame, &app)).unwrap();
    let written = String::from_utf8(output.0.borrow().clone()).unwrap();

    assert_eq!(written.matches(";https://a.example/x\x1b\\").count(), 1);
    assert!(!written.contains("\x1b[58"), "a mark is no color");
    assert_eq!(written.matches('\u{10eeee}').count(), 30 * 8);
    assert_colored(&written);
    for row in 0..8 {
        assert!(written.contains(&graphics::placeholder(graphics::FIRST_PREVIEW, row, 29)));
    }
}

#[test]
fn a_preview_is_cut_while_scrolling_and_removed_far_away() {
    let mut messages = vec![message(1, "Look", vec![attached(1, "a.png")])];
    messages.extend((2..200).map(|id| message(id, "More", Vec::new())));
    let (temp, mut app) = chat(messages);
    write(temp.path(), "a.png");
    assert_eq!(settle(&app), "", "it is far away");
    app.chat.follow.move_by(isize::MIN);
    assert!(settle(&app).contains("a=T"));
    assert_eq!(rows(&app).len(), 8);
    let top = rows(&app)[0].1;
    app.chat.follow.move_by(isize::try_from(top).unwrap() - 2);
    let left = rows(&app).len();
    assert!((1..8).contains(&left), "{left}");
    // The lower part is left.
    let grid = cells(&app, SIZE.0, SIZE.1);
    let (x, y) = rows(&app)[left - 1];
    let symbol = grid[y as usize][x as usize].symbol();
    assert_eq!(symbol, graphics::placeholder(graphics::FIRST_PREVIEW, 7, 0));

    app.chat.follow.move_by(isize::MAX);
    assert!(settle(&app).contains("a=d,d=I"));
    app.chat.follow.move_by(isize::MIN);
    assert!(settle(&app).contains("a=T"));
    app.help = Help::Complete;
    assert!(settle(&app).contains("a=d,d=I"), "nothing stays below");
    assert!(rows(&app).is_empty());
    app.help = Help::Closed;
    assert!(settle(&app).contains("a=T"));
    assert!(app.previews.used().end().contains("a=d,d=I"));
}

#[test]
fn previews_are_sent_again_when_the_terminal_has_lost_them() {
    let (temp, app) = chat(vec![message(1, "look", vec![attached(1, "a.png")])]);
    write(temp.path(), "a.png");
    assert!(!settle(&app).is_empty());
    let shown = rows(&app);
    assert_eq!((shown.len(), settle(&app)), (8, String::new()));
    app.previews.lost();
    assert!(rows(&app).is_empty());
    assert!(!settle(&app).is_empty());
    assert_eq!(rows(&app), shown);
}

#[test]
fn what_cannot_be_decoded_only_shows_its_name() {
    let images = [
        "missing.png",
        "text.png",
        "huge.gif",
        "cut.png",
        "../out.png",
    ];
    let images = (1..).zip(images);
    let images = images.map(|(id, file)| attached(id, file)).collect();
    let (temp, app) = chat(vec![message(1, "Look", images)]);
    let directory = temp.path();
    fs::write(directory.join("text.png"), "a text").unwrap();
    // It says that it has 65535 to 65535 pixels.
    fs::write(
        directory.join("huge.gif"),
        b"GIF89a\xff\xff\xff\xff\x00\x00\x00\x3b",
    )
    .unwrap();
    write(directory, "cut.png");
    let whole = fs::read(directory.join("cut.png")).unwrap();
    fs::write(directory.join("cut.png"), &whole[..60]).unwrap();
    assert_eq!(settle(&app), "");
    let first = find(&app, "[image 1: shot 1.png]").1;
    for id in 2..=5 {
        let (_, y) = find(&app, &format!("[image {id}: shot {id}.png]"));
        assert_eq!(y, first + id - 1, "there is no place for a picture");
    }
}

#[test]
fn only_files_in_the_directory_are_opened() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("images");
    fs::create_dir_all(directory.join("sub")).unwrap();
    for file in ["images/a.png", "images/sub/b.png", "out.png"] {
        write(temp.path(), file);
    }
    std::os::unix::fs::symlink(temp.path().join("out.png"), directory.join("link.png")).unwrap();
    let previews = Previews::default();
    assert_eq!(previews.path("a.png"), None, "no project is open");
    previews.open(directory.clone());
    let absolute = directory.join("a.png");
    let absolute = absolute.to_str().unwrap();
    for file in [
        "../out.png",
        "sub/b.png",
        "link.png",
        "sub",
        "",
        ".",
        absolute,
    ] {
        assert_eq!(previews.path(file), None, "{file}");
    }
    let path = fs::canonicalize(directory.join("a.png")).unwrap();
    assert_eq!(previews.path("a.png"), Some(path));
}

#[test]
fn clicks_and_keys_open_the_image_in_the_chat() {
    let images = vec![attached(1, "a.png"), attached(2, "b.png")];
    let (temp, mut app) = chat(vec![message(1, "Look", images)]);
    write(temp.path(), "a.png");
    write(temp.path(), "b.png");
    let open = |id: i64, file: &str| Action::OpenImage {
        path: fs::canonicalize(temp.path().join(file)).unwrap(),
        name: format!("shot {id}.png"),
    };
    settle(&app);
    let (x, y) = rows(&app)[9];
    assert_eq!(click_at(&mut app, x + 3, y), [open(2, "b.png")]);
    let (x, y) = find(&app, "[image 1");
    assert_eq!(click_at(&mut app, x, y), [open(1, "a.png")]);

    app.panes.focus(Pane::Planner);
    for expected in [open(1, "a.png"), open(2, "b.png")] {
        press(&mut app, 'L');
        assert!(sized(&app, SIZE.0, SIZE.1).contains(" enter open image "));
        let actions = app.update(Message::Key(KeyCode::Enter.into()));
        assert_eq!(actions, [expected]);
    }
    fs::remove_file(temp.path().join("a.png")).unwrap();
    let (x, y) = find(&app, "[image 1");
    assert_eq!(click_at(&mut app, x, y), []);
    let notice = app.notice.as_deref().unwrap();
    assert_eq!(notice, "The file of shot 1.png is not there any more");
}

#[test]
fn an_image_of_a_task_is_opened_or_removed() {
    let temp = tempfile::tempdir().unwrap();
    write(temp.path(), "a.png");
    let mut app = planned_work(&[AssignmentState::Running]);
    app.previews.support();
    app.previews.open(temp.path().into());
    let task = app.plan.graph.tasks[0].id;
    app.plan.graph.tasks[0].images.push(attached(7, "a.png"));
    press(&mut app, 'j');
    assert_eq!(app.selection, Some(Selection::Task(task)));
    app.panes.focus(Pane::Details);
    while app.view() != View::Instructions {
        press(&mut app, 'v');
    }
    assert!(settle(&app).contains("a=T"));
    let open = Action::OpenImage {
        path: fs::canonicalize(temp.path().join("a.png")).unwrap(),
        name: "shot 7.png".into(),
    };
    let (x, y) = rows(&app)[0];
    assert_eq!(rows(&app).len(), 8);
    assert_eq!(click_at(&mut app, x, y + 7), std::slice::from_ref(&open));

    let row = Row::Image(ImageId(7));
    let remove = Some(Confirm::RemoveImage(task, ImageId(7)));
    let (x, y) = find(&app, "\u{2717} ");
    assert_eq!(
        app.hits.borrow().target((x, y).into()),
        Some(Target::Related(row))
    );
    assert_eq!(click_at(&mut app, x, y), []);
    assert_eq!(app.confirming, remove);
    press(&mut app, 'n');

    while app.related_row() != Some(row) {
        press(&mut app, ']');
    }
    sized(&app, SIZE.0, SIZE.1);
    let actions = app.update(Message::Key(KeyCode::Enter.into()));
    assert_eq!(actions, [open]);
    press(&mut app, 'x');
    assert_eq!(app.confirming, remove);
}

#[test]
fn links_and_previews_work_while_their_message_appears() {
    let (temp, mut app) = chat(vec![message(1, "Earlier", Vec::new())]);
    write(temp.path(), "a.png");
    app.animations = Animations::new(true);
    app.pulse.has_shades = true;
    let start = Instant::now();
    app.animations.set_time(start);
    settle(&app);
    let text = "See [the docs](https://a.example/x)";
    let message = message(2, text, vec![attached(1, "a.png")]);
    app.update(Message::Server(ServerMessage::Event(Box::new(
        Event::Chat { message },
    ))));
    settle(&app);
    let new = cells(&app, SIZE.0, SIZE.1).concat();
    let (x, y) = find(&app, "the docs");
    click_at(&mut app, x, y);
    // The text is not the address, so the user is asked.
    assert!(matches!(app.confirming.take(), Some(Confirm::Open(_))));

    app.animations.set_time(start + Duration::from_secs(1));
    let finished = cells(&app, SIZE.0, SIZE.1).concat();
    assert_ne!(new, finished, "it was appearing");
    let mut previews = 0;
    for (new, finished) in new.iter().zip(&finished) {
        assert_eq!(new.symbol(), finished.symbol());
        assert_eq!(new.underline_color, finished.underline_color);
        if graphics::is_placeholder(new.symbol()) {
            assert_eq!(new, finished);
            previews += 1;
        }
    }
    assert_eq!(previews, 30 * 8);
}

/// Images of a message, whose files are in a directory of their own.
fn drafts<const N: usize>(files: [&str; N]) -> (TempDir, [Draft; N]) {
    let temp = tempfile::tempdir().unwrap();
    let drafts = files.map(|file| {
        write(temp.path(), file);
        Draft::new(temp.path().join(file), file)
    });
    (temp, drafts)
}

fn write_message(app: &mut App, text: &str, images: &[Draft]) {
    let mut form = Form::new(Purpose::Message, text);
    form.images = images.to_vec();
    app.form = Some(form);
}

/// The mark of the picture at a position, which says which one it is.
fn picture(app: &App, (x, y): (u16, u16)) -> Option<char> {
    let grid = cells(app, SIZE.0, SIZE.1);
    let symbol = grid[usize::from(y)][usize::from(x)].symbol();
    let is_picture = graphics::is_placeholder(symbol);
    symbol.chars().last().filter(|_| is_picture)
}

#[test]
fn a_draft_and_an_image_of_the_project_can_have_the_same_file_name() {
    let (temp, mut app) = chat(vec![message(1, "Look", vec![attached(1, "1.png")])]);
    let (_drafts, images) = drafts(["1.png"]);
    let blue = RgbaImage::from_pixel(320, 160, Rgba([9, 9, 200, 255]));
    blue.save(temp.path().join("1.png")).unwrap();
    write_message(&mut app, "", &images);
    assert_eq!(settle(&app).matches("a=T").count(), 2);
    assert_eq!(rows(&app).len(), 8 + 4);

    let previews = app.previews.previews.borrow();
    let color = |source: Source| {
        let mut all = previews.iter();
        let (key, preview) = all.find(|(key, _)| key.0 == source).unwrap();
        let State::Ready(pixels) = &preview.state else {
            panic!("it is not loaded");
        };
        let first = [pixels.rgba[0], pixels.rgba[1], pixels.rgba[2]];
        (first, key.1.columns, key.1.rows)
    };
    assert_eq!(color(Source::from(&images[0])), ([200, 9, 9], 16, 4));
    let sent = Source::from(&attached(1, "1.png"));
    assert_eq!(color(sent), ([9, 9, 200], 30, 8));
}

#[test]
fn images_of_the_message_are_side_by_side_and_keep_their_previews() {
    let (_temp, mut app) = chat(Vec::new());
    let (_drafts, images) = drafts(["a.png", "b.png"]);
    write_message(&mut app, "Look", &images);
    let before = others(&app);
    assert!(rows(&app).is_empty());
    settle(&app);
    assert_eq!(others(&app), before, "nothing moves");
    let first = find(&app, "[image 1: a");
    let second = find(&app, "[image 2: b");
    assert_eq!(first.1, second.1);
    let above = |(x, y): (u16, u16)| (x, y - 1);
    let kept = picture(&app, above(second)).unwrap();
    assert_ne!(picture(&app, above(first)), Some(kept));
    assert_eq!(rows(&app).len(), 4);

    assert_eq!(click_at(&mut app, first.0, first.1), []);
    let written = settle(&app);
    assert_eq!(written.matches("a=d,d=I").count(), 1);
    assert!(!written.contains("a=T"), "the other one is still there");
    let left = find(&app, "[image 1: b.png \u{2717}]");
    assert_eq!(picture(&app, above(left)), Some(kept));

    // Without the focus, it is still there. When the message is gone, it is not.
    app.drafts.extend(app.form.take());
    assert_eq!(settle(&app), "");
    assert_eq!(rows(&app).len(), 4);
    app.drafts.clear();
    assert!(settle(&app).contains("a=d,d=I"));
}

#[test]
fn a_low_pane_shows_only_the_names_above_the_text() {
    let (_temp, mut app) = chat(Vec::new());
    let (_drafts, images) = drafts(["a.png"]);
    write_message(&mut app, "one\ntwo\nthree\nfour\nfive\nsix", &images);
    settle(&app);
    let shown = |app: &App, height: u16| {
        let grid = cells(app, SIZE.0, height);
        let cells = grid.iter().flatten();
        let pictures = cells.filter(|cell| graphics::is_placeholder(cell.symbol()));
        let pictures = pictures.count();
        let screen = sized(app, SIZE.0, height);
        let lines = ["one", "two", "three", "four", "five", "six"];
        let lines = lines.iter().filter(|line| screen.contains(*line)).count();
        assert!(screen.contains("[image 1: a.png \u{2717}]"), "{screen}");
        (pictures, lines)
    };
    let mut changes = 0;
    let mut had_preview = false;
    for height in 16..=SIZE.1 {
        let with = shown(&app, height);
        let has_preview = with.0 > 0;
        if has_preview {
            assert_eq!(with.0, 16 * 4);
            assert!(with.1 >= 3, "{with:?} at {height}");
        } else {
            app.previews.is_supported.set(false);
            assert_eq!(shown(&app, height), with, "as without previews");
            app.previews.support();
        }
        changes += usize::from(has_preview != had_preview);
        had_preview = has_preview;
    }
    assert!(had_preview);
    assert_eq!(changes, 1);
}

#[test]
fn a_click_on_a_preview_in_the_message_box_opens_the_image() {
    let (_temp, mut app) = chat(Vec::new());
    let (_drafts, images) = drafts(["a.png"]);
    write_message(&mut app, "Look", &images);
    settle(&app);
    let (x, y) = rows(&app)[0];
    app.point((x, y).into());
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.pointer.shape(), Shape::Hand);
    let open = Action::OpenImage {
        path: images[0].path().into(),
        name: "a.png".into(),
    };
    assert_eq!(click_at(&mut app, x + 15, y + 3), [open]);
    let form = app.form.as_ref().unwrap();
    assert_eq!((form.text().as_str(), form.images.len()), ("Look", 1));

    // The picture keeps its color below the mouse, although it is no link.
    let output = Output::default();
    let backend = LinkBackend::new(output.clone(), app.markdown.links().clone());
    let viewport = Viewport::Fixed(Rect::new(0, 0, SIZE.0, SIZE.1));
    let mut terminal = Terminal::with_options(backend, TerminalOptions { viewport }).unwrap();
    terminal.draw(|frame| view::draw(frame, &app)).unwrap();
    assert_colored(&String::from_utf8(output.0.borrow().clone()).unwrap());

    let (x, y) = find(&app, "[image 1: a.png");
    assert_eq!(click_at(&mut app, x, y), []);
    assert!(app.form.as_ref().unwrap().images.is_empty());
}
