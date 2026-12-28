//! Finding and stopping an agent together with everything it started.
//!
//! See `docs/decisions/0003-stopping-agents.md`: agents start commands in new sessions, so a
//! signal to a process group is not enough.

use crate::Result;
use choreographer_client::start;
use rustix::process::{Pid, Signal, kill_process};
use std::collections::HashSet;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// A process that cannot be confused with a later one that got the same ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Process {
    pub pid: i32,
    pub started: String,
}

struct Row {
    process: Process,
    parent: i32,
}

/// All processes that are alive.
fn table() -> Result<Vec<Row>> {
    let output = start::output(
        Command::new("ps")
            .args(["-axo", "pid=,ppid=,stat=,lstart="])
            .env("LC_ALL", "C"),
    )?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse)
        .collect())
}

fn parse(line: &str) -> Option<Row> {
    let mut fields = line.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let parent = fields.next()?.parse().ok()?;
    // A zombie has ended. It only waits for its parent to notice.
    if fields.next()?.starts_with('Z') {
        return None;
    }
    let started = fields.collect::<Vec<_>>().join(" ");
    Some(Row {
        process: Process { pid, started },
        parent,
    })
}

/// Identifies a process that is running now.
pub fn identify(pid: u32) -> Result<Option<Process>> {
    let rows = table()?.into_iter();
    let mut processes = rows.map(|row| row.process);
    Ok(processes.find(|process| process.pid as u32 == pid))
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
    let rows = table()?.into_iter().map(|row| row.process);
    Ok(rows.filter(|process| pids.contains(&process.pid)).collect())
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
    let running: HashSet<Process> = table()?.into_iter().map(|row| row.process).collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    fn shell(script: &str) -> (Child, Process) {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdout(Stdio::null());
        let child = start::spawn(&mut command).unwrap();
        let process = identify(child.id()).unwrap().unwrap();
        (child, process)
    }

    fn family(root: &Process, size: usize) -> Vec<Process> {
        let deadline = Instant::now() + Duration::from_secs(5);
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
        let (mut child, root) = shell(script);
        sleep(Duration::from_millis(300));
        let family = tree(&root).unwrap();
        assert!(family.len() >= 2, "{family:?}");
        let reaper = std::thread::spawn(move || child.wait());
        stop(&root, Duration::from_millis(200)).unwrap();
        reaper.join().unwrap().unwrap();
        assert_eq!(alive(&family).unwrap(), []);
    }

    #[test]
    fn leftovers_do_not_use_up_the_patience_for_the_agent() {
        // Perl can handle the signal even if the test itself was started with it ignored.
        let script =
            "(trap '' INT; sleep 30; true) & exec perl -e '$SIG{INT} = sub { exit }; sleep 30'";
        let (mut child, root) = shell(script);
        sleep(Duration::from_millis(300));
        let family = tree(&root).unwrap();
        let reaper = std::thread::spawn(move || child.wait());
        let started = Instant::now();
        stop(&root, Duration::from_secs(20)).unwrap();
        assert!(started.elapsed() < Duration::from_secs(10));
        reaper.join().unwrap().unwrap();
        assert_eq!(alive(&family).unwrap(), []);
    }

    #[test]
    fn a_process_with_a_reused_id_is_left_alone() {
        let (mut child, process) = shell("sleep 30");
        let earlier = Process {
            started: "Mon Jan 1 00:00:00 2001".into(),
            ..process.clone()
        };
        stop(&earlier, Duration::ZERO).unwrap();
        terminate(&[earlier]).unwrap();
        assert_eq!(family(&process, 1)[0], process);
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(tree(&process).unwrap(), []);
    }
}
