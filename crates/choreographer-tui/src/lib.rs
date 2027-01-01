//! The terminal client.
//!
//! [`app`] holds the state and decides what happens, [`view`] draws it, and this file
//! connects both to the terminal and the daemon.

mod animation;
mod answers;
mod app;
mod appearing;
mod arrival;
mod bars;
mod board;
mod choice;
mod clipboard;
mod editor;
mod elapsed;
mod find;
mod form;
mod glide;
mod graphics;
mod layout;
mod links;
mod markdown;
mod mouse;
mod notify;
mod opener;
mod output;
mod own_editor;
mod panes;
mod picture;
mod pointer;
mod previews;
mod pulse;
mod review;
mod rows;
mod scroll;
mod selection;
mod signs;
mod slide;
mod so_far;
mod theme;
mod usage;
mod view;
#[cfg(test)]
mod walk;
mod wheel;

use answers::{Answer, Answers};
use app::{Action, App, Message};
use arrival::Pasted;
use choreographer_client::images::{self, Drafts};
use choreographer_client::{Client, ConnectError, Paths, Receiver, Sender};
use choreographer_core::protocol::{Command, Reply, ServerMessage};
use layout::Keeper;
use links::LinkBackend;
use notify::Notifier;
use own_editor::{Gate, OwnEditor};
use ratatui::Terminal;
use ratatui::backend::Backend;
use ratatui::crossterm::cursor;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, Event as TerminalEvent, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, KeyboardEnhancementFlags, MouseEventKind, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::style::{Attribute, Print, ResetColor, SetAttribute};
use ratatui::crossterm::terminal::{
    BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate, EnterAlternateScreen,
    enable_raw_mode,
};
use ratatui::layout::Position;
use review::outline::Outline;
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender as Outbox, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use wheel::Inputs;

const RETRY: Duration = Duration::from_millis(500);
/// The screen says how old some values are, which changes without any input.
const REDRAW: Duration = Duration::from_secs(30);
/// The same while the screen shows for how long something runs.
const REDRAW_RUNNING: Duration = Duration::from_secs(1);
/// How often the file with the themes of the user is looked at.
const LOOK: Duration = Duration::from_secs(1);
/// How long the first frame waits for the settings, and for the background of the terminal if they
/// need it. Otherwise the default theme would flash at each start.
const SETTINGS: Duration = Duration::from_secs(1);
const BACKGROUND: Duration = Duration::from_millis(200);

/// Shows the project at `path` until the user leaves.
pub fn run(paths: &Paths, client: Client, path: PathBuf) -> io::Result<()> {
    // The daemon tells the settings when the project is open. There is nothing to notify before.
    let mut notifier = Notifier::new(&path, true, |name| std::env::var(name).ok());
    enter(&notifier)?;
    let app = App::new(path);
    if asks() {
        // Nobody waits for the answer. A terminal that does not know the question may show it, so
        // the screen is cleared. Tmux would take it for a title.
        let _ = execute!(
            io::stdout(),
            Print(graphics::QUERY),
            Print(answers::ASK_BACKGROUND),
            Clear(ClearType::All)
        );
    }
    // Otherwise a crash leaves a shell that prints something for every movement of the mouse.
    let hook = std::panic::take_hook();
    let end = notifier.end();
    let used = app.previews.used();
    let shown = used.clone();
    std::panic::set_hook(Box::new(move |info| {
        // An image that cannot be decoded only shows its name, and the graph stays as it was.
        let thread = thread::current();
        if [Some(previews::LOADER), Some(picture::PAINTER)].contains(&thread.name()) {
            return;
        }
        let _ = leave(&end, &shown);
        ratatui::restore();
        hook(info);
    }));
    let result = run_in(paths, client, app, &mut notifier);
    let _ = leave(&notifier.end(), &used);
    ratatui::restore();
    result
}

/// Takes the terminal, at the start and after the user's own editor. [`leave`] and
/// `ratatui::restore` give it back.
fn enter(notifier: &Notifier) -> io::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    // Without this, every line break in pasted text looks like the enter key.
    let _ = execute!(
        io::stdout(),
        EnableBracketedPaste,
        EnableMouseCapture,
        EnableFocusChange,
        Print(notifier.start()),
        // It tells shift+enter from enter. Terminals that do not know it ignore it, so there is no
        // need to ask, which could delay the start or swallow keys.
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    );
    Ok(())
}

