//! Refuses decisions of the user that come from the shell of a connected agent: a session of
//! Claude Code or Codex that uses `choreographer mcp`.
//!
//! It must never refuse the user, so everything that is not clear is allowed. See "Decisions from
//! the shell of a connected agent" in `docs/architecture.md`.

use super::{Peer, name};
use crate::process::{self, Program};
use crate::server::{Server, State};
use crate::{Error, Result};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::ProposalId;
use choreographer_core::protocol::Command;
use std::path::Path;
use tracing::warn;

const OWN_PROGRAM: &str = "choreographer";

/// Something that only the user decides.
#[derive(Debug)]
struct Decision<'a> {
    /// Completes "only the user can".
    what: &'static str,
    /// The tool with which a connected agent can do something similar.
    tool: Option<&'static str>,
    about: About<'a>,
}

/// Leads to the project.
#[derive(Debug)]
enum About<'a> {
    Project(&'a Path),
    Work(AssignmentId),
    Proposal(ProposalId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Agent {
    Claude,
    Codex,
}

#[derive(Debug, PartialEq, Eq)]
enum Sender {
    /// It is below this agent, which uses `choreographer mcp`.
    Connected(Agent),
    /// It is below an agent that does not use `choreographer mcp` now, but may do so later.
    OtherAgent,
    User,
    /// It is not in the table.
    Unknown,
}

impl Server {
    /// Fails if a connected agent sends what only the user decides.
    pub(super) fn check_connected(&self, peer: &mut Peer, command: &Command) -> Result<()> {
        let Some(decision) = decision(command) else {
            return Ok(());
        };
        let Some(pid) = peer.pid.filter(|_| !peer.is_users) else {
            return Ok(());
        };
        // `ps` is slow, so the state is not locked here.
        let programs = match process::programs() {
            Ok(programs) => programs,
            Err(error) => {
                warn!(%error, pid, "could not find out who sent a decision, so it is allowed");
                return Ok(());
            }
        };
        match sender(pid, &programs) {
            Sender::Connected(agent) => {
                warn!(pid, ?agent, command = %name(command), "refused a decision");
                self.state().log_refusal(agent, &decision);
                Err(Error(refusal(&decision)))
            }
            Sender::User => {
                peer.is_users = true;
                Ok(())
            }
            Sender::OtherAgent => Ok(()),
            Sender::Unknown => {
                warn!(
                    pid,
                    "`ps` does not show who sent a decision, so it is allowed"
                );
                Ok(())
            }
        }
    }
}

impl State {
    /// Tells the user, if the project is known.
    fn log_refusal(&mut self, agent: Agent, decision: &Decision<'_>) {
        let project = match decision.about {
            About::Project(path) => self.locate(path).map(|project| project.id),
            About::Work(id) => self.store.assignment(id).map(|work| work.project),
            About::Proposal(id) => self.store.project_of_proposal(id),
        };
        let agent = match agent {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
        };
        let what = decision.what;
        let message =
            format!("Refused a command from the shell of a connected agent ({agent}): {what}");
        if let Err(error) = project.and_then(|project| self.log(project, &message)) {
            warn!(%error, "could not write a refusal into the log of its project");
        }
    }
}

fn refusal(decision: &Decision<'_>) -> String {
    let what = decision.what;
    let instead = decision.tool.map_or(String::new(), |tool| {
        format!(" As an agent, use the MCP tool {tool} instead.")
    });
    format!(
        "refused, because this comes from the shell of a connected agent, and only the user can \
         {what}.{instead} The user can do it in the TUI, in the web app or in a terminal that no \
         agent has started."
    )
}

/// Whose process it is, by what is above it. Its environment does not count: a terminal that an
/// agent has started once would give it to everything that the user starts there.
fn sender(pid: i32, programs: &[Program]) -> Sender {
    let above = above(pid, programs);
    let Some(own) = above.first() else {
        return Sender::Unknown;
    };
    // The user decides on their phone, also if they let an agent start the server for it.
    if own.is(OWN_PROGRAM) && own.arguments().next() == Some("web") {
        return Sender::User;
    }
    let mut agents = above
        .iter()
        .filter_map(|program| Some((*program, agent(program)?)));
    let Some(first) = agents.next() else {
        return Sender::User;
    };
    let connected: Vec<&Program> = (programs.iter().filter(|program| is_server(program)))
        .filter_map(|server| {
            let mut above = self::above(server.pid(), programs).into_iter();
            // Only the nearest one, because an agent can start another one that uses it.
            above.find(|program| agent(program).is_some())
        })
        .collect();
    let mut found = std::iter::once(first).chain(agents);
    let found = found.find(|(program, _)| connected.iter().any(|one| one.pid() == program.pid()));
    found.map_or(Sender::OtherAgent, |(_, agent)| Sender::Connected(agent))
}

/// The process itself, and then everything above it.
fn above(pid: i32, programs: &[Program]) -> Vec<&Program> {
    let find = |pid| programs.iter().find(|program| program.pid() == pid);
    let next = |program: &&Program| find(program.row.parent);
    // The limit is only for a table that was read while it changed and leads in a circle.
    std::iter::successors(find(pid), next)
        .take(programs.len())
        .collect()
}

/// Whether this is `choreographer mcp`, but not the one that the daemon gives to its own agents.
fn is_server(program: &Program) -> bool {
    let mut arguments = program.arguments();
    program.is(OWN_PROGRAM)
        && arguments.next() == Some("mcp")
        && matches!(arguments.next(), None | Some("user"))
}

/// The names are exact: the desktop app `Claude` also has terminals of the user.
fn agent(program: &Program) -> Option<Agent> {
    let mut arguments = program.arguments();
    let script = (program.is("node") || program.is("bun"))
        .then(|| arguments.find(|argument| !argument.starts_with('-')))
        .flatten();
    let is =
        |name| program.is(name) || script.is_some_and(|script| process::is_named(script, name));
    if is("claude") || script.is_some_and(|script| script.contains("/@anthropic-ai/claude-code/")) {
        return Some(Agent::Claude);
    }
    // An app or an editor also starts the app server, and may run terminals of the user in it. If
    // Codex in a terminal has started it, that one is above it and counts.
    (is("codex") && !arguments.any(|argument| argument == "app-server")).then_some(Agent::Codex)
}

/// What the user decides with this command. Nothing if every sender may use it: it only reads,
/// pauses, stops or resumes work, takes rights away, or comes from the tools of an agent. Retrying
/// and cancelling work are decisions, although the tools `retry_work` and `cancel_work` may use
/// them with a permission.
fn decision(command: &Command) -> Option<Decision<'_>> {
    use About::{Project, Proposal, Work};
    let (what, tool, about) = match command {
        Command::Trust { path, .. } => ("trust commands", None, Project(path)),
        Command::ConfirmPermission { path, .. } => ("confirm permissions", None, Project(path)),
        Command::SeePermissions { path, .. } => {
            ("dismiss the hint about permissions", None, Project(path))
        }
        Command::Answer { assignment, .. } => {
            let what = "answer questions without a permission";
            (what, Some("answer_question"), Work(*assignment))
        }
        Command::AnswerPlanner { path, .. } | Command::AnswerIdea { path, .. } => {
            let what = "answer questions without a permission";
            (what, Some("answer_question"), Project(path))
        }
        Command::DismissQuestion { path, .. } | Command::DismissIdeaQuestion { path, .. } => {
            ("dismiss questions", None, Project(path))
        }
        Command::ApproveApproach { assignment, .. }
        | Command::CommentApproach { assignment, .. } => {
            let what = "decide about approaches without a permission";
            (what, Some("decide_approach"), Work(*assignment))
        }
        Command::Retry { assignment } => {
            let what = "retry work without a permission";
            (what, Some("retry_work"), Work(*assignment))
        }
        Command::Cancel { assignment } => {
            let what = "cancel work without a permission";
            (what, Some("cancel_work"), Work(*assignment))
        }
        Command::Approve { assignment, .. } => {
            let what = "approve finished work without a permission";
            (what, Some("decide_work"), Work(*assignment))
        }
        Command::RequestChanges { assignment, .. } => {
            let what = "send finished work back without a permission";
            (what, Some("decide_work"), Work(*assignment))
        }
        Command::RejectWork { assignment, .. } => ("reject finished work", None, Work(*assignment)),
        Command::MessageWorker { assignment, .. } => {
            let what = "write to workers without a permission";
            (what, Some("message_worker"), Work(*assignment))
        }
        Command::Promote { path, .. } => ("bring work into the main branch", None, Project(path)),
        Command::Accept { proposal, .. } => {
            ("accept changes of the plan", None, Proposal(*proposal))
        }
        Command::Reject { proposal, .. } => {
            ("reject changes of the plan", None, Proposal(*proposal))
        }
        Command::HandOver { proposal, .. } => {
            let what = "leave decisions to the architect";
            (what, None, Proposal(*proposal))
        }
        Command::HandOverQuestion { path, .. } => {
            ("leave decisions to the architect", None, Project(path))
        }
        Command::AddTask { path, .. } => {
            let what = "add tasks without a proposal";
            (what, Some("change_plan"), Project(path))
        }
        Command::MoveTask { path, .. }
        | Command::HoldTask { path, .. }
        | Command::ReleaseTask { path, .. }
        | Command::ChooseModel { path, .. }
        | Command::SetApproachFirst { path, .. }
        | Command::UngroupTasks { path, .. }
        | Command::ChangeImages { path, .. } => {
            let what = "change tasks in their own name";
            (what, Some("change_plan"), Project(path))
        }
        Command::Tell { path, .. } | Command::AskForInstructions { path } => {
            let what = "write to the planner in their own name";
            (what, Some("tell_planner"), Project(path))
        }
        Command::TellIdea { path, .. } => {
            let what = "write in ideas without a permission";
            (what, Some("tell_idea"), Project(path))
        }
        Command::StartIdea { path, .. }
        | Command::CloseIdea { path, .. }
        | Command::PlanIdea { path, .. }
        | Command::ReopenIdea { path, .. } => ("discuss and plan ideas", None, Project(path)),
        Command::StopArchitect { path, .. } => ("stop the architect", None, Project(path)),
        Command::DismissInstructions { path } => {
            ("dismiss the hint about instructions", None, Project(path))
        }
        Command::MarkSettledRead { path, .. } => ("mark decisions as read", None, Project(path)),
        Command::Open { .. }
        | Command::Status { .. }
        | Command::Pause { .. }
        | Command::Resume { .. }
        | Command::Stop { .. }
        | Command::RevokePermission { .. }
        | Command::Move { .. }
        | Command::PauseWork { .. }
        | Command::ResumeWork { .. }
        | Command::ReadReview { .. }
        | Command::ReadSince { .. }
        | Command::ReadVersions { .. }
        | Command::LookAt { .. }
        | Command::Activity { .. }
        | Command::StartFresh { .. }
        | Command::TryNow { .. }
        | Command::ReadIdea { .. }
        | Command::ReadPlan { .. }
        | Command::ReadStanding { .. }
        | Command::ReadUsage { .. }
        | Command::ReadContext { .. }
        | Command::ListFiles { .. }
        | Command::ReadFile { .. }
        | Command::ListSeen { .. }
        | Command::ListSettled { .. }
        | Command::Search { .. }
        | Command::ReadFound { .. }
        | Command::Agent { .. }
        | Command::Connected { .. }
        | Command::Shutdown => return None,
    };
    Some(Decision { what, tool, about })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::{Process, Row};
    use crate::server::tests::state;

    fn program(pid: i32, parent: i32, name: &str, arguments: &str) -> Program {
        let started = format!("start of {pid}");
        let process = Process { pid, started };
        Program {
            row: Row { process, parent },
            name: name.into(),
            line: format!("{name} {arguments}"),
        }
    }

    /// Terminal 10 has Claude with a server behind wrappers and a shell. Terminal 20 has a server
    /// that was started by hand, and the TUI. Terminal 30 has Codex, whose server and shell are
    /// below its app server.
    fn programs() -> Vec<Program> {
        vec![
            program(1, 0, "/sbin/launchd", ""),
            program(10, 1, "-zsh", ""),
            program(11, 10, "claude", "--continue"),
            program(12, 11, "node", "/usr/bin/npx choreographer mcp"),
            program(13, 12, "sh", "-c choreographer mcp"),
            program(14, 13, "/opt/my tools/choreographer", "mcp"),
            program(15, 11, "/bin/zsh", "-c choreographer trust"),
            program(16, 15, "choreographer", "trust"),
            program(17, 15, "choreographer", "web --tailscale"),
            program(20, 1, "-zsh", ""),
            program(21, 20, "choreographer", "mcp"),
            program(22, 20, "choreographer", ""),
            program(30, 1, "-zsh", ""),
            program(31, 30, "/opt/bin/codex", ""),
            program(32, 31, "/opt/daemon/bin/codex", "app-server"),
            program(33, 32, "choreographer", "mcp"),
            program(34, 32, "choreographer", "trust"),
        ]
    }

    #[test]
    fn only_what_is_below_an_agent_with_our_server_is_recognized() {
        let programs = programs();
        assert_eq!(sender(16, &programs), Sender::Connected(Agent::Claude));
        assert_eq!(sender(34, &programs), Sender::Connected(Agent::Codex));
        assert_eq!(sender(22, &programs), Sender::User);

        let script = program(11, 10, "node", "--no-warnings /opt/bin/claude");
        assert_eq!(agent(&script), Some(Agent::Claude));
    }

    #[test]
    fn what_is_not_clear_is_allowed() {
        let sender_after = |pid, change: &dyn Fn(&mut Vec<Program>)| {
            let mut programs = programs();
            change(&mut programs);
            sender(pid, &programs)
        };
        // The user looks at the page that an agent has started.
        assert_eq!(sender(17, &programs()), Sender::User);
        // It has ended.
        assert_eq!(sender(99, &programs()), Sender::Unknown);
        // The agent has ended, and its number belongs to something else.
        let found = sender_after(16, &|programs| programs[2] = program(11, 10, "vim", ""));
        assert_eq!(found, Sender::User);
        // Its server has ended, or belongs to an agent of the daemon.
        let found = sender_after(16, &|programs| programs.retain(|one| one.pid() != 14));
        assert_eq!(found, Sender::OtherAgent);
        let found = sender_after(16, &|programs| {
            programs[5] = program(14, 13, "choreographer", "mcp worker");
        });
        assert_eq!(found, Sender::OtherAgent);
        // An editor with an agent of its own and a terminal.
        let found = sender_after(22, &|programs| {
            programs.push(program(40, 1, "/Applications/Editor.app/Editor", ""));
            programs.push(program(41, 40, "choreographer", "mcp"));
            programs[9] = program(20, 40, "-zsh", "");
        });
        assert_eq!(found, Sender::User);
        // An app server of an editor.
        let found = sender_after(34, &|programs| {
            programs[14] = program(32, 1, "codex", "app-server");
        });
        assert_eq!(found, Sender::User);
    }

    #[test]
    fn a_refused_decision_is_in_the_log_of_its_project() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let path = temp.path().to_owned();
        let trust = Command::Trust {
            path: path.clone(),
            commands: vec!["secret".into()],
        };
        let trust = decision(&trust).unwrap();
        state.log_refusal(Agent::Codex, &trust);

        let history = state.store.history(project, 10).unwrap();
        let expected =
            "Refused a command from the shell of a connected agent (Codex): trust commands";
        assert_eq!(history.last().unwrap().message, expected);
        assert!(refusal(&trust).contains("only the user can trust commands."));

        let reading = Command::Status { path: Some(path) };
        assert!(decision(&reading).is_none());

        // Retrying and cancelling need a permission of the user, but resuming paused work does not.
        let assignment = AssignmentId(5);
        let retry = Command::Retry { assignment };
        let retry_decision = decision(&retry).unwrap();
        assert_eq!(retry_decision.what, "retry work without a permission");
        assert_eq!(retry_decision.tool, Some("retry_work"));
        let cancel = Command::Cancel { assignment };
        let cancel_decision = decision(&cancel).unwrap();
        assert_eq!(cancel_decision.what, "cancel work without a permission");
        assert_eq!(cancel_decision.tool, Some("cancel_work"));
        assert!(decision(&Command::ResumeWork { assignment }).is_none());
    }
}
