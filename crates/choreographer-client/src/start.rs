//! Starting other programs, one at a time.
//!
//! macOS cannot create a pipe that is closed in other programs from the beginning. The standard
//! library creates it and marks it in a second step. A program that another thread starts in
//! between inherits the pipe and keeps it open, so whoever reads the pipe to its end waits for
//! that program too. All programs must therefore be started here. Clippy rejects other ways.

use std::io;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, PoisonError};

/// Held while pipes are created and handed over, but never while a program runs.
static STARTING: Mutex<()> = Mutex::new(());

/// Like [`Command::spawn`].
#[allow(
    clippy::disallowed_methods,
    reason = "this is the one place that may do it"
)]
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    let _starting = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn()
}

/// Like [`Command::output`], but always with an empty stdin and with both outputs captured,
/// whatever the command says about them.
pub fn output(command: &mut Command) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn(command)?.wait_with_output()
}