/// Ends everything that [`enter`] and drawing have started, at any point of a frame. `end` is
/// what [`Notifier::end`] returns, and `used` knows the images in the terminal.
fn leave(end: &str, used: &graphics::Used) -> io::Result<()> {
    execute!(
        io::stdout(),
        Print(links::END),
        // Each screen of kitty has its own images, too.
        Print(used.end()),
        ResetColor,
        SetAttribute(Attribute::Reset),
        EndSynchronizedUpdate,
        PopKeyboardEnhancementFlags,
        Print(end),
        // Each screen of kitty has its own shape, so this has to come before the other screen.
        Print(pointer::END),
        DisableFocusChange,
        DisableMouseCapture,
        DisableBracketedPaste
    )
}

enum Input {
    Message(Box<Message>),
    Connected(Sender),
    Focus(bool),
    /// The terminal can show images.
    Previews,
    Preview(previews::Loaded),
    /// A new picture of the graph is ready.
    Picture(picture::Drawn),
    /// Whether the background of the terminal is light.
    Background(bool),
    /// The file with the themes of the user has changed.
    Themes(io::Result<String>),
    /// The mouse has moved, see [`Moved`].
    Moved,
    Redraw,
    /// The reader of the terminal has stopped, and everything typed before is handled.
    OpenEditor,
    /// Everything that arrived while the user's own editor was open is handled.
    CaughtUp,
}

/// Where the mouse is after a movement without a button. Movements are frequent, so at most one
/// waits, and a newer one replaces it. A key therefore never waits for a queue of them.
#[derive(Clone, Default)]
struct Moved(Arc<Mutex<Option<Position>>>);

impl Moved {
    /// Returns whether the last movement was taken, so that this one has to be announced.
    fn set(&self, position: Position) -> bool {
        self.0.lock().unwrap().replace(position).is_none()
    }

    fn take(&self) -> Option<Position> {
        self.0.lock().unwrap().take()
    }
}

fn mode() -> theme::Mode {
    theme::Mode::detect(|name| std::env::var(name).ok())
}

/// Whether the terminal is asked what it can do and how it looks.
fn asks() -> bool {
    mode() != theme::Mode::None && std::env::var_os("TMUX").is_none()
}

/// How much longer nothing is drawn after the start, because the theme is not known yet.
fn waits_for_theme(app: &App, asks: bool, passed: Duration) -> Option<Duration> {
    let limit = if app.is_opening() {
        SETTINGS
    } else if asks && app.themes.choice().follows && app.themes.is_light.is_none() {
        BACKGROUND
    } else {
        return None;
    };
    limit.checked_sub(passed).filter(|rest| !rest.is_zero())
}

