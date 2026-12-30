//! Writing a text in the user's own editor, which gets the whole terminal for that time.
//!
//! [`Gate`] keeps the thread that reads the terminal away from it, and [`OwnEditor`] runs the
//! program. `lib.rs` connects both: it gives the terminal away and takes it back.

use choreographer_client::start;
use rustix::termios::{self, OptionalActions, QueueSelector};
use signal_hook::consts::{SIGINT, SIGQUIT};
use signal_hook::flag;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

const NOT_SET: &str = "No editor is set. Set EDITOR in your shell, such as export EDITOR=vim, and \
                       start choreographer again.";
/// What a shell returns if it cannot run a program, or does not find it.
const NOT_STARTED: [i32; 2] = [126, 127];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Reading {
    #[default]
    On,
    /// The reader has to stop.
    Ending,
    Off,
    /// The reader has ended, so there is nobody to wait for.
    Gone,
}

/// Stops the thread that reads the terminal, and lets it go on.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<Reading>, Condvar)>);

impl Gate {
    /// Returns when the reader has stopped. `wake` has to end its waiting for input.
    pub fn close(&self, wake: impl FnOnce()) {
        let (reading, changed) = &*self.0;
        let mut now = reading.lock().unwrap();
        if *now == Reading::On {
            *now = Reading::Ending;
            wake();
        }
        drop(changed.wait_while(now, |now| *now == Reading::Ending));
    }

    pub fn open(&self) {
        self.change(|now| match now {
            Reading::Gone => Reading::Gone,
            _ => Reading::On,
        });
    }

    /// Whether the reader has to call [`Self::wait`] soon.
    pub fn is_closing(&self) -> bool {
        *self.0.0.lock().unwrap() == Reading::Ending
    }

    /// Confirms that the reader has stopped, and returns when it may go on.
    pub fn wait(&self) {
        let (reading, changed) = &*self.0;
        let mut now = reading.lock().unwrap();
        *now = Reading::Off;
        changed.notify_all();
        drop(changed.wait_while(now, |now| *now == Reading::Off));
    }

    /// The reader holds this for as long as it lives.
    pub fn reader(&self) -> Reader {
        Reader(self.clone())
    }

    fn change(&self, change: impl FnOnce(Reading) -> Reading) {
        let (reading, changed) = &*self.0;
        let mut now = reading.lock().unwrap();
        *now = change(*now);
        changed.notify_all();
    }
}

pub struct Reader(Gate);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.change(|_| Reading::Gone);
    }
}

/// Ends the waiting of crossterm for input, which has no other way to do that. It takes this signal
/// for a new size of the window.
pub fn wake() {
    let _ = signal_hook::low_level::raise(signal_hook::consts::SIGWINCH);
}

pub struct OwnEditor {
    /// Whether ctrl+c in the terminal ends this process. It reaches all programs in the terminal,
    /// also those that the editor starts. A handler ends with exec, so the editor does not get it,
    /// as it would if the signal were ignored.
    ends: Arc<AtomicBool>,
}

impl OwnEditor {
    pub fn new() -> io::Result<Self> {
        let ends = Arc::new(AtomicBool::new(true));
        for signal in [SIGINT, SIGQUIT] {
            flag::register_conditional_default(signal, ends.clone())?;
        }
        Ok(Self { ends })
    }

    /// Returns the changed text, or what to tell the user. The terminal must be as a shell has it.
    pub fn edit(&self, text: &str) -> Result<String, String> {
        let editor = chosen(|name| std::env::var_os(name)).ok_or(NOT_SET)?;
        let modes = termios::tcgetattr(io::stdin());
        self.ends.store(false, Ordering::SeqCst);
        let result = edit_with(&editor, text);
        self.ends.store(true, Ordering::SeqCst);
        // An editor that crashed leaves its own modes behind.
        if let Ok(modes) = modes {
            let _ = termios::tcsetattr(io::stdin(), OptionalActions::Now, &modes);
        }
        // What is left was typed for the editor, or is a late answer to it.
        let _ = termios::tcflush(io::stdin(), QueueSelector::IFlush);
        result
    }
}

/// The program that the user has chosen, with its arguments.
fn chosen(variable: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    let values = ["VISUAL", "EDITOR"].into_iter().filter_map(variable);
    let mut set = values.filter(|value| !value.to_string_lossy().trim().is_empty());
    set.next()
}

