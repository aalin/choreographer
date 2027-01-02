//! What runs instead of a heavy command of a worker: it waits for a turn, and then becomes the
//! real program. So arguments, input, output, signals and the exit code stay as they are. Only a
//! benchmark is a child, see `benchmark.rs`.

mod benchmark;

use super::{
    BENCHMARK, HELD, KEEPER, Lock, NoTurn, PROGRAMS, TAKE, TAKE_IF_HEAVY, Turns, WAITING,
    WAITING_FILE, WAITING_FOR_BENCHMARK_FILE, WITH_LIMIT,
};
use choreographer_client::start;
use rustix::process::{Pid, Signal, kill_process, nice, test_kill_process};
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
/// The option of `take-turn` for a benchmark.
const ALONE: &str = "--alone";
const TOO_LONG: &str = "it has waited too long";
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
    if name == BENCHMARK {
        return Some(benchmark::become_benchmark(&programs, &words));
    }
    let mut is_alone = false;
    let is_ours = name == TAKE || name == TAKE_IF_HEAVY;
    if is_ours {
        words.remove(0);
        if name == TAKE && words.first().is_some_and(|word| word == ALONE) {
            words.remove(0);
            is_alone = true;
        }
        if words.is_empty() {
            let option = if name == TAKE { " [--alone]" } else { "" };
            eprintln!("Usage: {name}{option} COMMAND [ARGUMENTS]");
            return Some(ExitCode::from(2));
        }
    } else {
        // Also if it was called by its path, which would lead back to us.
        words[0] = name.clone().into();
    }
    is_alone |= take_out_alone(&mut words);
    Some(run(&programs, &words, name == TAKE, is_alone))
}

fn run(programs: &Path, words: &[OsString], is_heavy: bool, is_alone: bool) -> ExitCode {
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
    let shown: String = texts.join(" ").chars().take(80).collect();
    if is_alone {
        return benchmark::run(programs, &real, words, &shown);
    }
    let is_heavy = env::var_os(HELD).is_none()
        && (is_heavy || is_in(&heavy_commands(programs), without_limit(&texts)));
    if is_heavy && let Err(problem) = wait(programs, &shown) {
        eprintln!("choreographer: runs {shown} without a turn: {problem}");
    }
    become_program(&real, words, is_heavy)
}

/// Waits for a turn, which then lasts until this process ends, also as another program.
fn wait(programs: &Path, shown: &str) -> io::Result<()> {
    let mut waiting = Waiting::new(shown);
    let taken = turns(programs).take(false, |for_benchmark| waiting.go_on(for_benchmark));
    let (lock, problem) = match taken {
        Ok(turn) => (turn, None),
        Err(NoTurn::TooLong(lock)) => (lock, Some(TOO_LONG)),
        Err(NoTurn::Stopped) => unreachable!("it always goes on"),
        Err(NoTurn::Failed(error)) => return Err(error),
    };
    if problem.is_none() {
        waiting.has_turn();
    }
    let lock = lock.hand_over().expect("the turn has a file");
    start_keeper(programs, lock.into(), None)?;
    problem.map_or(Ok(()), |problem| Err(io::Error::other(problem)))
}

fn turns(programs: &Path) -> Turns {
    let directory = programs.parent().expect("it is inside our directory");
    Turns(directory.to_owned())
}

/// Says that a command waits, in its own output and to the daemon.
struct Waiting<'a> {
    shown: &'a str,
    began: Instant,
    since: Option<Instant>,
    /// What it has said already: that it waits for its turn, and for a benchmark.
    said: [bool; 2],
    waits: Option<Lock>,
    for_benchmark: Option<Lock>,
}

impl<'a> Waiting<'a> {
    fn new(shown: &'a str) -> Self {
        Self {
            shown,
            began: Instant::now(),
            since: None,
            said: [false; 2],
            waits: None,
            for_benchmark: None,
        }
    }