fn run_in(paths: &Paths, client: Client, mut app: App, notifier: &mut Notifier) -> io::Result<()> {
    let (outbox, receiver) = channel();
    let mut inputs = Inputs::new(receiver);
    let keys = outbox.clone();
    let moved = Moved::default();
    let movements = moved.clone();
    let gate = Gate::default();
    let (own_gate, reader) = (gate.clone(), gate.reader());
    thread::spawn(move || {
        let _reader = reader;
        read_terminal(&keys, &movements, &own_gate);
    });
    let own_editor = OwnEditor::new()?;
    // The terminal is given away or was just taken back. Nothing is drawn until everything that
    // waits is handled.
    let mut is_away = false;

    let mode = mode();
    app.pulse.has_shades = mode == theme::Mode::Full;
    let mut layout = Keeper::new(paths);
    let mut old_theme = theme::old::Old::new(paths);
    app.themes.file = paths.themes();
    let mut watcher = choreographer_client::themes::Watcher::new(paths.themes());
    if let Some(file) = watcher.look() {
        app.own_themes(file);
    }
    let changes = outbox.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(LOOK);
            if let Some(file) = watcher.look()
                && changes.send(Input::Themes(file)).is_err()
            {
                return;
            }
        }
    });
    let backend = LinkBackend::new(io::stdout(), app.markdown.links().clone());
    let mut terminal = Terminal::new(backend)?;
    let mut sender = None;
    let drafts = Arc::new(Drafts::new(paths));
    let mut shape = pointer::Shown::default();
    let loaded = outbox.clone();
    let loader = previews::start_loader(move |image| {
        let _ = loaded.send(Input::Preview(image));
    });
    let drawn = outbox.clone();
    let painter = picture::start_painter(move |picture| {
        let _ = drawn.send(Input::Picture(picture));
    });
    let _ = outbox.send(Input::Connected(listen(client, &outbox)));

    let started = Instant::now();
    loop {
        let waits = waits_for_theme(&app, asks(), started.elapsed());
        if !is_away && waits.is_none() {
            if let Ok(window) = terminal.backend_mut().window_size() {
                app.previews.set_window(window);
            }
            // An image has to be there before its place is drawn.
            let piece = app.picture.send();
            execute!(
                io::stdout(),
                Print(piece.unwrap_or_else(|| app.previews.send()))
            )?;
            // The terminal shows the frame only when it is complete, so that it does not flicker.
            app.animations.set_time(Instant::now());
            execute!(io::stdout(), BeginSynchronizedUpdate)?;
            terminal.draw(|frame| {
                view::draw(frame, &app);
                mode.apply(frame.buffer_mut());
            })?;
            let (far, loads) = app.previews.settle();
            let (far, job) = app.picture.settle(&far);
            execute!(io::stdout(), Print(far), EndSynchronizedUpdate)?;
            for load in loads {
                let _ = loader.send(load);
            }
            if let Some(job) = job {
                let _ = painter.send(job);
            }
            execute!(
                io::stdout(),
                Print(notifier.update(&app, Instant::now())),
                Print(shape.update(app.pointer.shape()))
            )?;
            old_theme.drawn();
        }
        let now = Instant::now();
        let redraw = match app.shows_running() {
            true => REDRAW_RUNNING,
            false => REDRAW,
        };
        let waits = [
            waits,
            notifier.idle(now),
            app.idle(now),
            app.animations.idle(now),
            app.previews.idle(),
            app.picture.idle(),
        ];
        let idle = waits.into_iter().flatten().fold(redraw, Duration::min);
        let input = loop {
            // Movements do not put off what has to be drawn.
            match inputs.recv_timeout(idle.saturating_sub(now.elapsed())) {
                Err(RecvTimeoutError::Timeout) => break Input::Redraw,
                Ok(Input::Moved) => {
                    if moved.take().is_some_and(|position| app.point(position)) {
                        break Input::Redraw;
                    }
                }
                other => break other.map_err(io::Error::other)?,
            }
        };
        app.animations.set_time(Instant::now());
        let actions = match input {
            Input::Redraw | Input::Moved => Vec::new(),
            Input::OpenEditor => {
                let text = app.text_to_write();
                terminal.show_cursor()?;
                ratatui::try_restore()?;
                let written = text.map(|text| own_editor.edit(&text));
                enter(notifier)?;
                // A new one knows nothing of the screen, so it draws all of it.
                let backend = LinkBackend::new(io::stdout(), app.markdown.links().clone());
                terminal = Terminal::new(backend)?;
                execute!(io::stdout(), Clear(ClearType::All))?;
                notifier.restart();
                app.previews.lost();
                app.picture.lost();
                shape = pointer::Shown::default();
                app.pointer.leave();
                let _ = outbox.send(Input::CaughtUp);
                match written {
                    Some(written) => app.update(Message::Written(written)),
                    None => Vec::new(),
                }
            }
            Input::CaughtUp => {
                is_away = false;
                gate.open();
                Vec::new()
            }
            Input::Focus(is_focused) => {
                notifier.focus(is_focused);
                app.pulse.is_away = !is_focused;
                if !is_focused {
                    app.pointer.leave();
                }
                match is_focused && app.themes.choice().follows {
                    true => vec![Action::AskBackground],
                    false => Vec::new(),
                }
            }
            Input::Background(is_light) => {
                app.background(is_light);
                Vec::new()
            }
            Input::Themes(file) => {
                let followed = app.themes.choice().follows;
                app.own_themes(file);
                match !followed && app.themes.choice().follows {
                    true => vec![Action::AskBackground],
                    false => Vec::new(),
                }
            }
            Input::Previews => {
                app.previews.support();
                // With fewer colors, the picture would not fit the rest.
                if mode == theme::Mode::Full {
                    app.picture.support();
                }
                Vec::new()
            }
            Input::Preview(loaded) => {
                app.previews.loaded(loaded);
                Vec::new()
            }
            Input::Picture(drawn) => {
                app.picture.drawn(drawn);
                Vec::new()
            }
            Input::Connected(connected) => {
                sender = Some(connected);
                app.update(Message::Connected)
            }
            Input::Message(message) => {
                let result = match &*message {
                    Message::Server(ServerMessage::Response { result, .. }) => Some(result),
                    _ => None,
                };
                let has_opened = matches!(result, Some(Reply::Opened(_)));
                let actions = app.update(inputs.join(*message, &app));
                notifier.enable(app.notifications);
                if let Some(project) = app.project.as_ref().filter(|_| has_opened) {
                    app.previews.open(images::directory(paths, project.id));
                    let seen = images::seen_directory(paths, project.id);
                    app.previews.open_seen(seen);
                }
                if has_opened {
                    notifier.opened(&app);
                    app.pulse.opened(&app);
                }
                actions
            }
        };
        if actions.contains(&Action::Quit) {
            // Nobody will release the button any more.
            app.panes.release();
        }
        layout.update(&mut app);
        old_theme.tell(&mut app);
        app.scroll_selection(Instant::now());
        let mut actions = VecDeque::from(actions);
        while let Some(action) = actions.pop_front() {
            match action {
                Action::Quit => {
                    app.keep_sent();
                    return Ok(());
                }
                Action::AddFiles { place, text } => {
                    // Before the next key, so that everything arrives in the order of the user.
                    actions.extend(app.update(match arrival::paste(&drafts, &text) {
                        Pasted::Images(arrived) => Message::Images(place, arrived),
                        Pasted::Text(problem) => Message::PastedText(text, problem),
                    }));
                }
                Action::ReadClipboard(place) => {
                    let (paths, drafts, outbox) = (paths.clone(), drafts.clone(), outbox.clone());
                    thread::spawn(move || {
                        let arrived = arrival::from_clipboard(&paths, &drafts);
                        let message = Message::Images(place, arrived);
                        let _ = outbox.send(Input::Message(Box::new(message)));
                    });
                }
                Action::Send(command) => {
                    let opens = matches!(command, Command::Open { .. });
                    let stops = matches!(command, Command::Stop { .. });
                    let tells = matches!(
                        command,
                        Command::Tell { .. } | Command::TellIdea { .. } | Command::StartIdea { .. }
                    );
                    let reads_idea = matches!(command, Command::ReadIdea { .. });
                    let moves = matches!(command, Command::MoveTask { .. });
                    let steers = matches!(command, Command::MessageWorker { .. });
                    let reads_usage = matches!(command, Command::ReadUsage { .. });
                    let reads_context = matches!(command, Command::ReadContext { .. });
                    let lists_settled = matches!(command, Command::ListSettled { .. });
                    let lists_seen = match &command {
                        Command::ListSeen { of, .. } => Some(*of),
                        _ => None,
                    };
                    // A failure here also ends the listening thread, which reports it.
                    let sent = sender.as_mut().and_then(|sender| sender.send(command).ok());
                    if opens {
                        app.open_requested(sent);
                    }
                    if stops {
                        app.stop_request = sent;
                    }
                    if tells {
                        app.requested(sent);
                    }
                    if reads_idea {
                        app.ideas.requested(sent);
                    }
                    if moves {
                        app.move_requested(sent);
                    }
                    if steers {
                        app.message_requested(sent);
                    }
                    if let Some(of) = lists_seen {
                        app.seen.requested(sent, of);
                    }
                    if lists_settled {
                        app.decisions_requested(sent);
                    }
                    if reads_usage {
                        app.spent.requested(sent);
                    }
                    if reads_context && let Some(context) = &mut app.spent.context {
                        context.requested(sent);
                    }
                }
                Action::FindFunctions {
                    assignment,
                    commit,
                    diff,
                    files,
                } => {
                    let outbox = outbox.clone();
                    thread::spawn(move || {
                        let message = Message::Functions {
                            assignment,
                            commit,
                            outline: Outline::new(&diff, &files),
                        };
                        let _ = outbox.send(Input::Message(Box::new(message)));
                    });
                }
                Action::Open(address) => {
                    let address = address.as_str().to_owned();
                    opener::open(&address, not_opened(&outbox, address.clone()));
                }
                Action::OpenImage { path, name } => {
                    opener::open(path, not_opened(&outbox, name));
                }
                Action::Copy(text) => {
                    execute!(io::stdout(), Print(clipboard::sequence(&text)))?;
                }
                // The key can come twice before the editor opens.
                Action::WriteInEditor if is_away => {}
                Action::WriteInEditor => {
                    is_away = true;
                    // First, so that the reader still gets what the terminal sends until then.
                    leave(&notifier.end(), &app.previews.used())?;
                    gate.close(own_editor::wake);
                    let _ = outbox.send(Input::OpenEditor);
                }
                Action::AskBackground => {
                    if asks() {
                        execute!(io::stdout(), Print(answers::ASK_BACKGROUND))?;
                    }
                }
                Action::Reconnect { start } => {
                    sender = None;
                    reconnect(paths.clone(), start, outbox.clone());
                }
            }
        }
    }
}

