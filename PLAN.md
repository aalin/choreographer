# Choreographer

Choreographer runs coding agents in parallel on one project. You describe what you want to a planner. The planner maintains a graph of tasks. Workers carry out the tasks in separate git worktrees. Finished work is reviewed and then merged into an integration branch.

You run `choreographer` in a project directory and get a TUI. A background daemon owns the agents, so closing the TUI does not kill running work.

## Terms

- **Project**: a git repository, identified by its canonical directory path.
- **Planner**: an agent that maintains the graph and writes task specifications. It does not edit code.
- **Worker**: an agent that does coding or research.
- **Reviewer**: an agent that reviews a worker's changes.
- **Task**: a node in the graph. It belongs to a milestone and can depend on other tasks.
- **Assignment**: one or more related tasks given to one worker, with one worktree and one branch.
- **Run**: one attempt by an agent process to carry out an assignment, a review or a planner turn.
- **Client**: a connected TUI or GUI.

## Decisions

### Product behaviour

- Approved work merges into `choreographer/integration`. New assignments start from that branch. You promote it to main yourself.
- You approve the first plan and any change to scope or milestones. The planner applies smaller changes itself, and they are recorded in the history.
- Workers run with guarded autonomy: Claude in `auto` permission mode, Codex in its `workspace-write` sandbox. A blocked action becomes a question to you.
- The TUI gets a simple graph and diff view first. The gpui app comes later.
- Without a client, no new run starts. The current runs finish, their results are saved, and everything else waits.

### Architecture

- **One daemon per user, not per project.** Global limits and fairness between projects need one scheduler.
- **One SQLite database**, in WAL mode, written only by the daemon. Clients talk to the daemon over a Unix socket and never open the database.
- **The daemon schedules; the planner advises.** Whether a task is ready, and whether a slot is free, is decided by plain code. The planner decides dependencies, specifications and which tasks belong together.
- **The daemon wakes the planner when a decision is needed**: work was merged, a task will soon be ready without a specification, or a worker asked something. The planner writes specifications, groups tasks, holds a task back or changes the plan. The daemon then starts workers as slots become free. A task with an up-to-date specification starts without a planner turn.
- **Worktrees are reusable slots.** A project has at most `max_workers` worktrees, and workers switch branches in them. Finished work is a commit on a branch, so it needs no worktree while it waits for review. Disk use depends on the number of workers, not tasks.
- **Agents report through MCP tools.** `choreographer mcp` is a small stdio server that forwards calls to the daemon with a per-run token. The daemon validates every call. We do not parse prose output.
- **The same MCP server is open to your own agents.** Outside a run, `choreographer mcp` offers tools to read and control projects, so you can ask Claude about a plan or have it make changes. These calls follow the same graph and approval rules as the planner.
- **A question ends the turn.** The worker calls a tool and stops. The answer resumes the same agent session. No process sits waiting, the slot is freed, and questions survive a restart.
- **The daemon makes the commits.** Workers edit files and submit a summary. This gives consistent commits and does not depend on how each agent is configured.
- **We call the `git` binary**, not a git library, so user configuration and merge drivers work.

### Lessons from Orquestra

| What happened | What we do now |
|---|---|
| Each replan created new task rows, and later commits had to match tasks by key | A task has one permanent ID. Plan changes are revisions of the same graph |
| "Completed" and "merged" were mixed up when unblocking tasks | A dependency is satisfied only when it is merged, accepted (research) or needed no change |
| Automatic starts were replaced with manual starts, and `Scheduler#tick_project` ended up starting nothing | The scheduler is a pure function with tests, before it controls real agents |
| A restart marked interrupted runs as failed | Interrupted runs resume their agent session |
| Worker output was grouped by matching text markers | We use the CLIs' JSON event streams |
| All workers shared one symlinked `node_modules` | Each worktree gets its own copy-on-write clone |
| There were no automated tests | A scripted fake agent is built before the first real worker |

## Milestone 0: Foundation and risky unknowns

Goal: a compiling workspace, and answers to the questions that could change the design.

