//! Which process sends a command, and whether it may.
//!
//! An agent that has left its sandbox can connect like the TUI does. What belongs to a run may
//! only use the tools of that run. This does not stop an agent that hides where it comes from, see
//! "Commands of agents" in `docs/architecture.md`. `connected.rs` is about the user's own agents.

mod connected;

use crate::process::{self, MARK, Process, Row};
use crate::server::Server;
use crate::store::RunId;
use crate::supervise::mark;
use crate::{Error, Result};
use choreographer_client::Paths;
use choreographer_core::protocol::Command;
use std::os::unix::net::UnixStream;
use tracing::warn;

/// The other side of a connection.
pub(crate) struct Peer {
    pid: Option<i32>,
    /// What was found out about it, so that this happens only once.
    origin: Option<Origin>,
    /// No agent program is above it, so it is not asked about connected agents again.
    is_users: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Something that a run of this daemon has started.
    Run(RunId),
    /// No run is known for it, so it is probably the user's.
    Other,
    /// The system does not say which process it is, or the process has ended.
    Unknown,
}

/// What has to be known about a run that has not ended.
struct Running {
    run: RunId,
    token: String,
    process: Option<Process>,
}

impl Peer {
    /// Call it as soon as the connection exists, because the process can end at any time.
    pub(crate) fn of(stream: &UnixStream) -> Self {
        let pid = match pid(stream) {
            Ok(pid) => Some(pid).filter(|pid| *pid > 0),
            Err(error) => {
                warn!(%error, "could not find out which process has connected");
                None
            }
        };
        Self {
            pid,
            origin: None,
            is_users: false,
        }
    }
}

#[cfg(target_vendor = "apple")]
fn pid(stream: &UnixStream) -> nix::Result<i32> {
    nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::LocalPeerPid)
}

#[cfg(target_os = "linux")]
fn pid(stream: &UnixStream) -> nix::Result<i32> {
    let credentials =
        nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)?;
    Ok(credentials.pid())
}

impl Server {
    /// Fails if the command must not be carried out, with the text for the other side.
    pub(crate) fn check_sender(&self, peer: &mut Peer, command: &Command) -> Result<()> {
        // Copied, because `ps` is slow and must not hold up everything else.
        let running: Vec<Running> = (self.state().runs.values())
            .map(|active| Running {
                run: active.run,
                token: active.token.clone(),
                process: active.process.clone(),
            })
            .collect();
        if peer.origin.is_none() && !running.is_empty() {
            peer.origin = look(peer.pid, &running, &self.paths);
        }
        // Without an answer nothing runs, or `ps` does not work. The user must always be able to
        // stop agents.
        let origin = peer.origin.unwrap_or(Origin::Other);
        if is_allowed(origin, &running, command) {
            return self.check_connected(peer, command);
        }
        let (run, message) = match origin {
            Origin::Run(run) => (Some(run.0), "agents can only use the tools of their role"),
            _ => (
                None,
                "refused while agents run, because the program that sent this is not known",
            ),
        };
        warn!(pid = peer.pid, run, command = %name(command), "refused a command");
        Err(Error(message.into()))
    }
}

/// Asks the system about the process. Nothing if that does not work.
fn look(pid: Option<i32>, running: &[Running], paths: &Paths) -> Option<Origin> {
    let Some(pid) = pid else {
        return Some(Origin::Unknown);
    };
    // The environment comes first: if the process is in the table after that, it was alive.
    let found = process::environment(pid).and_then(|text| Ok((text, process::table()?)));
    let (environment, rows) = match found {
        Ok(found) => found,
        Err(error) => {
            warn!(%error, pid, "could not find out who sent a command, so it is allowed");
            return None;
        }
    };
    // `ps` can also fail without an error. Then it does not even find this process.
    let is_listed = |pid| rows.iter().any(|row| row.process.pid == pid);
    if !is_listed(std::process::id() as i32) {
        warn!(
            pid,
            "`ps` does not work, so a command is allowed without knowing who sent it"
        );
        return None;
    }
    let origin = origin(pid, &rows, &environment, running, paths);
    if origin == Origin::Other && environment.trim().is_empty() {
        warn!(
            pid,
            "`ps` does not show the environment of a process, so its command is allowed"
        );
        return None;
    }
    Some(origin)
}

/// Whose process it is. `environment` has its variables, separated by spaces.
fn origin(pid: i32, rows: &[Row], environment: &str, running: &[Running], paths: &Paths) -> Origin {
    let find = |pid| rows.iter().find(|row| row.process.pid == pid);
    let mut next = find(pid);
    if next.is_none() {
        return Origin::Unknown;
    }
    // The limit is only for a table that was read while it changed and leads in a circle.
    for _ in rows {
        let Some(row) = next else { break };
        let is_root = |running: &&Running| running.process.as_ref() == Some(&row.process);
        if let Some(found) = running.iter().find(is_root) {
            return Origin::Run(found.run);
        }
        next = find(row.parent);
    }
    marked_run(environment, paths).map_or(Origin::Other, Origin::Run)
}

