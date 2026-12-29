//! Heavy commands, such as builds and tests, take turns in all projects together.
//!
//! A turn is a lock on one of a few files. The system releases it when the process that holds it
//! ends, however that happens. The files are only opened for reading, because the sandboxes of
//! the agents allow no more. See `docs/architecture.md`.
//!
//! The user can change the number of turns while commands have or want one. So the files stay, and
//! `max` says how many commands may have one. Whoever takes a turn reads it each time.

pub mod command;

use crate::config::GlobalConfig;
use crate::{Result, config::ProjectConfig};
use choreographer_client::Paths;
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Is set for everything below a command that has a turn, so that it does not wait for another.
pub const HELD: &str = "CHOREOGRAPHER_TURN";
/// Names the file of a run that is locked while one of its commands waits. It lists the heavy
/// commands of the project.
pub const WAITING: &str = "CHOREOGRAPHER_WAITING";

/// The name of that file in the directory of the run.
pub const WAITING_FILE: &str = "waiting";

/// Where the programs are that stand in front of heavy commands, inside our directory.
const PROGRAMS: &str = "turns/bin";
/// Takes a turn for the command in its arguments.
const TAKE: &str = "take-turn";
/// The same, but only if the command is in one of the lists.
const TAKE_IF_HEAVY: &str = "take-turn-if-heavy";
/// Gives a turn back when another process has ended.
const KEEPER: &str = "keep-turn";
/// Would count the waiting, so the turn is taken before they start.
const WITH_LIMIT: [&str; 2] = ["timeout", "gtimeout"];

const POLL: Duration = Duration::from_millis(200);
/// How long workers' commands let checks go first.
const YIELD: Duration = Duration::from_secs(5 * 60);
/// After this, something must be wrong, and the command runs without a turn.
const PATIENCE: Duration = Duration::from_secs(30 * 60);

/// The files that everybody who wants a turn uses.
pub struct Turns(PathBuf);

/// A lock that ends when this is dropped. Closing the file would not be enough: a program that
/// another thread starts at that moment has a copy of it for a short time.
pub struct Lock(Option<File>);

impl Lock {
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

pub enum Taken {
    /// The turn lasts as long as this is kept.
    Turn(Lock),
    TooLong,
    /// The caller does not want it any more.
    Stopped,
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
        self.replace("max", &config.max_heavy_commands.to_string())?;
        self.replace("commands", &config.heavy_commands.join("\n"))?;
        let programs = config.heavy_commands.iter();
        let programs = programs.filter_map(|command| command.split_whitespace().next());
        let mut programs: Vec<_> = programs.filter(|name| !name.contains('/')).collect();
        programs.extend(WITH_LIMIT);
        programs.extend([TAKE, TAKE_IF_HEAVY, KEEPER]);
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
        self.0.join("slots")
    }

    /// Only the one who holds the lock on this file looks for a free turn. The system gives it to
    /// the others in the order in which they came.
    fn gate(&self, is_check: bool) -> PathBuf {
        self.0.join(if is_check { "next-check" } else { "next" })
    }

    /// Takes a turn if one is free now.
    fn try_take(&self) -> io::Result<Option<Lock>> {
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
        // If there were more turns before, commands can still have those. They count, too.
        Ok(own.filter(|_| taken < max))
    }

    /// Waits for a turn. If none is free, `go_on` is called again and again until there is one, and
    /// says whether to wait any longer.
    pub fn take(&self, is_check: bool, mut go_on: impl FnMut() -> bool) -> io::Result<Taken> {
        let began = Instant::now();
        let gate = File::open(self.gate(is_check))?;
        let _gate = if try_lock(&gate)? {
            Lock(Some(gate))
        } else {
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
                if !go_on() {
                    return Ok(Taken::Stopped);
                }
                if began.elapsed() > PATIENCE {
                    return Ok(Taken::TooLong);
                }
                match receiver.recv_timeout(POLL) {
                    Ok(gate) => break gate?,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(error) => return Err(io::Error::other(error)),
                }
            }
        };
        let first = Instant::now();
        loop {
            if (is_check || first.elapsed() > YIELD || !is_locked(&self.gate(true))?)
                && let Some(turn) = self.try_take()?
            {
                return Ok(Taken::Turn(turn));
            }
            if !go_on() {
                return Ok(Taken::Stopped);
            }
            if began.elapsed() > PATIENCE {
                return Ok(Taken::TooLong);
            }
            thread::sleep(POLL);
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
    pub fn create(paths: &Paths, directory: &Path, config: &ProjectConfig) -> Result<Self> {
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

/// Whether a command of the run waits for its turn. They share the lock, so ask for all of it.
pub fn is_waiting(waiting: &Path) -> bool {
    File::open(waiting).is_ok_and(|file| match try_lock(&file) {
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
        match turns.take(is_check, || false).unwrap() {
            Taken::Turn(turn) => Some(turn),
            _ => None,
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
        let second = turns.take(false, || {
            change(2);
            true
        });
        assert!(matches!(second.unwrap(), Taken::Turn(_)));
        drop(first);
    }

    #[test]
    fn a_waiting_check_goes_first() {
        let (_temp, turns) = turns(1);
        let turn = now(&turns, false).unwrap();
        // While the check waits, somebody else gives the turn back and wants the next one.
        let mut turn = Some(turn);
        let taken = turns.take(true, || {
            drop(turn.take());
            assert!(now(&turns, false).is_none());
            true
        });
        assert!(matches!(taken.unwrap(), Taken::Turn(_)));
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
