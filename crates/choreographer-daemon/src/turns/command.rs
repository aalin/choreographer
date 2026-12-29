//! What runs instead of a heavy command of a worker: it waits for a turn, and then becomes the
//! real program. So arguments, input, output, signals and the exit code stay as they are.

use super::{HELD, KEEPER, PROGRAMS, TAKE, TAKE_IF_HEAVY, Taken, Turns, WAITING, WITH_LIMIT};
use choreographer_client::start;
use rustix::process::{Pid, nice, test_kill_process};
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Claude runs the script that it names before each command.
pub const ENV_FILE: &str = "CLAUDE_ENV_FILE";
/// A shorter wait is not worth a message. It takes a moment until a turn is given back.
const UNNOTICED: Duration = Duration::from_millis(500);
/// How much lower the priority of a heavy command is.
pub const NICE: i32 = 10;
/// The sandboxes on macOS do not allow `nice`, but this. It also applies to all children.
const TASKPOLICY: [&str; 3] = ["/usr/sbin/taskpolicy", "-c", "utility"];

/// Does the work if this program was started under the name of a heavy command.
pub fn intercept() -> Option<ExitCode> {
    let mut words: Vec<OsString> = env::args_os().collect();
    let called = PathBuf::from(words.first()?);
    let name = called.file_name()?.to_str()?.to_owned();
    let found = match called.components().count() {
        1 => find(&name, None),
        _ => Some(called),
    };
    // The path of the program is a link only on macOS, but it is also known without `PATH`.
    let mut places = found.into_iter().chain(env::current_exe().ok());
    let programs = places.find_map(|place| {
        let directory = place.parent()?;
        directory.ends_with(PROGRAMS).then(|| directory.to_owned())
    })?;
    if name == KEEPER {
        return Some(keep(&programs, &words));
    }
    let is_ours = name == TAKE || name == TAKE_IF_HEAVY;
    if is_ours {
        words.remove(0);
        if words.is_empty() {
            eprintln!("Usage: {name} COMMAND [ARGUMENTS]");
            return Some(ExitCode::from(2));
        }
    } else {
        // Also if it was called by its path, which would lead back to us.
        words[0] = name.clone().into();
    }
    Some(run(&programs, &words, name == TAKE))
}

fn run(programs: &Path, words: &[OsString], is_heavy: bool) -> ExitCode {
    let name = words[0].to_string_lossy();
    let real = match name.contains('/') {
        true => Some(PathBuf::from(&words[0])),
        false => find(&name, Some(programs)),
    };
    let Some(real) = real else {
        eprintln!("{name}: command not found");
        return ExitCode::from(127);
    };
    let texts: Vec<_> = words.iter().map(|word| word.to_string_lossy()).collect();
    let texts: Vec<&str> = texts.iter().map(AsRef::as_ref).collect();
    let is_heavy = env::var_os(HELD).is_none()
        && (is_heavy || is_in(&heavy_commands(programs), without_limit(&texts)));
    if is_heavy {
        let shown: String = texts.join(" ").chars().take(80).collect();
        if let Err(problem) = wait(programs, &shown) {
            eprintln!("choreographer: runs {shown} without a turn: {problem}");
        }
    }
    become_program(&real, words, is_heavy)
}

/// Waits for a turn, which then lasts until this process ends, also as another program.
fn wait(programs: &Path, shown: &str) -> io::Result<()> {
    let directory = programs.parent().expect("it is inside our directory");
    let waiting = env::var_os(WAITING).and_then(|file| File::open(file).ok());
    let began = Instant::now();
    let mut since = None;
    let taken = Turns(directory.to_owned()).take(false, || {
        if since.is_none() && began.elapsed() > UNNOTICED {
            since = Some(Instant::now());
            eprintln!("choreographer: waits for its turn to run {shown}. It has not started yet.");
            // Tells the daemon.
            if let Some(waiting) = &waiting {
                let _ = waiting.lock_shared();
            }
        }
        true
    })?;
    let Taken::Turn(turn) = taken else {
        return Err(io::Error::other("it has waited too long"));
    };
    if let Some(since) = since {
        let seconds = since.elapsed().as_secs();
        eprintln!("choreographer: has its turn after {seconds} seconds.");
    }
    let turn = turn.hand_over().expect("the turn has a file");
    let mut keeper = Command::new(programs.join(KEEPER));
    keeper
        .arg(std::process::id().to_string())
        .stdin(turn)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match start::spawn(&mut keeper)?.wait()? {
        status if status.success() => Ok(()),
        status => Err(io::Error::other(format!("nobody keeps it ({status})"))),
    }
}