/// Tells the user why something could not be opened.
fn not_opened(outbox: &Outbox<Input>, address: String) -> impl FnOnce(String) + Send + 'static {
    let outbox = outbox.clone();
    move |error| {
        let message = Message::NotOpened { address, error };
        // Nobody receives it if the TUI has ended.
        let _ = outbox.send(Input::Message(Box::new(message)));
    }
}

fn read_terminal(outbox: &Outbox<Input>, moved: &Moved, gate: &Gate) {
    let mut answers = Answers::default();
    let mut has_asked = false;
    loop {
        if gate.is_closing() && !answers.waits() {
            // The answer comes after everything that the terminal has sent before. What is read
            // meanwhile is kept, and the main loop writes nothing.
            if !std::mem::replace(&mut has_asked, true) {
                let _ = cursor::position();
            }
            if !matches!(event::poll(Duration::ZERO), Ok(true)) {
                gate.wait();
                has_asked = false;
                continue;
            }
        }
        // Only the start of an answer waits for the rest, and not for long.
        let is_late = answers.waits() && matches!(event::poll(answers::PATIENCE), Ok(false));
        let event = match is_late {
            true => None,
            false => match event::read() {
                Ok(event) => Some(event),
                Err(_) => return,
            },
        };
        let sorted = answers.sort(event);
        let input = match sorted.answer {
            Some(Answer::Previews(true)) => Some(Input::Previews),
            Some(Answer::Background(is_light)) => Some(Input::Background(is_light)),
            Some(Answer::Previews(false)) | None => None,
        };
        if input.is_some_and(|input| outbox.send(input).is_err()) {
            return;
        }
        for event in sorted.events {
            if !forward_event(event, outbox, moved) {
                return;
            }
        }
    }
}

