//! Heavy commands, such as builds and tests, take turns in all projects together.
//!
//! A turn is a lock on one of a few files. The system releases it when the process that holds it
//! ends, however that happens. The files are only opened for reading, because the sandboxes of
//! the agents allow no more. See `docs/architecture.md`.
//!
//! The user can change the number of turns while commands have or want one. So the files stay, and
//! `max` says how many commands may have one. Whoever takes a turn reads it each time.
//!
//! A benchmark needs all turns. It first closes a door (`alone`), so that nobody takes a new one.
//! Whoever takes a turn looks at the door afterwards, and a benchmark looks at the turns after it
//! has closed the door. So one of them always sees the other.

pub mod command;

use crate::config::{GlobalConfig, ProjectConfig};
use choreographer_client::Paths;
use std::collections::{HashMap, hash_map::Entry};
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Is set for everything below a command that has a turn, so that it does not wait for another.
pub const HELD: &str = "CHOREOGRAPHER_TURN";
/// Names the file of a run that is locked while one of its commands waits. It lists the heavy
/// commands of the project.
pub const WAITING: &str = "CHOREOGRAPHER_WAITING";

/// The name of that file in the directory of the run.
pub const WAITING_FILE: &str = "waiting";
/// Is locked next to it while the command waits because of a benchmark.
const WAITING_FOR_BENCHMARK_FILE: &str = "waiting-for-benchmark";
/// Is locked next to it while the run has a benchmark that has started.
const BENCHMARK_FILE: &str = "benchmark";
/// Is locked before that one and released after it, as long as nothing else has a turn.
const ALONE_FILE: &str = "benchmark-alone";

/// Where the programs are that stand in front of heavy commands, inside our directory.
const PROGRAMS: &str = "turns/bin";
/// Takes a turn for the command in its arguments.
const TAKE: &str = "take-turn";
/// The same, but only if the command is in one of the lists.
const TAKE_IF_HEAVY: &str = "take-turn-if-heavy";
/// Gives a turn back when another process has ended.
const KEEPER: &str = "keep-turn";
/// Becomes a benchmark, which ends with the process that started it.
const BENCHMARK: &str = "run-benchmark";
/// Would count the waiting, so the turn is taken before they start.
const WITH_LIMIT: [&str; 2] = ["timeout", "gtimeout"];

const POLL: Duration = Duration::from_millis(200);
/// How long workers' commands let checks go first.
const YIELD: Duration = Duration::from_secs(5 * 60);
/// After this, something must be wrong, and the command runs without a turn.
const PATIENCE: Duration = Duration::from_secs(30 * 60);
/// How long a benchmark may hold up all others after its start.
const ALONE: Duration = Duration::from_secs(10 * 60);

/// Is locked while a benchmark has or wants all turns. Then nobody else takes one.
const DOOR: &str = "alone";
/// Whoever waited at the closed door shares a lock on this until it has its turn. The next
/// benchmark lets them go first.
const FIRST: &str = "before-benchmark";
/// Shared by what runs without a turn after it has waited too long. No benchmark starts meanwhile.
const WITHOUT: &str = "without-turn";
/// A benchmark holds this until it ends, also if the others go on before.
const NEXT_BENCHMARK: &str = "next-benchmark";

/// The files that everybody who wants a turn uses.
pub struct Turns(PathBuf);

/// A lock that ends when this is dropped. Closing the file would not be enough: a program that
/// another thread starts at that moment has a copy of it for a short time.
#[derive(Debug)]
pub struct Lock(Option<File>);

impl Lock {
    /// Locks the file if nobody else has a lock on it now.
    fn now(file: &Path) -> io::Result<Option<Self>> {
        let file = File::open(file)?;
        Ok(try_lock(&file)?.then_some(Self(Some(file))))
    }