/// Holds a turn, which is standard input, until the process in the arguments has ended. The
/// program itself cannot hold it: what it leaves running would inherit the turn.
fn keep(programs: &Path, words: &[OsString]) -> ExitCode {
    let Some(pid) = words.get(1).and_then(|pid| pid.to_str()) else {
        return ExitCode::FAILURE;
    };
    if words.len() == 2 {
        // The program must not find a child that it did not start, so the keeper is a grandchild.
        let mut keeper = Command::new(programs.join(KEEPER));
        keeper.args([pid, "alone"]);
        return match start::spawn(&mut keeper) {
            Ok(_) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    // A signal is for the program, which may go on.
    for signal in [
        signal_hook::consts::SIGHUP,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ] {
        let _ = signal_hook::flag::register(signal, Arc::new(AtomicBool::new(false)));
    }
    if let Some(pid) = pid.parse().ok().and_then(Pid::from_raw) {
        while test_kill_process(pid) != Err(rustix::io::Errno::SRCH) {
            sleep(Duration::from_millis(100));
        }
    }
    ExitCode::SUCCESS
}

/// Replaces this process. Returns only if that is not possible.
fn become_program(real: &Path, words: &[OsString], is_heavy: bool) -> ExitCode {
    let mut command = Command::new(real);
    command.arg0(&words[0]);
    if is_heavy {
        if nice(NICE).is_err() && Path::new(TASKPOLICY[0]).exists() {
            command = Command::new(TASKPOLICY[0]);
            command.args(&TASKPOLICY[1..]).arg(real);
        }
        command.env(HELD, "1");
    }
    let mut error = command.args(&words[1..]).exec();
    if error.raw_os_error() == Some(rustix::io::Errno::NOEXEC.raw_os_error()) {
        // A script that does not name its shell.
        let mut shell = Command::new("/bin/sh");
        if is_heavy {
            shell.env(HELD, "1");
        }
        error = shell.arg(real).args(&words[1..]).exec();
    }
    eprintln!("{}: {error}", real.display());
    ExitCode::from(match error.kind() {
        io::ErrorKind::NotFound => 127,
        _ => 126,
    })
}

/// The first program with this name in `PATH`, but not in the directory `except`.
fn find(name: &str, except: Option<&Path>) -> Option<PathBuf> {
    let except = except.and_then(|except| except.canonicalize().ok());
    let is_program = |file: &PathBuf| {
        fs::metadata(file).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 > 0)
    };
    env::split_paths(&env::var_os("PATH")?)
        .filter(|directory| except.is_none() || directory.canonicalize().ok() != except)
        .map(|directory| directory.join(name))
        .find(is_program)
}

fn heavy_commands(programs: &Path) -> String {
    let general = programs.with_file_name("commands");
    let mut commands = fs::read_to_string(general).unwrap_or_default();
    let project = env::var_os(WAITING).and_then(|file| fs::read_to_string(file).ok());
    commands.push('\n');
    commands.push_str(&project.unwrap_or_default());
    commands
}

/// The command that `timeout` starts, and otherwise the command itself.
fn without_limit<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    if !WITH_LIMIT.contains(&file_name(words[0])) {
        return words;
    }
    let mut rest = &words[1..];
    while let Some(option) = rest.first().filter(|word| word.starts_with('-')) {
        let has_value = ["-k", "-s", "--kill-after", "--signal"].contains(option);
        rest = rest.get(1 + usize::from(has_value)..).unwrap_or_default();
    }
    // The first one is the limit.
    rest = rest.get(1..).unwrap_or_default();
    if rest.first() == Some(&"env") {
        let words = rest[1..].iter().take_while(|word| word.contains('='));
        rest = &rest[1 + words.count()..];
    }
    rest
}

/// Whether a line of the list names this command. The words of the line must follow each other in
/// the arguments, but options can be between them.
fn is_in(list: &str, words: &[&str]) -> bool {
    let Some((program, arguments)) = words.split_first() else {
        return false;
    };
    let arguments: Vec<_> = arguments.iter().take_while(|word| **word != "--").collect();
    if arguments
        .iter()
        .any(|a| ["--help", "--version"].contains(a))
    {
        return false;
    }
    list.lines().any(|line| {
        let mut line = line.split_whitespace();
        let Some(name) = line.next() else {
            return false;
        };
        let name = name.trim_start_matches("./");
        let is_program = match name.contains('/') {
            true => Path::new(program.trim_start_matches("./")).ends_with(name),
            false => file_name(program) == name,
        };
        let mut arguments = arguments.iter();
        is_program && line.all(|word| arguments.any(|argument| **argument == word))
    })
}

fn file_name(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_commands_are_recognized() {
        let list = "cargo test\nmake\nnpm run build\nbin/check";
        let is_heavy = |line: &str| {
            let words: Vec<_> = line.split(' ').collect();
            is_in(list, without_limit(&words))
        };
        for line in [
            "cargo test",
            "cargo +nightly --config x test -p a",
            "/usr/bin/make",
            "npm run --silent build",
            "./bin/check",
            "/project/bin/check --all",
            "timeout 110 cargo test",
            "gtimeout -k 5 --signal=INT 2m env A=1 B=2 bin/check",
        ] {
            assert!(is_heavy(line), "{line}");
        }
        for line in [
            "cargo metadata",
            "cargo run -- test",
            "cargo test --help",
            "npm build run",
            "check",
            "timeout 5",
            "timeout -k",
            "timeout 5 sleep 1",
        ] {
            assert!(!is_heavy(line), "{line}");
        }
    }
}