- [x] Set up the repository
  - [x] Add a `.gitignore`
  - [x] Create the Cargo workspace
    - [x] `choreographer-core`: domain types, graph rules, scheduler and client protocol, with no I/O
    - [x] `choreographer-daemon`: storage, processes, git and agent adapters
    - [x] `choreographer-client`: connecting to the daemon, shared by the TUI, the commands and the GUI
    - [x] `choreographer-tui`: the ratatui client
    - [x] `choreographer`: the binary, with `clap` subcommands
  - [x] Add formatting, clippy and test commands (`bin/check`), and run them in CI
- [x] Keep builds fast and small
  - [x] Set `debug = "line-tables-only"` for our crates and `debug = false` for dependencies in the dev profile
  - [x] Leave the future GUI crate out of `default-members`, so normal builds never compile gpui
  - [x] Record clean build time, incremental build time and `target` size as a baseline
- [x] Spike: control Claude Code from a Rust process
  - [x] Start with `-p`, stream-json input and output, and our own `--session-id`
  - [x] Call a tool on our MCP server through `--mcp-config`
  - [x] End the turn, then continue with `--resume`
  - [x] Interrupt with SIGINT and with SIGTERM, and check that both can be resumed
  - [x] Confirm that `auto` mode works without a human, and how a denied action is reported
  - [x] Confirm that the normal login works. `--bare` ignores it, so we must not use `--bare`
- [x] Spike: the same loop with Codex
  - [x] Test `codex exec --json` and `codex exec resume`
  - [x] Check MCP configuration for a single run
  - [x] Check whether the sandbox can edit files, run tests and commit in a worktree
  - [x] Decide between `codex exec` and `codex app-server`, which has interrupt and steering but is labelled experimental
- [x] Spike: share dependencies between worktrees, measured on a real Rust project
  - [x] Clone Cargo's `target` with APFS copy-on-write
  - [x] Clone `node_modules` in the same way
  - [x] Measure clone time, extra disk use, and how much Cargo rebuilds in the new path
  - [x] Switch branches in a reused worktree and measure rebuild time and disk growth
  - [x] Compare with one shared Cargo build directory, including two builds at once
  - [x] Measure the effect of reduced debug info and of turning off incremental compilation
- [x] Write the findings in `docs/decisions/` and correct this plan where needed

**Done when:** a small Rust program can start, question, interrupt and resume a Claude session, and we know how dependencies will be shared.

## Milestone 1: Daemon, storage and TUI shell

Goal: `choreographer` opens a TUI connected to a daemon that behaves correctly when things start, stop or crash.

- [x] Daemon lifecycle
  - [x] Start the daemon from the first client, detached from the terminal
  - [x] Use a file lock so that only one daemon runs
  - [x] Put the socket at a short path with user-only permissions, and clean up a stale one
  - [x] Exchange protocol versions on connect, and offer a restart when they differ
  - [x] Write structured logs with project IDs
- [x] Storage
  - [x] Add migrations and foreign keys
  - [x] Create tables for projects and events. Later milestones add their own tables
- [x] Project handling
  - [x] Resolve the project to the repository root and canonical path
  - [x] Give a clear error for a directory without git or without commits
  - [x] Let a moved project be linked to its existing data
- [x] Project states
  - [x] Active: a client is connected and new runs may start
  - [x] Draining: the last client left, and current runs are finishing
  - [x] Paused: chosen by you, and it stays until you resume
  - [x] Stopped: every process for the project is terminated and its work is kept
- [x] Commands
  - [x] `choreographer` opens the TUI
  - [x] `choreographer status`, `pause`, `resume` and `stop` work without the TUI
  - [x] `choreographer daemon stop` stops everything in all projects
- [x] Configuration
  - [x] Read project settings from `choreographer.toml` and global settings from `~/.config/choreographer/config.toml`
  - [x] Support `max_workers` in both files
  - [x] Always read project settings from your checkout, never from a worker's worktree
  - [x] Ask for trust before running commands from a new or changed `choreographer.toml`
- [x] TUI shell
  - [x] Show project state, connection state and an event list
  - [x] Offer two ways to leave: detach, or stop the project
  - [x] Reconnect after a daemon restart

**Done when:** automated tests cover two clients, a lost client, a killed daemon, a stale socket and a full project stop.

## Milestone 2: One worker, start to finish

Goal: a task that you write by hand becomes a commit on its own branch.