/// Returns whether the TUI still runs.
fn forward_event(event: TerminalEvent, outbox: &Outbox<Input>, moved: &Moved) -> bool {
    let input = match event {
        TerminalEvent::Key(key) if key.kind != KeyEventKind::Release => match as_before(key) {
            Some(key) => Input::Message(Box::new(Message::Key(key))),
            None => return true,
        },
        TerminalEvent::Mouse(mouse) if mouse.kind == MouseEventKind::Moved => {
            match moved.set(Position::new(mouse.column, mouse.row)) {
                true => Input::Moved,
                false => return true,
            }
        }
        TerminalEvent::Mouse(mouse) => Input::Message(Box::new(Message::Mouse(mouse))),
        TerminalEvent::Paste(text) => Input::Message(Box::new(Message::Paste(text))),
        TerminalEvent::Resize(..) => Input::Redraw,
        TerminalEvent::FocusGained => Input::Focus(true),
        TerminalEvent::FocusLost => Input::Focus(false),
        _ => return true,
    };
    outbox.send(input).is_ok()
}

/// Terminals that report more keys tell apart some that were always the same. They also report
/// combinations with the command key, which are no text.
fn as_before(mut key: KeyEvent) -> Option<KeyEvent> {
    let others = KeyModifiers::SUPER | KeyModifiers::HYPER | KeyModifiers::META;
    if matches!(key.code, KeyCode::Char(_)) && key.modifiers.intersects(others) {
        return None;
    }
    let same = match key.code {
        KeyCode::Char('[') => KeyCode::Esc,
        KeyCode::Char('i') => KeyCode::Tab,
        KeyCode::Char('m') => KeyCode::Enter,
        _ => return Some(key),
    };
    if key.modifiers == KeyModifiers::CONTROL {
        (key.code, key.modifiers) = (same, KeyModifiers::NONE);
    }
    Some(key)
}

