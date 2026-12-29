//! Opens links and images with the program of the system.

use choreographer_client::start;
use std::ffi::{OsStr, OsString};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle};

const PROGRAM: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// Opens an address or an absolute path without waiting for it. Calls `report` with the reason if
/// that fails.
pub fn open(target: impl AsRef<OsStr>, report: impl FnOnce(String) + Send + 'static) {
    open_with(PROGRAM, target.as_ref().to_owned(), report);
}

fn open_with(
    program: &str,
    target: OsString,
    report: impl FnOnce(String) + Send + 'static,
) -> JoinHandle<()> {
    let mut command = Command::new(program);
    // Its output would be written over the screen. In a group of its own, a browser that it starts
    // does not end with the terminal.
    command
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let program = program.to_owned();
    // Somebody has to wait for the program, or it would stay as a zombie.
    thread::spawn(move || {
        let status = start::spawn(&mut command).and_then(|mut child| child.wait());
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => report(format!("{program} ended with {status}")),
            Err(error) => report(format!("{program} cannot be started: {error}")),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// What is reported when this program gets an address.
    fn reported(program: &str) -> Vec<String> {
        let (sender, reports) = channel();
        let address = "https://a.example/?a=1&b=$(c);d".into();
        let thread = open_with(program, address, move |error| sender.send(error).unwrap());
        thread.join().unwrap();
        reports.iter().collect()
    }

    #[test]
    fn only_a_failure_is_reported() {
        assert_eq!(reported("true"), [""; 0]);
        let failed = reported("false");
        assert!(
            failed[0].starts_with("false ended with exit status"),
            "{failed:?}"
        );
        let missing = reported("/there/is/no/such/program");
        let start = "/there/is/no/such/program cannot be started: ";
        assert!(missing[0].starts_with(start), "{missing:?}");
    }

    #[test]
    fn the_address_is_one_argument_and_no_shell_reads_it() {
        // `test` succeeds with one argument that is not empty. The parts would be an error.
        assert_eq!(reported("test"), [""; 0]);
    }
}
