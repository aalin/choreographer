//! Finding and stopping an agent together with everything it started.
//!
//! See `docs/decisions/0003-stopping-agents.md`: agents start commands in new sessions, so a
//! signal to a process group is not enough.

use crate::Result;
use choreographer_client::start;
use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process, kill_process_group, test_kill_process};
use std::collections::{HashMap, HashSet};
use std::io;
use std::process::{Child, Command, ExitStatus};
use std::thread::sleep;
use std::time::{Duration, Instant};
use tracing::warn;

/// A process that cannot be confused with a later one that got the same ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Process {
    pub pid: i32,
    pub started: String,
}

pub(crate) struct Row {
    pub(crate) process: Process,
    pub(crate) parent: i32,
}

/// All processes that are alive.
pub(crate) fn table() -> Result<Vec<Row>> {
    list(&["-ax"])
}

/// Those of these processes that are alive. Most have usually ended, so this often needs no `ps`.
fn only(pids: impl IntoIterator<Item = i32>) -> Result<Vec<Row>> {
    let exists = |pid: &i32| {
        let found = Pid::from_raw(*pid).map(test_kill_process);
        found.is_some_and(|found| found != Err(Errno::SRCH))
    };
    let pids: HashSet<i32> = pids.into_iter().filter(exists).collect();
    let mut rows = match Vec::from_iter(&pids)[..] {
        [] => return Ok(Vec::new()),
        [pid] => list(&["-p", &pid.to_string()])?,
        // On macOS, `ps` needs much longer for two processes than for all of them.
        _ => table()?,
    };
    rows.retain(|row| pids.contains(&row.process.pid));
    Ok(rows)
}

fn list(which: &[&str]) -> Result<Vec<Row>> {
    Ok(rows(which, "")?.into_iter().map(|(row, _)| row).collect())
}

/// The processes, each with the text of one more `column`.
fn rows(which: &[&str], column: &str) -> Result<Vec<(Row, String)>> {
    let output = start::output(
        Command::new("ps")
            .args(which)
            .args(["-o", &format!("pid=,ppid=,stat=,lstart={column}")])
            .env("LC_ALL", "C"),
    )?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse)
        .collect())
}

/// A process with what it runs.
pub(crate) struct Program {
    pub(crate) row: Row,
    /// The file, often with its directory. It can contain spaces.
    pub(crate) name: String,
    /// The name as it was started, and the arguments. Empty if the process has just ended.
    pub(crate) line: String,
}

impl Program {
    pub(crate) fn pid(&self) -> i32 {
        self.row.process.pid
    }

