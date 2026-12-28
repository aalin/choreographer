# Quirks

What a contributor can trip over. The linked records and code comments have the details.

## Agents

- **Exit code 0 does not mean success.** With Claude only a `result` event with subtype `success` does, and with Codex only `turn.completed`. See decisions [1](decisions/0001-controlling-claude.md) and [2](decisions/0002-controlling-codex.md).
- **A `result` event of Claude is not always the end.** Claude can begin another turn in the same process, for example after a notification about a background command. A new `init` event therefore cancels the wait for the process to end, unless the agent has already reported. See [decision 1](decisions/0001-controlling-claude.md).
- **Deny rules do not stop a push.** `supervise.rs` makes every push URL invalid through git's environment variables instead. This applies to everything in a run, also to setup commands and checks.
- **Your own hooks and settings apply** to all agents. MCP servers do not, and with Codex neither do plugins and apps.
- **A resumed Codex session forgets its sandbox**, so every turn passes all settings again.
- **A lost session is recognised by the agent's error text**, `No conversation found` for Claude and `no rollout found` for Codex. The next run then starts a new session with everything that is known about the task.
- **Silence counts as inactivity.** A long test run gives no output, so `idle_minutes` must be longer than that.

## Processes

- **A signal to an agent's process group does not reach its commands.** They run in sessions of their own. See [decision 3](decisions/0003-stopping-agents.md).
- **macOS hides the environment of its own programs.** The mark that identifies a run's processes therefore does not find all of them, and `process.rs` also follows the process tree.
- **Agents inside a run cannot use the tools for connected agents.** `choreographer mcp` refuses to start when `CHOREOGRAPHER_RUN` is set. Codex does not pass this variable on to the user's MCP servers, so `agent/codex.rs` switches them off. The integration tests remove this variable, because a worker may run them.
- **Start every program with `choreographer_client::start`**, also in tests. macOS cannot create a pipe that other programs do not inherit. The standard library marks it in a second step, and a program that another thread starts in between keeps the pipe open. Reading git's output then waited for an agent, while the agent waited for the daemon. `start.rs` therefore starts one program at a time, and Clippy rejects `spawn`, `output` and `status` of `Command`.

## Git and worktrees

- **Clone `target` before checking out files, and never share it.** Otherwise Cargo silently runs code from another worktree. See [decision 4](decisions/0004-worktrees-and-build-output.md).
- **The integration branch starts at your current commit**, whichever branch that is on. It is created when the planner or a worker first needs it.
- **Do not check out `choreographer/integration`.** Merges fail while it is checked out in a worktree, because its files would silently stay behind.
- **Your git hooks and commit signing are off** for commits and merges by the daemon. They can ask questions or refuse unfinished work.
- **`copy` and `clone` only take what git ignores.** Any other file under `copy` is an error, because a worker could commit a secret. Any other directory under `clone` is skipped without a message.
- **The size limit of a slot only counts directories under `clone`.** Other build output is neither counted nor cleared.
- **The files count more than the worker's report.** Research that changed a file is reviewed and merged like other changes.
- **A failed check does not block a merge if it had already failed in the review.** The reviewer accepted it.
- **The review of a merge commit shows only what differs from git's own result.**

## Settings and data

- **`choreographer.toml` is always read from your checkout**, never from a worktree. A worker's change to it has no effect until it is in your checkout.
- **Environment variables need your trust, like commands.** Variables such as `PATH` decide which program runs.
- **Never edit a released entry in `MIGRATIONS`** in `store.rs`. Add a new one.
- **Increase `PROTOCOL`** in `protocol.rs` when older programs could not read a message. `Hello` and `Welcome` must stay readable for every version.
- **Data is in `~/.local/share/choreographer`**, not in `~/Library/Application Support`, because some build tools cannot handle a space in the path.
- **`CHOREOGRAPHER_HOME` gives you a separate installation**, with its own daemon and `config.toml`. The path must be short, because macOS limits socket paths to 104 bytes.

## Tests

- **The description of a task is the script** that the [fake agents](../crates/choreographer/tests/support/fake-agent) play. The planner and reviewers play files instead.