/// The run of this daemon whose mark is in the environment, also if the run has ended.
fn marked_run(environment: &str, paths: &Paths) -> Option<RunId> {
    environment.split_whitespace().find_map(|word| {
        let found = word.strip_prefix(MARK)?.strip_prefix('=')?;
        let run = RunId(found.rsplit('/').next()?.parse().ok()?);
        // Daemons with another home have runs with the same numbers.
        (mark(paths, run) == found).then_some(run)
    })
}

fn is_allowed(origin: Origin, running: &[Running], command: &Command) -> bool {
    match (origin, command) {
        (Origin::Other, _) | (Origin::Unknown, Command::Agent { .. }) => true,
        (Origin::Unknown, _) => running.is_empty(),
        (Origin::Run(run), Command::Agent { token, .. }) => {
            // A token of no run gets its own answer later: that the run has ended.
            let owner = running.iter().find(|running| running.token == *token);
            owner.is_none_or(|owner| owner.run == run)
        }
        (Origin::Run(_), _) => false,
    }
}

/// Only the name, because the contents can have a token.
fn name(command: &Command) -> String {
    let text = format!("{command:?}");
    text.chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::permission::Permission;
    use choreographer_core::protocol::{AgentCall, PlanCall};

    fn process(pid: i32) -> Process {
        let started = format!("start of {pid}");
        Process { pid, started }
    }

    fn row(pid: i32, parent: i32) -> Row {
        let process = process(pid);
        Row { process, parent }
    }

    /// Run 7 with process 70, and run 8, whose process is not known yet.
    fn running() -> [Running; 2] {
        [(7, Some(process(70))), (8, None)].map(|(run, process)| Running {
            run: RunId(run),
            token: format!("token {run}"),
            process,
        })
    }

    #[test]
    fn a_process_belongs_to_a_run_through_its_ancestors_or_its_mark() {
        let home = tempfile::tempdir().unwrap();
        let paths = |name| Paths::in_directory(home.path().join(name)).unwrap();
        let (own, other) = (paths("own"), paths("other"));
        let environment =
            |paths, run| format!("program A=1 {MARK}={} B=2", mark(paths, RunId(run)));
        // 70 is the agent, 72 is below it, and 80 has nothing to do with it.
        let rows = [row(1, 0), row(70, 1), row(71, 70), row(72, 71), row(80, 1)];
        let whose = |pid, environment: &str| origin(pid, &rows, environment, &running(), &own);

        assert_eq!(whose(70, "program"), Origin::Run(RunId(7)));
        assert_eq!(whose(72, "program"), Origin::Run(RunId(7)));
        assert_eq!(whose(80, "program"), Origin::Other);
        assert_eq!(whose(99, "program"), Origin::Unknown);
        // It has detached.
        assert_eq!(whose(80, &environment(&own, 8)), Origin::Run(RunId(8)));
        assert_eq!(whose(80, &environment(&other, 8)), Origin::Other);
        // Who the ancestors are cannot be changed, so they count more than the mark.
        assert_eq!(whose(72, &environment(&own, 8)), Origin::Run(RunId(7)));

        let mut reused = [row(1, 0), row(70, 1), row(71, 70)];
        reused[1].process.started = "later".into();
        let found = origin(71, &reused, "program", &running(), &own);
        assert_eq!(found, Origin::Other);
    }

    #[test]
    fn a_process_of_a_run_may_only_use_its_own_tools() {
        let call = |token: &str| Command::Agent {
            token: token.into(),
            call: AgentCall::Plan(PlanCall::ReadHistory {
                since: None,
                before: None,
                task: None,
            }),
        };
        let own = Origin::Run(RunId(7));
        let status = Command::Status { path: None };
        let allowed = |origin, command: &Command| is_allowed(origin, &running(), command);

        assert!(allowed(own, &call("token 7")));
        assert!(!allowed(own, &call("token 8")));
        assert!(!allowed(own, &status));
        assert!(!allowed(own, &Command::Shutdown));
        // Also with a connection from the time of its run.
        assert!(!is_allowed(own, &[], &status));

        assert!(allowed(Origin::Other, &call("token 8")));
        assert!(allowed(Origin::Other, &status));

        let confirm = Command::ConfirmPermission {
            path: "/work/demo".into(),
            permission: Permission::MessageWorkers,
        };
        assert!(!allowed(Origin::Run(RunId(7)), &confirm));

        assert!(allowed(Origin::Unknown, &call("token 7")));
        assert!(!allowed(Origin::Unknown, &status));
        assert!(is_allowed(Origin::Unknown, &[], &status));

        assert_eq!(name(&call("secret")), "Agent");
    }
}