fn edit_with(editor: &OsString, text: &str) -> Result<String, String> {
    let name = editor.to_string_lossy();
    let failed = |error: io::Error| {
        format!("Your text could not be given to your editor: {error}. It is still in the box.")
    };
    // Only the user can open this directory. What the editor puts beside the file goes with it.
    let mut directory = tempfile::Builder::new();
    let directory = directory.prefix("choreographer-").tempdir();
    let directory = directory.map_err(failed)?;
    let path = directory.path().join("text.md");
    let mut options = OpenOptions::new();
    let file = options.write(true).create_new(true).mode(0o600).open(&path);
    file.and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(failed)?;

    // The shell splits the value like git does it, and the path stays whole.
    let mut script = editor.clone();
    script.push(" \"$@\"");
    let mut command = Command::new("sh");
    command.arg("-c").arg(script).arg(editor).arg(&path);
    let status = start::spawn(&mut command)
        .and_then(|mut child| child.wait())
        .map_err(failed)?;
    if status
        .code()
        .is_some_and(|code| NOT_STARTED.contains(&code))
    {
        return Err(format!(
            "Your editor \"{name}\" could not be started. Check VISUAL and EDITOR in your shell, \
             and start choreographer again. Your text is still in the box."
        ));
    }
    if !status.success() {
        return Err(format!(
            "Your editor \"{name}\" ended with an error ({status}), so the text in the box is as \
             it was before. Press ctrl+g to try again."
        ));
    }
    let changed = fs::read(&path).map_err(|error| error.to_string());
    let changed = changed.and_then(|bytes| {
        String::from_utf8(bytes).map_err(|_| "it is not text in UTF-8".to_owned())
    });
    match changed {
        // Editors add a line break at the end, but not to a text that was not saved.
        Ok(changed) if changed == text => Ok(changed),
        Ok(changed) => {
            let line = changed.strip_suffix('\n');
            let line = line.map(|line| line.strip_suffix('\r').unwrap_or(line));
            Ok(line.unwrap_or(&changed).to_owned())
        }
        Err(error) => {
            let _ = directory.keep();
            Err(format!(
                "The text from your editor could not be read: {error}. It is still in {}, and the \
                 text in the box is as it was before.",
                path.display()
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn the_editor_of_the_user_is_visual_or_editor() {
        let find = |visual: &'static str, editor: &'static str| {
            chosen(|name| Some(if name == "VISUAL" { visual } else { editor }.into()))
        };
        assert_eq!(find("code --wait", "vim"), Some("code --wait".into()));
        assert_eq!(find("", "vim"), Some("vim".into()));
        assert_eq!(find(" ", ""), None);
        assert_eq!(chosen(|_| None), None);
    }

    /// An editor that gets one argument before the file. The script has a space in its path.
    fn editor(directory: &Path, script: &str) -> OsString {
        let path = directory.join("my editor");
        fs::write(&path, script).unwrap();
        format!("sh '{}' --wait", path.display()).into()
    }

    #[test]
    fn a_program_changes_the_text() {
        let temp = tempfile::tempdir().unwrap();
        let script = "[ \"$1\" = --wait ] && [ $# = 2 ] && ls -l \"$2\" | cut -c 1-10 >>\"$2\"";
        let changed = edit_with(&editor(temp.path(), script), "a\n");
        assert_eq!(changed.unwrap(), "a\n-rw-------");
        // Nothing was saved.
        assert_eq!(edit_with(&"true".into(), "a\n").unwrap(), "a\n");
    }

    #[test]
    fn a_failure_says_what_happened() {
        let temp = tempfile::tempdir().unwrap();
        let failed = |script| edit_with(&editor(temp.path(), script), "a").unwrap_err();
        assert!(failed("echo b >\"$2\"; exit 1").contains("ended with an error"));
        let missing = edit_with(&"/no/such/editor".into(), "a").unwrap_err();
        assert!(missing.contains("could not be started"), "{missing}");

        let unreadable = failed("printf '\\377' >\"$2\"");
        let (_, path) = unreadable.split_once("still in ").unwrap();
        let path = Path::new(path.split_once(", and").unwrap().0);
        assert_eq!(fs::read(path).unwrap(), [255]);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_reader_stops_and_goes_on() {
        let gate = Gate::default();
        let (input, inputs) = channel();
        let (output, outputs) = channel();
        let reader = gate.reader();
        let own = gate.clone();
        let thread = thread::spawn(move || {
            let _reader = reader;
            while let Ok(key) = inputs.recv() {
                output.send(key).unwrap();
                if own.is_closing() {
                    own.wait();
                }
            }
        });
        gate.close(|| input.send("wake").unwrap());
        input.send("later").unwrap();
        assert_eq!(outputs.try_iter().collect::<Vec<_>>(), ["wake"]);
        gate.open();
        assert_eq!(outputs.recv().unwrap(), "later");
        drop(input);
        thread.join().unwrap();
        gate.close(|| {});
    }
}