    fn go_on(&mut self, for_benchmark: bool) -> bool {
        if self.began.elapsed() <= UNNOTICED {
            return true;
        }
        if for_benchmark != self.for_benchmark.is_some() {
            self.for_benchmark =
                (for_benchmark.then(|| mark(WAITING_FOR_BENCHMARK_FILE))).flatten();
        }
        if self.since.is_none() {
            self.since = Some(Instant::now());
            self.waits = mark(WAITING_FILE);
        }
        if !std::mem::replace(&mut self.said[usize::from(for_benchmark)], true) {
            let shown = self.shown;
            let what = match for_benchmark {
                true => format!("waits for a benchmark to end before it runs {shown}"),
                false => format!("waits for its turn to run {shown}"),
            };
            eprintln!("choreographer: {what}. It has not started yet.");
        }
        true
    }

    fn has_turn(&self) {
        if let Some(since) = self.since {
            let seconds = since.elapsed().as_secs();
            eprintln!("choreographer: has its turn after {seconds} seconds.");
        }
    }
}

/// Locks a file in the directory of the run, which tells the daemon what this command does.
fn mark(name: &str) -> Option<Lock> {
    let file = PathBuf::from(env::var_os(WAITING)?).with_file_name(name);
    let file = File::open(file).ok()?;
    file.lock_shared().ok()?;
    Some(Lock(Some(file)))
}

/// Starts a process that keeps what it gets as its standard input until this one has ended, also
/// as another program. With `parent`, this process also ends when that one has ended.
fn start_keeper(programs: &Path, lock: Stdio, parent: Option<Pid>) -> io::Result<()> {
    let mut keeper = Command::new(programs.join(KEEPER));
    keeper
        .arg(std::process::id().to_string())
        .args(parent.map(|parent| parent.to_string()))
        .stdin(lock)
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
    /// The last argument of the process that stays.
    const STAYS: &str = "alone";
    let (words, stays) = match words {
        [words @ .., last] if last == STAYS => (words, true),
        words => (words, false),
    };
    if words.len() < 2 {
        return ExitCode::FAILURE;
    }
    if !stays {
        // The program must not find a child that it did not start, so the keeper is a grandchild.
        let mut keeper = Command::new(programs.join(KEEPER));
        keeper.args(&words[1..]).arg(STAYS);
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
    let pid = |index: usize| Pid::from_raw(words.get(index)?.to_str()?.parse().ok()?);
    let has_ended = |pid| test_kill_process(pid) == Err(rustix::io::Errno::SRCH);
    let parent = pid(2);
    if let Some(pid) = pid(1) {
        while !has_ended(pid) {
            if parent.is_some_and(has_ended) {
                let _ = kill_process(pid, Signal::KILL);
            }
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

/// Takes `take-turn --alone` out of a command such as `timeout 60 take-turn --alone x`, whose
/// limit would count the wait. Returns whether it was there.
fn take_out_alone(words: &mut Vec<OsString>) -> bool {
    let texts: Vec<_> = words.iter().map(|word| word.to_string_lossy()).collect();
    let texts: Vec<&str> = texts.iter().map(AsRef::as_ref).collect();
    let rest = without_limit(&texts);
    let begin = texts.len() - rest.len();
    let is_there = matches!(rest, [take, ALONE, _, ..] if file_name(take) == TAKE);
    if is_there {
        words.drain(begin..begin + 2);
    }
    is_there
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

    #[test]
    fn a_limit_in_front_of_a_benchmark_does_not_count_the_wait() {
        for (line, rest) in [
            ("timeout 60 take-turn --alone x y", "timeout 60 x y"),
            (
                "timeout -k 5 1m env A=1 /p/take-turn --alone x",
                "timeout -k 5 1m env A=1 x",
            ),
        ] {
            let mut words: Vec<OsString> = line.split(' ').map(Into::into).collect();
            assert!(take_out_alone(&mut words), "{line}");
            assert_eq!(words.join(" ".as_ref()), *rest);
        }
        for line in [
            "timeout 60 take-turn x",
            "timeout 60 take-turn --alone",
            "x",
        ] {
            let mut words: Vec<OsString> = line.split(' ').map(Into::into).collect();
            assert!(!take_out_alone(&mut words), "{line}");
            assert_eq!(words.join(" ".as_ref()), *line);
        }
    }
}
