# Choreographer

Choreographer runs coding agents in parallel on one project. You describe what you want to a planner, which maintains a graph of tasks. Workers (Claude Code or Codex) do the tasks in separate git worktrees. You review the results, and approved work is merged into the branch `choreographer/integration`.

It is an early version for macOS. See [docs/architecture.md](docs/architecture.md) for how it works and what is not built yet.

## Start

You need git, Rust and a login for Claude Code or Codex. Claude Code is the default, see [Settings](#settings).

```sh
cargo install --path crates/choreographer
cd your-project
choreographer
```

- `m` writes to the planner. It proposes a plan. `o` shows the proposal, and `a` accepts it.
- Tasks then start by themselves. `o` also takes you to work that needs an answer or a review.
- `g` on the Plan screen (`2`) switches between a list and a graph of the tasks.
- `?` explains the steps, all keys and the states of a task.
- The mouse works too: click tabs, tasks, work, lines of a review and the keys at the bottom. Click again to open what is selected. Drag the graph to move it. To select text, hold shift, or option or fn in some terminals.
- Usage, such as `$1.20`, is what the agents report for their runs. With a subscription it is not what you pay. `$1.20+` means at least this much, because some runs ended without a report. Codex never reports a cost, so its usage is `unknown`. `choreographer status` shows it for each project.
- `q` leaves. Work that has started finishes in the background, but nothing new starts until you come back.
- `choreographer promote` moves your main branch forward to the merged work. Nothing else touches your branches, and nothing is ever pushed.

`choreographer --help` lists the other commands. To plan from another Claude Code or Codex session, see [docs/mcp.md](docs/mcp.md).

**Workers are not isolated from your computer.** They run with Claude Code's `auto` permission mode, which is a check and not a container, or in Codex's `workspace-write` sandbox, which still lets them read your files. Use Choreographer only on projects that you trust.

## Settings

`choreographer.toml` in the project. All settings are optional, and you are asked before new commands run.

```toml
max_workers = 3
main_branch = "main"            # otherwise found out from git

[workspace]
copy = [".env"]                 # ignored files that workers need
clone = ["node_modules"]        # directories to clone without using extra space
env = { NODE_ENV = "test" }
setup = ["npm install"]

[checks]                        # run on finished work, and again after a merge
commands = ["npm test"]

[review]                        # when an agent must not review instead of you
always_human = false
human_paths = ["migrations/"]

[limits]
idle_minutes = 60
run_minutes = 120
cost_usd = 5.0                  # per run, has no effect with Codex
```

`~/.config/choreographer/config.toml` for all projects:

```toml
max_workers = 4
min_free_disk_gb = 5
max_build_output_gb = 10
provider = "claude"             # or "codex", for workers, reviewers and the planner

[claude]
program = "claude"
model = "sonnet"

[codex]
program = "codex"
model = "..."                   # otherwise from your Codex settings
```

The daemon reads this file when it starts. Run `choreographer daemon stop` after a change. This interrupts current work, which continues afterwards. If the provider changed, open work continues in a new session that is told everything about the task.

With Codex, workers have no network access, so they cannot download dependencies. You can allow it with `network_access = true` under `[sandbox_workspace_write]` in your Codex settings. Your MCP servers, plugins and apps for Codex are off in Choreographer.

## Development

`bin/check` runs all checks. The tests use a scripted agent and cost nothing.
