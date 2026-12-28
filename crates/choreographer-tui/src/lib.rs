//! The terminal client.
//!
//! [`app`] holds the state and decides what happens, [`view`] draws it, and this file
//! connects both to the terminal and the daemon.

mod activity;
mod app;
mod board;
mod form;
mod graph;
mod mouse;
mod panes;
mod review;
mod rows;
mod scroll;
mod theme;
mod view;

use app::{Action, App, Message};
use choreographer_client::{Client, ConnectError, Paths, Receiver, Sender};
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event as TerminalEvent, KeyEventKind, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::style::{Attribute, ResetColor, SetAttribute};
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender as Outbox, channel};
use std::thread;
use std::time::Duration;

const RETRY: Duration = Duration::from_millis(500);
/// The screen says how old some values are, which changes without any input.
const REDRAW: Duration = Duration::from_secs(30);

/// Shows the project at `path` until the user leaves.
pub fn run(paths: &Paths, client: Client, path: PathBuf) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    // Without this, every line break in pasted text looks like the enter key.
    let _ = execute!(io::stdout(), EnableBracketedPaste, EnableMouseCapture);
    // Otherwise a crash leaves a shell that prints something for every movement of the mouse.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = leave();
        hook(info);
    }));
    let result = run_in(&mut terminal, paths, client, path);
    let _ = leave();
    ratatui::restore();
    result
}

/// Ends everything that [`run`] and drawing have started, at any point of a frame.
fn leave() -> io::Result<()> {
    execute!(
        io::stdout(),
        ResetColor,
        SetAttribute(Attribute::Reset),
        EndSynchronizedUpdate,
        DisableMouseCapture,
        DisableBracketedPaste
    )
}

enum Input {
    Message(Message),
    Connected(Sender),
    Redraw,
}

fn run_in(
    terminal: &mut ratatui::DefaultTerminal,
    paths: &Paths,
    client: Client,
    path: PathBuf,
) -> io::Result<()> {
    let (outbox, inputs) = channel();
    let keys = outbox.clone();
    thread::spawn(move || read_terminal(&keys));

    let mode = theme::Mode::detect(|name| std::env::var(name).ok());
    let mut app = App::new(path);
    let mut sender = None;
    let _ = outbox.send(Input::Connected(listen(client, &outbox)));

    loop {
        // The terminal shows the frame only when it is complete, so that it does not flicker.
        execute!(io::stdout(), BeginSynchronizedUpdate)?;
        terminal.draw(|frame| {
            view::draw(frame, &app);
            mode.apply(frame.buffer_mut());
        })?;
        execute!(io::stdout(), EndSynchronizedUpdate)?;
        let input = match inputs.recv_timeout(REDRAW) {
            Err(RecvTimeoutError::Timeout) => Input::Redraw,
            other => other.map_err(io::Error::other)?,
        };
        let actions = match input {
            Input::Redraw => Vec::new(),
            Input::Connected(connected) => {
                sender = Some(connected);
                app.update(Message::Connected)
            }
            Input::Message(message) => app.update(message),
        };
        for action in actions {
            match action {
                Action::Quit => return Ok(()),
                Action::Send(command) => {
                    let stops = matches!(command, Command::Stop { .. });
                    // A failure here also ends the listening thread, which reports it.
                    let sent = sender.as_mut().and_then(|sender| sender.send(command).ok());
                    if stops {
                        app.stop_request = sent;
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

fn read_terminal(outbox: &Outbox<Input>) {
    while let Ok(event) = event::read() {
        let input = match event {
            TerminalEvent::Key(key) if key.kind != KeyEventKind::Release => {
                Input::Message(Message::Key(key))
            }
            // Movements without a button are frequent and mean nothing here.
            TerminalEvent::Mouse(mouse) if mouse.kind != MouseEventKind::Moved => {
                Input::Message(Message::Mouse(mouse))
            }
            TerminalEvent::Paste(text) => Input::Message(Message::Paste(text)),
            TerminalEvent::Resize(..) => Input::Redraw,
            _ => continue,
        };
        if outbox.send(input).is_err() {
            return;
        }
    }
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
            .send(Input::Message(Message::Server(message)))
            .is_err()
        {
            return;
        }
    }
    let _ = outbox.send(Input::Message(Message::Disconnected));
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
                Err(error) => Input::Message(Message::ConnectFailed(error.to_string())),
            };
            // The TUI has ended when nobody receives this.
            if outbox.send(input).is_err() {
                return;
            }
            thread::sleep(RETRY);
        }
    });
}