- [x] Agent adapter
  - [x] Keep everything that is specific to Claude in one module. Codex shapes the shared interface in Milestone 7
  - [x] Build a fake agent that plays scripted messages, questions, failures and hangs
  - [x] Build the Claude adapter from the spike
  - [x] Convert agent output to common events: message, tool use, and the end of a turn with cost, error and denied actions
- [x] Processes
  - [x] Put each run in its own process group, and also track its descendants, because agents start commands in separate sessions
  - [x] Save the run and its session ID before starting the process
  - [x] Interrupt first, then terminate after a grace period
  - [x] Prevent workers from pushing, without relying on command patterns
  - [x] Store raw agent output in files, with references in the database
  - [x] Add assignment and run IDs to the logs
  - [x] Detect runs with no activity, and enforce optional time and cost limits
  - [x] Find processes that detached from an agent by a mark in their environment. macOS hides it for its own programs
- [x] Worktrees
  - [x] Create `choreographer/integration` from the default branch
  - [x] Keep a pool of worktree slots outside the project directory, at most one per worker
  - [x] Create a branch `choreographer/work/<id>` for each assignment and check it out in a free slot
  - [x] Prepare a slot from `choreographer.toml`: files to copy, directories to clone, environment variables and setup commands
  - [x] Clone directories before checking out files, because Cargo otherwise runs outdated builds
  - [x] Save all work as a commit before a slot is freed, including work from interrupted runs
  - [x] Clean a slot between assignments, but keep its dependencies and build output
  - [x] Clear a slot's build output when it exceeds a size limit
  - [x] Start no worker when free disk space is below a limit
- [x] Worker tools
  - [x] `submit_work` with a summary and a result: changed, no change needed, or research report
  - [x] `ask_question` with the question and possible answers
  - [x] Treat a run that ends without either tool as incomplete, and ask it to finish once
- [x] Recovery
  - [x] At daemon start, find leftover processes by process ID and start time, and stop them
  - [x] Mark their runs interrupted and resume the sessions when the project is active
  - [x] Stop retrying after a set number of attempts and ask you
- [x] TUI
  - [x] Create a task by hand
  - [x] Follow a worker's activity live
  - [x] Answer a question, cancel a run and retry a run

**Done when:** a real Claude worker completes a small task, and it still completes when the daemon is killed halfway.

Proposed settings, to be adjusted after the dependency spike:

```toml
max_workers = 3

[workspace]
copy = [".env"]
clone = ["node_modules", "target"]
setup = ["npm install"]

[checks]
commands = ["npm test"]
```

## Milestone 3: Task graph and planner

Goal: you talk to the planner and get a graph that you can inspect and approve.

- [x] Graph rules in `choreographer-core`
  - [x] Reject cycles, unknown dependencies and empty tasks
  - [x] Compute readiness from dependencies instead of storing it
  - [x] Lock tasks that have been assigned. The planner can cancel the run or add a follow-up task, but not rewrite them
- [x] Graph history
  - [x] Apply each change as one revision in one transaction
  - [x] Store the author, the reason and the run that caused it
  - [x] Reject a change that is based on an old revision
  - [x] Soft-delete removed tasks, and show the graph at any earlier revision
- [x] Planner session
  - [x] Give it read access to the code and no edit tools
  - [x] Keep one planner session per project, with at most one turn at a time
  - [x] Rebuild its context from the database if the session is lost
  - [x] Wake it when work ended, when a task will soon be ready without a specification, and when a proposal was decided
  - [x] Tell it what changed, which tasks are unblocked and how many slots are free
  - [x] Combine events that arrive while it is busy into one turn
  - [x] Add tools to read the graph and to change it. The planner asks you in the conversation
- [x] Approval rules, decided by the daemon and not by the planner
  - [x] Needs approval: the first plan, new or removed tasks, and milestone changes
  - [x] Applied directly: specifications, dependencies, and splitting a task without changing its scope
- [x] Specifications
  - [x] Include the goal, context, relevant files, acceptance criteria, checks and what is out of scope
  - [x] Write them shortly before a task can start, so that they reflect merged work
- [ ] Import an existing `PLAN.md` as a proposed graph, and export the graph as Markdown
- [ ] TUI
  - [ ] Chat with the planner
  - [ ] Show tasks by milestone, with state and dependencies
  - [ ] Show a proposal as added, changed and removed tasks, then accept or reject it with a comment