    /// Whether the file has this name, in any directory.
    pub(crate) fn is(&self, name: &str) -> bool {
        // On Linux, a program can change its name there, as Node.js does.
        let started_as = self.line.split_whitespace().next();
        is_named(&self.name, name) || started_as.is_some_and(|path| is_named(path, name))
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = &str> {
        let after_name = self.line.strip_prefix(&self.name);
        let after_name = after_name.filter(|rest| rest.is_empty() || rest.starts_with(' '));
        let after_word = || self.line.split_once(' ').map_or("", |(_, rest)| rest);
        after_name.unwrap_or_else(after_word).split_whitespace()
    }
}

/// Whether a path ends with this file name.
pub(crate) fn is_named(path: &str, name: &str) -> bool {
    path.rsplit('/').next() == Some(name)
}

/// What all processes run. `ps` can only separate the name from the arguments in two calls, and a
/// process counts only with what belongs to the same start.
pub(crate) fn programs() -> Result<Vec<Program>> {
    let which = ["-axww"];
    let names = rows(&which, ",comm=")?;
    let lines = rows(&which, ",args=")?;
    let mut lines: HashMap<Process, String> = (lines.into_iter())
        .map(|(row, line)| (row.process, line))
        .collect();
    let programs = names.into_iter().map(|(row, name)| {
        let line = lines.remove(&row.process).unwrap_or_default();
        Program { row, name, line }
    });
    Ok(programs.collect())
}

/// A process, and what follows its start.
fn parse(line: &str) -> Option<(Row, String)> {
    let mut fields = line.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let parent = fields.next()?.parse().ok()?;
    // A zombie has ended. It only waits for its parent to notice.
    if fields.next()?.starts_with('Z') {
        return None;
    }
    // For example `Thu Dec 31 09:05:00 2026`.
    let started = fields.by_ref().take(5).collect::<Vec<_>>().join(" ");
    let rest = fields.collect::<Vec<_>>().join(" ");
    let process = Process { pid, started };
    Some((Row { process, parent }, rest))
}

/// Identifies a process that is running now.
pub fn identify(pid: u32) -> Result<Option<Process>> {
    let found = only([pid as i32])?.into_iter().next();
    Ok(found.map(|row| row.process))
}

/// The process and everything below it. Empty if it has ended.
pub fn tree(root: &Process) -> Result<Vec<Process>> {
    let rows = table()?;
    let mut found: Vec<Process> = Vec::new();
    if rows.iter().any(|row| row.process == *root) {
        found.push(root.clone());
    }
    let mut next = 0;
    while next < found.len() {
        let parent = found[next].pid;
        let children = rows.iter().filter(|row| row.parent == parent);
        found.extend(children.map(|row| row.process.clone()));
        next += 1;
    }
    Ok(found)
}

/// Names the run in the environment of everything that it starts.
pub const MARK: &str = choreographer_client::RUN_VARIABLE;

/// Processes with this mark, also if they detached from the agent. macOS hides the environment
/// of its own programs, so this adds to [`tree`] but cannot replace it.
pub fn marked(mark: &str) -> Result<Vec<Process>> {
    let output = start::output(Command::new("ps").args(["-axEww", "-o", "pid=,command="]))?;
    let mark = format!("{MARK}={mark}");
    let text = String::from_utf8_lossy(&output.stdout);
    let pids: HashSet<i32> = text
        .lines()
        .filter(|line| line.split(' ').any(|word| word == mark))
        .filter_map(|line| line.split_whitespace().next()?.parse().ok())
        .collect();
    Ok(only(pids)?.into_iter().map(|row| row.process).collect())
}

/// The command of a process, followed by its environment if the system shows it. Empty if the
/// process has ended.
pub(crate) fn environment(pid: i32) -> Result<String> {
    // Linux only knows this option without a dash.
    let show = if cfg!(target_os = "linux") {
        "eww"
    } else {
        "-Eww"
    };
    let pid = pid.to_string();
    let output = start::output(Command::new("ps").args([show, "-p", &pid, "-o", "command="]))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Gives the agent up to `grace` to end its turn, and then terminates everything it left.
pub fn stop(root: &Process, grace: Duration) -> Result<()> {
    let family = tree(root)?;
    if family.is_empty() {
        return Ok(());
    }
    signal(root, Signal::INT);
    wait_until_gone(std::slice::from_ref(root), grace)?;
    terminate(&family)
}

/// Ends all of these processes that are still alive.
pub fn terminate(processes: &[Process]) -> Result<()> {
    for (kind, patience) in [(Signal::TERM, 2), (Signal::KILL, 2)] {
        let alive = alive(processes)?;
        if alive.is_empty() {
            return Ok(());
        }
        alive.iter().for_each(|process| signal(process, kind));
        wait_until_gone(&alive, Duration::from_secs(patience))?;
    }
    Ok(())
}

fn alive(processes: &[Process]) -> Result<Vec<Process>> {
    let rows = only(processes.iter().map(|process| process.pid))?;
    let running: HashSet<Process> = rows.into_iter().map(|row| row.process).collect();
    let alive = processes.iter().filter(|process| running.contains(process));
    Ok(alive.cloned().collect())
}

fn wait_until_gone(processes: &[Process], patience: Duration) -> Result<()> {
    let deadline = Instant::now() + patience;
    while !alive(processes)?.is_empty() && Instant::now() < deadline {
        sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn signal(process: &Process, signal: Signal) {
    if let Some(pid) = Pid::from_raw(process.pid) {
        // The process may have ended in the meantime.
        let _ = kill_process(pid, signal);
    }
}

/// A program that was started as the leader of its own process group.
pub struct Started {
    pub child: Child,
    /// What was found of it and of what it started.
    pub family: HashSet<Process>,
    /// Its end was noticed. From then on, its number can belong to another process or group.
    is_reaped: bool,
}

impl Started {
    pub fn new(child: Child) -> Self {
        Self {
            child,
            family: HashSet::new(),
            is_reaped: false,
        }
    }

    pub fn has_ended(&mut self) -> io::Result<bool> {
        let status = self.child.try_wait();
        // After an error it is no child of ours any more.
        self.is_reaped = !matches!(status, Ok(None));
        Ok(status?.is_some())
    }

    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        // Also if it fails, for the same reason.
        self.is_reaped = true;
        self.child.wait()
    }

    /// Ends the program and everything it started, after supervising it has failed. Whatever
    /// goes wrong here is only logged, and the next step is tried anyway.
    pub fn clean_up(&mut self, mark: &str) {
        let pid = self.child.id();
        // Look first: what is in a group of its own can only be found through its parent or the
        // mark.
        if !self.is_reaped {
            match identify(pid).and_then(|root| root.as_ref().map_or(Ok(Vec::new()), tree)) {
                Ok(found) => self.family.extend(found),
                Err(error) => warn!(%error, pid, "could not find what an agent started"),
            }
        }
        match marked(mark) {
            Ok(found) => self.family.extend(found),
            Err(error) => warn!(%error, pid, "could not find what detached from an agent"),
        }
        // `ps` can also fail without an error. Then it does not even find this process.
        if !matches!(identify(std::process::id()), Ok(Some(_))) {
            warn!(
                pid,
                "`ps` does not work, so processes of an agent may go on"
            );
        }
        if !self.is_reaped {
            // This needs no `ps`.
            kill_group(&self.child);
            if let Err(error) = self.wait() {
                warn!(%error, pid, "could not wait for the end of an agent");
            }
        }
        // Without `ps` this signals nothing, because the numbers may have been reused.
        if let Err(error) = terminate(&Vec::from_iter(self.family.clone())) {
            warn!(%error, pid, "could not end what an agent started");
        }
    }
}

/// Kills everything in the group that this child leads. Only for a child that was not waited
/// for: until then, nothing else can get its number, even if it has ended.
fn kill_group(child: &Child) {
    let pid = Pid::from_child(child);
    // It fails if nothing in the group is alive.
    let _ = kill_process_group(pid, Signal::KILL);
    // The child may have moved to another group, and whoever waits for it needs its end.
    let _ = kill_process(pid, Signal::KILL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    /// Ends all processes of the group when the test is over, also when it fails or `ps` does.
    struct Group(Child);

    impl Drop for Group {
        fn drop(&mut self) {
            let group = Pid::from_child(&self.0);
            let _ = kill_process_group(group, Signal::KILL);
            let _ = self.0.wait();
        }
    }

    fn shell(script: &str) -> (Group, Process) {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdout(Stdio::null());
        let group = Group(start::spawn(command.process_group(0)).unwrap());
        let process = identify(group.0.id()).unwrap().unwrap();
        (group, process)
    }

    fn family(root: &Process, size: usize) -> Vec<Process> {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let family = tree(root).unwrap();
            if family.len() == size || Instant::now() > deadline {
                assert_eq!(family.len(), size, "{family:?}");
                return family;
            }
            sleep(Duration::from_millis(20));
        }
    }

    /// A program that inherits a pipe of another one keeps it open, and whoever reads that pipe
    /// waits for the wrong program. This looks at what is inherited, so it cannot hang itself.
    #[test]
    fn programs_that_start_together_do_not_inherit_each_others_pipes() {
        let open_files = || {
            let output = start::output(Command::new("ls").arg("/dev/fd")).unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        let expected = open_files();
        let done = AtomicBool::new(false);
        let unexpected = thread::scope(|scope| {
            // A program that is missing gets its pipes too, but fails so fast that others start
            // while the pipes are being created much more often than with a real program.
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    start::output(&mut Command::new("/missing")).unwrap_err();
                }
            });
            let look = || {
                (0..100)
                    .map(|_| open_files())
                    .find(|open| *open != expected)
            };
            let looking: Vec<_> = (0..4).map(|_| scope.spawn(look)).collect();
            let found: Vec<_> = looking.into_iter().map(|look| look.join()).collect();
            done.store(true, Ordering::Relaxed);
            found.into_iter().find_map(std::result::Result::unwrap)
        });
        assert_eq!(unexpected, None, "expected {expected:?}");
    }

    #[test]
    fn stopping_reaches_children_that_ignore_the_first_signal() {
        let script = "trap '' INT; (trap '' INT TERM; while :; do sleep 0.2; done) & wait";
        let (_group, root) = shell(script);
        // With the first `sleep`, the signals are ignored.
        let family = family(&root, 3);
        stop(&root, Duration::from_millis(200)).unwrap();
        assert_eq!(alive(&family).unwrap(), []);
    }

    #[test]
    fn leftovers_do_not_use_up_the_patience_for_the_agent() {
        // Perl can handle the signal even if the test itself was started with it ignored.
        // It starts its own `sleep` when it can.
        let script = "(trap '' INT; sleep 300; true) & exec perl -e \
                      '$SIG{INT} = sub { exit }; fork or exec \"sleep\", \"300\"; sleep 300'";
        let (_group, root) = shell(script);
        let family = family(&root, 4);
        let started = Instant::now();
        stop(&root, Duration::from_secs(120)).unwrap();
        assert!(started.elapsed() < Duration::from_secs(60));
        assert_eq!(alive(&family).unwrap(), []);
    }

    #[test]
    fn a_group_is_killed_without_looking_for_its_processes() {
        let (group, root) = shell("trap '' INT TERM; sleep 300 & wait");
        let family = family(&root, 2);
        kill_group(&group.0);
        wait_until_gone(&family, Duration::from_secs(60)).unwrap();
        assert_eq!(alive(&family).unwrap(), []);
    }

    #[test]
    fn programs_are_listed_with_their_names_and_arguments() {
        let (_group, process) = shell("sleep 300; true");
        let programs = programs().unwrap();
        let found = programs.iter().find(|one| one.row.process == process);
        let found = found.unwrap();
        assert!(found.is("sh"), "{} {}", found.name, found.line);
        let arguments: Vec<_> = found.arguments().collect();
        assert_eq!(arguments, ["-c", "sleep", "300;", "true"]);
        assert_eq!(found.row.parent, std::process::id() as i32);
    }

    #[test]
    fn a_process_with_a_reused_id_is_left_alone() {
        let (group, process) = shell("sleep 30");
        let earlier = Process {
            started: "Mon Jan 1 00:00:00 2001".into(),
            ..process.clone()
        };
        stop(&earlier, Duration::ZERO).unwrap();
        terminate(&[earlier]).unwrap();
        assert_eq!(family(&process, 1)[0], process);
        drop(group);
        assert_eq!(tree(&process).unwrap(), []);
    }
}
