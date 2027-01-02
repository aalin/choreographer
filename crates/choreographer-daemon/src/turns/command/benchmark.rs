//! `take-turn --alone` runs a benchmark while nothing else has a turn.
//!
//! Something has to report after the benchmark has ended, so here this process stays, and the
//! benchmark is its child. This process holds the turns and passes signals on. If it is killed,
//! the system releases the turns, and a keeper ends the benchmark.

use super::super::{ALONE, ALONE_FILE, BENCHMARK, BENCHMARK_FILE, HELD, NoTurn};
use super::{TOO_LONG, Waiting, become_program, mark, start_keeper, turns};
use choreographer_client::start;
use rustix::process::{Pid, Signal, getpgid, getpgrp, getppid, kill_process};
use rustix::termios::tcgetpgrp;
use signal_hook::consts::{SIGCHLD, SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2};
use signal_hook::iterator::Signals;
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::sync::mpsc::channel;
use std::thread;

pub(super) fn run(programs: &Path, real: &Path, words: &[OsString], shown: &str) -> ExitCode {
    let mut without = None;
    let taken = match env::var_os(HELD) {
        Some(_) => Err("a command that already has a turn has started it".to_owned()),
        None => {
            let mut waiting = Waiting::new(shown);
            match turns(programs).take_alone(|for_benchmark| waiting.go_on(for_benchmark)) {
                Ok(alone) => {
                    waiting.has_turn();
                    Ok(alone)
                }
                Err(NoTurn::TooLong(lock)) => {
                    without = Some(lock);
                    Err(TOO_LONG.to_owned())
                }
                Err(NoTurn::Stopped) => unreachable!("it always goes on"),
                Err(NoTurn::Failed(error)) => Err(error.to_string()),
            }
        }
    };
    match &taken {
        Ok(_) => eprintln!("choreographer: runs {shown} alone."),
        Err(problem) => eprintln!("choreographer: runs {shown}, but NOT alone: {problem}."),
    }
    eprintln!("choreographer: load before: {}", load());

    let (ended, end) = channel();
    let keeper = thread::spawn(move || {
        // The order tells the daemon whether the benchmark has ended or is not alone any more.
        let mut alone = taken.is_ok().then(|| mark(ALONE_FILE)).flatten();
        let benchmark = mark(BENCHMARK_FILE);
        let result = taken.and_then(|taken| {
            let over = || {
                alone = None;
                eprintln!(
                    "choreographer: the benchmark has run for {}. Builds, tests and checks go on \
                     beside it now, so its results are not reliable from here on.",
                    limit()
                );
            };
            match taken.keep(ALONE, &end, over) {
                true => Ok(()),
                false => Err(format!("it took longer than {}", limit())),
            }
        });
        let _ = end.recv();
        drop(benchmark);
        drop(alone);
        result
    });
    let mut benchmark = Command::new(programs.join(BENCHMARK));
    benchmark
        .arg(std::process::id().to_string())
        .arg(real)
        .args(words)
        .env(HELD, "1");
    let status = start::spawn(&mut benchmark).and_then(|mut child| wait_for(&mut child));
    let load = load();
    drop(ended);
    let result = keeper.join().expect("it does not panic");
    drop(without);

    eprintln!("choreographer: load after: {load}");
    match result {
        Ok(()) => eprintln!("choreographer: the benchmark ran alone the whole time."),
        Err(problem) => eprintln!(
            "choreographer: the benchmark did NOT run alone the whole time: {problem}. Its \
             results are not reliable."
        ),
    }
    match status {
        Ok(status) => end_like(status),
        Err(error) => {
            eprintln!("{}: {error}", real.display());
            ExitCode::from(126)
        }
    }
}

fn limit() -> String {
    format!("{} minutes", ALONE.as_secs() / 60)
}

/// Waits until the benchmark has ended, and passes signals on to it.
fn wait_for(child: &mut Child) -> io::Result<ExitStatus> {
    // Only now, because the benchmark has to inherit which signals are ignored.
    let passed_on = [SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2];
    let mut signals = Signals::new(passed_on.iter().chain([&SIGCHLD]))?;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        for signal in signals.wait() {
            if signal != SIGCHLD {
                pass_on(signal, child);
            }
        }
    }
}

fn pass_on(signal: i32, child: &Child) {
    let Some(pid) = Pid::from_raw(child.id() as i32) else {
        return;
    };
    // The terminal sends these to its whole foreground group, so the benchmark has them already. A
    // second one can mean that it should not clean up. `timeout` leaves the group.
    let own = getpgrp();
    let is_from_terminal = [SIGINT, SIGQUIT].contains(&signal)
        && getpgid(Some(pid)) == Ok(own)
        && File::open("/dev/tty").is_ok_and(|terminal| tcgetpgrp(terminal) == Ok(own));
    if !is_from_terminal && let Some(signal) = Signal::from_named_raw(signal) {
        let _ = kill_process(pid, signal);
    }
}

/// Ends this process with the same exit code or signal.
fn end_like(status: ExitStatus) -> ExitCode {
    if let Some(signal) = status.signal() {
        let _ = signal_hook::low_level::emulate_default_handler(signal);
        return ExitCode::from(128u8.saturating_add(signal as u8));
    }
    ExitCode::from(status.code().unwrap_or(1) as u8)
}

/// What the child does: it starts a keeper, and then becomes the benchmark. So at no moment can it
/// stay behind if its parent is killed.
pub(super) fn become_benchmark(programs: &Path, words: &[OsString]) -> ExitCode {
    let [_, parent, real, words @ ..] = words else {
        return ExitCode::FAILURE;
    };
    let parent = parent.to_str().and_then(|pid| pid.parse().ok());
    let Some(parent) = parent.and_then(Pid::from_raw).filter(|_| !words.is_empty()) else {
        return ExitCode::FAILURE;
    };
    if let Err(error) = start_keeper(programs, Stdio::null(), Some(parent)) {
        eprintln!("choreographer: nothing ends the benchmark if take-turn is killed: {error}");
    }
    // The keeper could wait for the wrong process if it has started after the end of the parent.
    if getppid() != Some(parent) {
        return ExitCode::FAILURE;
    }
    become_program(Path::new(real), words, false)
}

/// How busy the computer is, also because of other programs.
fn load() -> String {
    let text = fs::read_to_string("/proc/loadavg").ok().or_else(|| {
        let mut command = Command::new("/usr/sbin/sysctl");
        let output = start::output(command.args(["-n", "vm.loadavg"])).ok()?;
        String::from_utf8(output.stdout).ok()
    });
    let text = text.unwrap_or_default();
    // With a decimal comma in some languages.
    let numbers = text.split_whitespace().map(|word| word.replace(',', "."));
    let numbers: Vec<_> = numbers
        .filter_map(|word| word.parse::<f64>().ok())
        .take(3)
        .map(|number| format!("{number:.2}"))
        .collect();
    let load = match numbers.len() {
        3 => format!("{} (1, 5 and 15 minutes)", numbers.join(", ")),
        _ => "unknown".to_owned(),
    };
    let cores = thread::available_parallelism().map_or("unknown".into(), |n| n.to_string());
    format!("{load}, cores: {cores}")
}