- [ ] MCP access for your own agents, part 1: the plan
  - [ ] Add tools to list projects and read the graph, tasks, specifications, runs and history
  - [ ] Add tools to propose a graph change and to send a message to the planner
  - [ ] Use the current directory as the default project, and accept another project by path
  - [ ] Record in the history that a change came through MCP
  - [ ] Keep approval in the TUI, because the daemon cannot tell your decision from the agent's
  - [ ] Block these tools inside Choreographer's own runs, so that a worker cannot control the orchestrator through your global MCP settings
  - [ ] Document the setup for Claude Code and Codex

**Done when:** this `PLAN.md` can be imported, corrected in conversation, approved, and traced through its revisions. A separate Claude session can explain the plan and propose a change to it.

## Milestone 4: Review and integration

Goal: the complete loop works for one worker at a time. This is the first version worth using daily.

- [ ] Changes for review
  - [ ] Commit the worker's changes with the task ID and summary
  - [ ] Run the configured checks and attach the results
  - [ ] Freeze the reviewed commit, so that later edits need a new review
- [ ] Review policy
  - [ ] Let the planner suggest human or agent review for each task
  - [ ] Let `choreographer.toml` require human review for everything or for certain paths
- [ ] Human review in the TUI
  - [ ] Show the summary, check results, changed files and a unified diff
  - [ ] Comment on a file or hunk
  - [ ] Approve, request changes or reject
- [ ] Agent review
  - [ ] Start a separate read-only session with the specification and the diff
  - [ ] Require a structured verdict with findings
  - [ ] Hand over to you after three rounds without approval
- [ ] Send requested changes back to the same worker session
- [ ] Integration
  - [ ] Merge one assignment at a time in a worktree owned by the daemon
  - [ ] Run the checks on the merged result before moving the integration branch
  - [ ] Move the branch only if it still points to the expected commit, so that a crash cannot lose or repeat a merge
  - [ ] Send conflicts to a worker, and review the result again
- [ ] Main branch
  - [ ] Bring new commits from main into the integration branch
  - [ ] Add `choreographer promote`, which refuses to touch a dirty checkout
- [ ] Start using Choreographer to build Choreographer

**Done when:** a task goes from conversation to main, including one round of requested changes and one merge conflict.

## Milestone 5: Parallel work

Goal: several workers and projects run at once without getting in each other's way.

- [ ] Scheduler
  - [ ] Fill free slots with ready tasks within the project limit and the global limit
  - [ ] Give the next slot to the active project with the fewest runs, then the one that has waited longest
  - [ ] Count workers and reviewers towards the limits, but not the planner
  - [ ] Test fairness, limits, pausing and failures with the fake agent
- [ ] Assignments with several tasks
  - [ ] Let the planner group related tasks, including a chain where each task depends on the previous one
  - [ ] Track the result per task, but review and merge the assignment as a whole
- [ ] Avoid conflicts
  - [ ] Let the planner list the files or areas that a task is likely to change
  - [ ] Avoid running tasks with clear overlap at the same time
- [ ] Usage limits
  - [ ] Pause new runs for a provider when it reports a rate or usage limit, and resume later
  - [ ] Show usage per run, task and project