/// Forwards everything from the daemon until the connection ends.
fn listen(client: Client, outbox: &Outbox<Input>) -> Sender {
    let (sender, receiver) = client.split();
    let outbox = outbox.clone();
    thread::spawn(move || forward(receiver, &outbox));
    sender
}

fn forward(mut receiver: Receiver, outbox: &Outbox<Input>) {
    while let Ok(message) = receiver.next() {
        if outbox
            .send(Input::Message(Box::new(Message::Server(message))))
            .is_err()
        {
            return;
        }
    }
    let _ = outbox.send(Input::Message(Box::new(Message::Disconnected)));
}

/// Tries to reach the daemon until it works. Only starts one if `start` is set.
fn reconnect(paths: Paths, start: bool, outbox: Outbox<Input>) {
    thread::spawn(move || {
        loop {
            let result = if start {
                Client::connect_or_start(&paths)
            } else {
                Client::connect(&paths)
            };
            let input = match result {
                Ok(client) => {
                    let _ = outbox.send(Input::Connected(listen(client, &outbox)));
                    return;
                }
                Err(ConnectError::NotRunning) => Input::Redraw,
                Err(error) => Input::Message(Box::new(Message::ConnectFailed(error.to_string()))),
            };
            // The TUI has ended when nobody receives this.
            if outbox.send(input).is_err() {
                return;
            }
            thread::sleep(RETRY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::project::ProjectState;
    use choreographer_core::theme::ThemeSetting;

    #[test]
    fn the_first_frame_waits_for_the_theme_but_not_for_long() {
        let app = App::new("/work/demo".into());
        assert_eq!(waits_for_theme(&app, true, Duration::ZERO), Some(SETTINGS));
        assert_eq!(waits_for_theme(&app, true, SETTINGS), None);
        let mut app = app::tests::opened(ProjectState::Active, &[]);
        assert_eq!(waits_for_theme(&app, true, Duration::ZERO), None);
        let both = ThemeSetting::Both {
            light: "gruvbox-light".into(),
            dark: "nord".into(),
        };
        app.set_themes(None, Some(both));
        assert_eq!(
            waits_for_theme(&app, true, Duration::ZERO),
            Some(BACKGROUND)
        );
        assert_eq!(waits_for_theme(&app, false, Duration::ZERO), None);
        app.background(true);
        assert_eq!(waits_for_theme(&app, true, Duration::ZERO), None);
    }

    #[test]
    fn keys_mean_the_same_in_terminals_that_report_more() {
        let key = |code, modifiers| as_before(KeyEvent::new(code, modifiers));
        let (control, none) = (KeyModifiers::CONTROL, KeyModifiers::NONE);
        for (character, code) in [
            ('[', KeyCode::Esc),
            ('i', KeyCode::Tab),
            ('m', KeyCode::Enter),
        ] {
            assert_eq!(key(KeyCode::Char(character), control), Some(code.into()));
            let plain = KeyCode::Char(character);
            assert_eq!(key(plain, none), Some(plain.into()));
        }
        let new_line = KeyEvent::new(KeyCode::Char('j'), control);
        assert_eq!(as_before(new_line), Some(new_line));
        assert_eq!(key(KeyCode::Char('q'), KeyModifiers::SUPER), None);
    }
}