    /// Shares the lock with others who share it, if nobody has it alone now.
    fn shared(file: &Path) -> io::Result<Option<Self>> {
        let file = File::open(file)?;
        match file.try_lock_shared() {
            Ok(()) => Ok(Some(Self(Some(file)))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Leaves the lock to whoever gets the file.
    fn hand_over(mut self) -> Option<File> {
        self.0.take()
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if let Some(file) = &self.0 {
            let _ = file.unlock();
        }
    }
}

/// Why somebody who wanted a turn has none.
#[derive(Debug)]
pub enum NoTurn {
    /// It can run without one, and keeps this until it ends, so that no benchmark starts.
    TooLong(Lock),
    /// The caller does not want it any more.
    Stopped,
    Failed(io::Error),
}

impl From<io::Error> for NoTurn {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

/// All turns, for a benchmark.
#[derive(Debug)]
pub struct Alone {
    /// The door is the last one, because they are released in this order.
    turns: Vec<Lock>,
    /// Keeps the next benchmark away.
    _next: Lock,
}

impl Alone {
    /// Keeps all turns until the other side of `ended` is gone, but not longer than `limit`. Then
    /// it gives them back and calls `over`. Returns whether it kept them until the end.
    fn keep(mut self, limit: Duration, ended: &Receiver<()>, over: impl FnOnce()) -> bool {
        if ended.recv_timeout(limit) != Err(RecvTimeoutError::Timeout) {
            return true;
        }
        self.turns.clear();
        over();
        let _ = ended.recv();
        false
    }
}

/// Somebody who waits for a turn.
struct Wait<'a> {
    turns: &'a Turns,
    is_benchmark: bool,
    /// Whether it has closed the door itself.
    has_closed: bool,
    last: Instant,
    /// How long it has waited while the door was open, and closed by somebody else.
    open: Duration,
    closed: Duration,
    /// See [`FIRST`].
    first: Option<Lock>,
}

impl<'a> Wait<'a> {
    fn new(turns: &'a Turns, is_benchmark: bool) -> Self {
        Self {
            turns,
            is_benchmark,
            has_closed: false,
            last: Instant::now(),
            open: Duration::ZERO,
            closed: Duration::ZERO,
            first: None,
        }
    }

    /// Is called again and again. It fails if the wait is over.
    fn go_on(&mut self, go_on: &mut impl FnMut(bool) -> bool) -> Result<(), NoTurn> {
        let is_closed = !self.has_closed && self.turns.is_closed()?;
        let passed = self.last.elapsed();
        self.last += passed;
        if is_closed {
            self.closed += passed;
        } else {
            self.open += passed;
        }
        if is_closed && !self.is_benchmark && self.first.is_none() {
            self.first = Lock::shared(&self.turns.file(FIRST))?;
        }
        if !go_on(is_closed) {
            return Err(NoTurn::Stopped);
        }
        // Nobody runs beside a benchmark only because that one took long. But a benchmark that
        // somebody has suspended would never open the door.
        let is_stuck = !self.is_benchmark && self.closed > PATIENCE + ALONE;
        if (is_stuck || (!is_closed && self.open > PATIENCE))
            && let Some(without) = Lock::shared(&self.turns.file(WITHOUT))?
            && (is_stuck || self.has_closed || !self.turns.is_closed()?)
        {
            return Err(NoTurn::TooLong(without));
        }
        Ok(())
    }
}

impl Turns {
    pub fn new(paths: &Paths) -> Self {
        Self(paths.home().join("turns"))
    }

    /// Creates the files when the daemon starts.
    pub fn prepare(&self, config: &GlobalConfig, program: &Path) -> io::Result<()> {
        let bin = self.0.join("bin");
        if bin.exists() {
            fs::remove_dir_all(&bin)?;
        }
        self.change(config, program)
    }

    /// Applies other settings while commands have or want turns.
    pub fn change(&self, config: &GlobalConfig, program: &Path) -> io::Result<()> {
        let bin = self.0.join("bin");
        for directory in [&bin, &self.slots()] {
            let mut builder = DirBuilder::new();
            builder.recursive(true).mode(0o700).create(directory)?;
        }
        // A file that is removed or replaced would lose its locks, so all of them stay.
        for slot in 0..config.max_heavy_commands {
            create(&self.slots().join(slot.to_string()))?;
        }
        create(&self.gate(true))?;
        create(&self.gate(false))?;
        for name in [DOOR, FIRST, WITHOUT, NEXT_BENCHMARK] {
            create(&self.file(name))?;
        }
        self.replace("max", &config.max_heavy_commands.to_string())?;
        self.replace("commands", &config.heavy_commands.join("\n"))?;
        let programs = config.heavy_commands.iter();
        let programs = programs.filter_map(|command| command.split_whitespace().next());
        let mut programs: Vec<_> = programs.filter(|name| !name.contains('/')).collect();
        programs.extend(WITH_LIMIT);
        programs.extend([TAKE, TAKE_IF_HEAVY, KEEPER, BENCHMARK]);
        programs.sort_unstable();
        programs.dedup();
        // Links of commands that are not heavy any more do no harm, because these programs look at
        // the list. Without a link, a command that starts at this moment would get no turn.
        for name in programs {
            match symlink(program, bin.join(name)) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }

    /// Writes a file in one step, because commands can read it at any time.
    fn replace(&self, name: &str, text: &str) -> io::Result<()> {
        let new = self.0.join(format!("{name}.new"));
        fs::write(&new, text)?;
        fs::rename(new, self.0.join(name))
    }

    fn slots(&self) -> PathBuf {
        self.file("slots")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Whether a benchmark has or wants all turns.
    fn is_closed(&self) -> io::Result<bool> {
        is_locked(&self.file(DOOR))
    }

    /// Only the one who holds the lock on this file looks for a free turn. The system gives it to
    /// the others in the order in which they came.
    fn gate(&self, is_check: bool) -> PathBuf {
        self.0.join(if is_check { "next-check" } else { "next" })
    }

    /// Takes a turn if one is free now.
    fn try_take(&self) -> io::Result<Option<Lock>> {
        if self.is_closed()? {
            return Ok(None);
        }
        let max = fs::read_to_string(self.0.join("max"))?;
        let max: usize = max.trim().parse().map_err(io::Error::other)?;
        let mut own = None;
        let mut taken = 0;
        for slot in fs::read_dir(self.slots())? {
            let slot = slot?;
            let number = slot.file_name().to_string_lossy().parse::<usize>();
            let is_in_use = number.is_ok_and(|number| number < max);
            if own.is_none() && is_in_use {
                let file = File::open(slot.path())?;
                if try_lock(&file)? {
                    own = Some(Lock(Some(file)));
                    continue;
                }
            }
            taken += usize::from(is_locked(&slot.path())?);
        }
        // If there were more turns before, commands can still have those. They count, too. And a
        // benchmark may have closed the door meanwhile, which counts more.
        let is_ours = taken < max && !self.is_closed()?;
        Ok(own.filter(|_| is_ours))
    }

    /// Waits for a turn, which lasts as long as the result is kept. If none is free, `go_on` is
    /// called again and again until there is one, and says whether to wait any longer. It is told
    /// whether the reason is a benchmark.
    pub fn take(
        &self,
        is_check: bool,
        mut go_on: impl FnMut(bool) -> bool,
    ) -> Result<Lock, NoTurn> {
        let mut wait = Wait::new(self, false);
        let _gate = Self::queue(&self.gate(is_check), &mut wait, &mut go_on)?;
        let first = Instant::now();
        loop {
            if (is_check || first.elapsed() > YIELD || !is_locked(&self.gate(true))?)
                && let Some(turn) = self.try_take()?
            {
                return Ok(turn);
            }
            wait.go_on(&mut go_on)?;
            thread::sleep(POLL);
        }
    }

    /// The same for a benchmark, which gets all turns. Nobody gets a new one from the moment when
    /// it is the next benchmark and everybody has had a turn who waited for the one before.
    pub fn take_alone(&self, mut go_on: impl FnMut(bool) -> bool) -> Result<Alone, NoTurn> {
        let mut wait = Wait::new(self, true);
        let next = Self::queue(&self.file(NEXT_BENCHMARK), &mut wait, &mut go_on)?;
        let door = loop {
            if let Some(door) = self.close()? {
                break door;
            }
            wait.go_on(&mut go_on)?;
            thread::sleep(POLL);
        };
        wait.has_closed = true;
        // By their files, because there can be new ones meanwhile.
        let mut taken = HashMap::new();
        loop {
            let mut is_alone = true;
            for slot in fs::read_dir(self.slots())? {
                let slot = slot?.path();
                if let Entry::Vacant(free) = taken.entry(slot) {
                    match Lock::now(free.key())? {
                        Some(turn) => drop(free.insert_entry(turn)),
                        None => is_alone = false,
                    }
                }
            }
            if is_alone {
                let turns = taken.into_values().chain([door]).collect();
                return Ok(Alone { turns, _next: next });
            }
            wait.go_on(&mut go_on)?;
            thread::sleep(POLL);
        }
    }

    /// Closes the door for a benchmark, unless somebody goes first or runs without a turn.
    fn close(&self) -> io::Result<Option<Lock>> {
        let is_free = |name| Ok::<_, io::Error>(Lock::now(&self.file(name))?.is_some());
        if !is_free(FIRST)? || !is_free(WITHOUT)? {
            return Ok(None);
        }
        let door = Lock::now(&self.file(DOOR))?;
        // Somebody may have run out of patience just before.
        Ok(door.filter(|_| is_free(WITHOUT).unwrap_or(false)))
    }

    /// Waits for the lock on a file, which the system gives in the order of arrival.
    fn queue(
        gate: &Path,
        wait: &mut Wait,
        go_on: &mut impl FnMut(bool) -> bool,
    ) -> Result<Lock, NoTurn> {
        let gate = File::open(gate)?;
        if try_lock(&gate)? {
            return Ok(Lock(Some(gate)));
        }
        let (sender, receiver) = channel();
        // If nobody waits for it any more, the file is closed and the next one gets the lock.
        thread::spawn(move || {
            let locked = loop {
                match gate.lock() {
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    result => break result.map(|()| Lock(Some(gate))),
                }
            };
            let _ = sender.send(locked);
        });
        loop {
            wait.go_on(go_on)?;
            match receiver.recv_timeout(POLL) {
                Ok(gate) => return Ok(gate?),
                Err(RecvTimeoutError::Timeout) => {}
                Err(error) => return Err(io::Error::other(error).into()),
            }
        }
    }
}

/// What the commands of a worker need to take turns.
pub struct Access {
    /// The programs that stand in front of heavy commands.
    pub programs: PathBuf,
    /// See [`WAITING`].
    pub waiting: PathBuf,
    /// Claude replaces `PATH` before each command. Then it runs this script.
    pub script: PathBuf,
}

impl Access {
    /// Writes the files for one run into its directory.
    pub fn create(paths: &Paths, directory: &Path, config: &ProjectConfig) -> crate::Result<Self> {
        let turns = Turns::new(paths);
        let access = Self {
            programs: paths.home().join(PROGRAMS),
            waiting: directory.join(WAITING_FILE),
            script: directory.join("turns.sh"),
        };
        // Anything more than a simple command cannot be recognized.
        let is_simple = |c: char| c.is_ascii_alphanumeric() || "._-+:=@/ ".contains(c);
        let checks = config.checks.commands.iter();
        let checks: Vec<_> = checks.filter(|c| c.chars().all(is_simple)).collect();
        let text: String = checks.iter().map(|check| format!("{check}\n")).collect();
        fs::write(&access.waiting, text)?;
        for name in [WAITING_FOR_BENCHMARK_FILE, BENCHMARK_FILE, ALONE_FILE] {
            create(&directory.join(name))?;
        }

        let general = fs::read_to_string(turns.0.join("commands")).unwrap_or_default();
        let all = checks.iter().map(|check| check.as_str());
        let mut scripts: Vec<_> = all
            .chain(general.lines())
            .filter(|command| command.chars().all(is_simple))
            .filter_map(|command| command.split_whitespace().next())
            .filter(|program| program.contains('/') && !program.contains('='))
            .map(|program| program.trim_start_matches("./"))
            .collect();
        scripts.sort_unstable();
        scripts.dedup();
        let own = config.workspace.env.get(command::ENV_FILE);
        fs::write(
            &access.script,
            script(&access.programs, &scripts, own.map(String::as_str)),
        )?;
        Ok(access)
    }
}

/// A shell finds programs without `/` through `PATH`. For the others there are functions.
fn script(programs: &Path, scripts: &[&str], own: Option<&str>) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
    let mut text = String::new();
    if let Some(own) = own.map(quote) {
        text += &format!("[ ! -r {own} ] || . {own}\n");
    }
    text += &format!(
        "export PATH={}:\"$PATH\"\n",
        quote(&programs.to_string_lossy())
    );
    let take = quote(&programs.join(TAKE_IF_HEAVY).to_string_lossy());
    for name in scripts {
        for name in [(*name).to_owned(), format!("./{name}")] {
            text += &format!(
                "{name}() {{ if [ -x {take} ]; then {take} {name} \"$@\"; \
                 else command {name} \"$@\"; fi; }}\n"
            );
        }
    }
    text
}

/// Whether somebody holds a lock on the file.
pub fn is_locked(file: &Path) -> io::Result<bool> {
    let file = File::open(file)?;
    match file.try_lock_shared() {
        Ok(()) => file.unlock().map(|()| false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// What the heavy commands of a run do. Of several, a benchmark that runs counts most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Waits,
    WaitsForBenchmark,
    RunsAlone,
    RunsNotAlone,
}

impl Doing {
    /// Looks at the files in the directory of the run.
    pub fn of(directory: &Path) -> Option<Self> {
        let is_held = |name| is_held(&directory.join(name));
        if is_held(BENCHMARK_FILE) {
            if is_held(ALONE_FILE) {
                return Some(Self::RunsAlone);
            }
            // Otherwise it has ended in between.
            if is_held(BENCHMARK_FILE) {
                return Some(Self::RunsNotAlone);
            }
        }
        if !is_held(WAITING_FILE) {
            return None;
        }
        Some(match is_held(WAITING_FOR_BENCHMARK_FILE) {
            true => Self::WaitsForBenchmark,
            false => Self::Waits,
        })
    }
}

/// The note for a command that waits. The TUI recognizes how it begins.
pub fn waits(for_benchmark: bool, command: &str) -> String {
    match for_benchmark {
        true => format!("Waits for a benchmark to end before it runs {command}"),
        false => format!("Waits for its turn to run {command}"),
    }
}

/// Whether a command of the run has locked its file. They share the lock, so ask for all of it.
pub fn is_held(file: &Path) -> bool {
    File::open(file).is_ok_and(|file| match try_lock(&file) {
        Ok(true) => {
            drop(Lock(Some(file)));
            false
        }
        Ok(false) => true,
        Err(_) => false,
    })
}

fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Creates the file if it is missing.
fn create(file: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.append(true).create(true).mode(0o600).open(file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turns(count: usize) -> (tempfile::TempDir, Turns) {
        let temp = tempfile::tempdir().unwrap();
        let turns = Turns(temp.path().join("turns"));
        let config = GlobalConfig {
            max_heavy_commands: count,
            ..GlobalConfig::default()
        };
        turns.prepare(&config, Path::new("/missing")).unwrap();
        (temp, turns)
    }

    fn now(turns: &Turns, is_check: bool) -> Option<Lock> {
        match turns.take(is_check, |_| false) {
            Ok(turn) => Some(turn),
            Err(NoTurn::Stopped) => None,
            Err(problem) => panic!("{problem:?}"),
        }
    }

    #[test]
    fn there_are_only_so_many_turns_and_each_can_be_used_again() {
        let (_temp, turns) = turns(2);
        let first = now(&turns, false).unwrap();
        let _second = now(&turns, true).unwrap();
        assert!(now(&turns, false).is_none() && now(&turns, true).is_none());
        // A program that starts at this moment has a copy of the file.
        let _copy = first.0.as_ref().unwrap().try_clone().unwrap();
        drop(first);
        assert!(now(&turns, false).is_some());
    }

    #[test]
    fn the_number_of_turns_can_change_while_some_are_taken() {
        let (_temp, turns) = turns(3);
        let change = |count| {
            let config = GlobalConfig {
                max_heavy_commands: count,
                ..GlobalConfig::default()
            };
            turns.change(&config, Path::new("/missing")).unwrap();
        };
        let mut taken: Vec<_> = (0..2).map(|_| now(&turns, false).unwrap()).collect();
        change(1);
        while let Some(turn) = taken.pop() {
            assert!(now(&turns, false).is_none(), "those that go on count");
            drop(turn);
        }
        let first = now(&turns, false).unwrap();
        assert!(now(&turns, true).is_none());

        // A command that waits already gets one of the new turns.
        let second = turns.take(false, |_| {
            change(2);
            true
        });
        assert!(second.is_ok());
        drop(first);
    }

    #[test]
    fn a_waiting_check_goes_first() {
        let (_temp, turns) = turns(1);
        let turn = now(&turns, false).unwrap();
        // While the check waits, somebody else gives the turn back and wants the next one.
        let mut turn = Some(turn);
        let taken = turns.take(true, |_| {
            drop(turn.take());
            assert!(now(&turns, false).is_none());
            true
        });
        assert!(taken.is_ok());
    }

    /// Takes all turns if that is possible at once.
    fn alone_now(turns: &Turns) -> Option<Alone> {
        match turns.take_alone(|_| false) {
            Ok(alone) => Some(alone),
            Err(NoTurn::Stopped) => None,
            Err(problem) => panic!("{problem:?}"),
        }
    }

    /// Takes all turns after another benchmark has given up while it was in the queue. That one
    /// can still get the lock for a moment, until its thread notices that nobody waits.
    fn alone_soon(turns: &Turns) -> Alone {
        let start = Instant::now();
        let alone = turns.take_alone(|_| start.elapsed() < Duration::from_secs(60));
        alone.expect("the turns are free")
    }

    #[test]
    fn a_benchmark_waits_for_all_turns_while_nobody_gets_a_new_one() {
        let (_temp, turns) = turns(3);
        let mut running: Vec<_> = (0..2).map(|_| now(&turns, false).unwrap()).collect();
        // One of them has a turn above the new limit.
        let config = GlobalConfig {
            max_heavy_commands: 1,
            ..GlobalConfig::default()
        };
        turns.change(&config, Path::new("/missing")).unwrap();
        let mut rounds = 0;
        let alone = turns.take_alone(|for_benchmark| {
            assert!(!for_benchmark, "it is the benchmark itself");
            assert!(now(&turns, false).is_none() && now(&turns, true).is_none());
            rounds += 1;
            drop(running.pop());
            true
        });
        assert_eq!(rounds, 2);
        // Also if there are more turns meanwhile.
        let config = GlobalConfig::default();
        turns.change(&config, Path::new("/missing")).unwrap();
        for is_check in [false, true] {
            let taken = turns.take(is_check, |for_benchmark| {
                assert!(for_benchmark);
                false
            });
            assert!(matches!(taken, Err(NoTurn::Stopped)));
        }
        assert!(alone_now(&turns).is_none());
        drop(alone.unwrap());
        assert!(now(&turns, false).is_some() && now(&turns, true).is_some());
        alone_soon(&turns);
    }

    #[test]
    fn a_benchmark_that_gives_up_leaves_nothing_closed() {
        let (_temp, turns) = turns(2);
        let running = now(&turns, false).unwrap();
        assert!(alone_now(&turns).is_none());
        let second = now(&turns, true).unwrap();
        drop((running, second));
        assert!(alone_now(&turns).is_some());
    }

    #[test]
    fn who_waited_for_a_benchmark_goes_before_the_next_one() {
        for is_check in [false, true] {
            let (_temp, turns) = turns(1);
            let mut first = Some(alone_now(&turns).unwrap());
            let taken = turns.take(is_check, |_| {
                // The benchmark ends, and the next one tries it at the same moment.
                drop(first.take());
                assert!(alone_now(&turns).is_none());
                true
            });
            let turn = taken.unwrap();
            // Now the next one is waiting, and a new command does not get in front of it.
            let mut turn = Some(turn);
            let alone = turns.take_alone(|_| {
                assert!(now(&turns, is_check).is_none());
                drop(turn.take());
                assert!(now(&turns, is_check).is_none());
                true
            });
            assert!(alone.is_ok());
        }
    }

    #[test]
    fn after_the_limit_the_others_go_on_but_no_other_benchmark() {
        let (_temp, turns) = turns(1);
        let (ended, end) = channel();
        let mut ended = Some(ended);
        let alone = alone_now(&turns).unwrap();
        let was_alone = alone.keep(Duration::ZERO, &end, || {
            assert!(now(&turns, false).is_some() && now(&turns, true).is_some());
            assert!(alone_now(&turns).is_none());
            drop(ended.take());
        });
        assert!(!was_alone);

        let (ended, end) = channel();
        drop(ended);
        let alone = alone_soon(&turns);
        assert!(alone.keep(ALONE, &end, || panic!("it has ended before")));
        assert!(now(&turns, false).is_some());
    }

    #[test]
    fn no_benchmark_starts_beside_what_runs_without_a_turn() {
        let (_temp, turns) = turns(1);
        let without = Lock::shared(&turns.file(WITHOUT)).unwrap().unwrap();
        assert!(alone_now(&turns).is_none());
        assert!(now(&turns, false).is_some(), "the others go on");
        drop(without);
        assert!(alone_now(&turns).is_some());
    }

    #[test]
    fn the_files_of_a_run_say_what_it_does() {
        let temp = tempfile::tempdir().unwrap();
        let hold = |name: &str| {
            create(&temp.path().join(name)).unwrap();
            Lock::shared(&temp.path().join(name)).unwrap().unwrap()
        };
        let doing = || Doing::of(temp.path());
        assert_eq!(doing(), None);
        let _waits = hold(WAITING_FILE);
        assert_eq!(doing(), Some(Doing::Waits));
        let _for_benchmark = hold(WAITING_FOR_BENCHMARK_FILE);
        assert_eq!(doing(), Some(Doing::WaitsForBenchmark));
        let alone = hold(ALONE_FILE);
        let _benchmark = hold(BENCHMARK_FILE);
        assert_eq!(doing(), Some(Doing::RunsAlone));
        drop(alone);
        assert_eq!(doing(), Some(Doing::RunsNotAlone));
    }

    #[test]
    fn the_shell_of_claude_finds_our_programs_and_scripts() {
        let temp = tempfile::tempdir().unwrap();
        let programs = temp.path().join("it's");
        fs::create_dir_all(temp.path().join("bin")).unwrap();
        fs::write(temp.path().join("own"), "OWN=1").unwrap();
        let own = temp.path().join("own");
        let mut text = script(&programs, &["bin/check"], own.to_str());
        text += "echo \"$OWN ${PATH%%:*}\"; ./bin/check a";
        // Our programs are missing, so the script itself has to run.
        fs::write(temp.path().join("bin/check"), "echo real $1").unwrap();
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        fs::set_permissions(temp.path().join("bin/check"), mode).unwrap();
        let mut bash = std::process::Command::new("bash");
        bash.args(["-c", &text]).current_dir(&temp);
        let output = choreographer_client::start::output(&mut bash).unwrap();
        let expected = format!("1 {}\nreal a\n", programs.display());
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    }
}