- [ ] Evaluate [weave](https://github.com/Ataraxy-Labs/weave) as an optional merge driver
  - [ ] Upgrade the installed 0.2.7 first; the latest release found is 0.7.1
  - [ ] Compare it with git's own merge on conflicts from real use
  - [ ] Always run the checks after a merge, because a clean merge can still be wrong

**Done when:** two projects share a global limit fairly, and independent tasks in one project finish and merge in parallel.

## Milestone 6: Workers that change the plan

Goal: what workers learn reaches the planner, and you only hear about what needs you.

- [ ] Send worker questions to the planner first
  - [ ] Let it answer from the plan and the code
  - [ ] Let it pass the question on to you with its own recommendation
- [ ] Add a `report_finding` tool for problems and discoveries outside the task
- [ ] Give research tasks a report and a decision as their result
- [ ] Let the planner respond to a finding or decision by changing the graph, notifying you, or both
- [ ] Link every such graph change to the finding or decision behind it
- [ ] Inbox and notifications
  - [ ] Collect questions, approvals, reviews and failures in one list
  - [ ] Send a macOS notification for new items, also when no client is connected
  - [ ] Combine repeated notifications
- [ ] MCP access for your own agents, part 2: control
  - [ ] Add tools to pause, resume and stop a project, and to cancel or retry a run
  - [ ] Add tools to read the inbox and answer questions
  - [ ] Add tools to read a diff and leave review comments

**Done when:** a research task changes the remaining plan, and the history shows why.

## Milestone 7: Codex

Goal: Codex can be used for any role.

- [ ] Build the Codex adapter on `codex exec`, and check how blocked actions are reported
- [ ] Run the same adapter tests against the fake agent, Claude and Codex
- [ ] Choose provider, model and effort per role in `choreographer.toml`, and allow a task to override them
- [ ] Allow one provider to review the other's work
- [ ] Show a clear message when a CLI is missing, logged out or too old

**Done when:** the same task completes with either provider, and a mixed setup works.

## Milestone 8: Desktop app

Goal: a better graph and a review view similar to a GitHub pull request.

- [ ] Prototype first with [gpui-kit](https://github.com/longbridge/gpui-kit)
  - [ ] Pin the version, since gpui is pre-1.0 and can break between releases
  - [ ] Test a large diff and a 200-node graph
  - [ ] Measure the build time and disk use
- [ ] Connect through the same socket protocol as the TUI, and count as a client
- [ ] Graph view
  - [ ] Lay out dependencies in layers, grouped by milestone
  - [ ] Show which tasks are waiting, running, blocked, in review and merged
  - [ ] Open a task to see its specification, live worker activity and history
- [ ] Review view
  - [ ] File tree, unified and side-by-side diff, and line comments
  - [ ] Syntax highlighting with tree-sitter
  - [ ] Show only what changed since your last review
- [ ] Inbox and planner chat

We must build the graph and diff views ourselves. The gpui-kit documentation lists a code editor, tree-sitter highlighting and virtual lists, but neither of those views.

**Done when:** you can plan, follow and review a full milestone without the TUI.

## Milestone 9: Project knowledge

Goal: architecture and quirks are written down as work happens.

- [ ] Let workers suggest documentation changes when they submit work
- [ ] Let the planner create a documentation task at the end of a milestone
- [ ] Keep an architecture overview, decisions and known quirks in the repository
- [ ] Include the relevant parts in specifications
- [ ] Review documentation changes like code

## Later

- [ ] Run workers in containers
- [ ] Run workers on [Sprites](https://fly.io/sprites/)
  - [ ] Read up on streaming output and cancellation, which the overview pages do not describe
  - [ ] Decide how code gets in and commits get out, and how agents log in without copying credentials
- [ ] Create tasks from GitHub Issues or Linear
- [ ] Configurable rules for agent reviewers

We will not design a general "executor" layer in advance. The worktree code stays in one module, so that a second environment can shape the interface when we add it.

## Risks

- **Disk space.** The development Mac had 15 GB free when this was written. Several Rust worktrees and a gpui build can use that up. In our test, a cloned slot needed about a third of the space of a separate build. Slots still need a size limit.
- **Workers are not isolated.** Claude's `auto` mode is a permission check, not a container. Until we have containers, use Choreographer only on projects you trust.
- **CLI changes.** Claude's documentation says `--bare` will become the default for `-p`, which would ignore the normal login. The adapters check CLI versions, and their tests catch changes.
- **Cost.** Parallel workers, reviews and replanning multiply token use. Usage is visible from Milestone 2 and limits are optional.
- **Graph quality.** Missing dependencies cause conflicts and wasted runs. We approve plans, write specifications late and check every merge.

## Open questions

None of these block Milestone 0. The default applies until we decide otherwise.

- [ ] Can reviewers and the planner finish work already in progress without a client? Default: the current turn finishes, but no new turn starts.
- [ ] Does a connected MCP session count as a client that keeps work going? Default: no, because an idle Claude session would keep starting work.
- [ ] Should an agent be able to approve plans and reviews through MCP when you tell it to? Default: no, with a possible opt-in per project later.
- [ ] Should checks that are slow run on every merge? Default: yes, with a separate faster list if this becomes a problem.
- [ ] Should finished branches be kept after merge? Default: delete the branch, and keep the commits through the integration branch.
- [ ] Should Linux be supported? Default: macOS first, without blocking Linux.
