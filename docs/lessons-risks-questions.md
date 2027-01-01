# Lessons, risks and open questions

## Lessons from Orquestra

What went wrong in Orquestra, and what we do because of it.

| What happened | What we do now |
|---|---|
| Each replan created new task rows, and later commits had to match tasks by key | A task has one permanent ID. Plan changes are revisions of the same graph |
| "Completed" and "merged" were mixed up when unblocking tasks | A dependency is satisfied only when its work is merged, or when it ended without changes to merge, such as research |
| Automatic starts were replaced with manual starts, and `Scheduler#tick_project` ended up starting nothing | Readiness, the steps between states and the choice of what starts next are pure functions with tests. The daemon's `server.rs` only collects what they need to know, and is tested with the fake agent |
| A restart marked interrupted runs as failed | Interrupted runs resume their agent session |
| Worker output was grouped by matching text markers | We use the CLI's JSON event stream |
| All workers shared one symlinked `node_modules` | Each worktree gets its own copy-on-write clone |
| There were no automated tests | A scripted fake agent plays the workers, planners and reviewers in the tests |

## Risks

- **Disk space.** Several Rust worktrees can fill a disk. In our test a cloned slot needed about [a third of the space](decisions/0004-worktrees-and-build-output.md#cost-of-a-slot) of a separate build. No new work starts below `min_free_disk_gb`, and a slot's cloned directories are replaced by a new copy above `max_build_output_gb`. If the user's own directories are above that limit too, this only happens once the slot is larger than them by more than the limit, and the log says once why the limit has little effect.
- **Workers are not isolated.** Claude's `auto` mode is a permission check, not a container. Codex's sandbox limits writing and the network, but not reading. Use Choreographer only on projects that you trust.
- **CLI changes.** Claude's documentation says that `--bare` will become the default for `-p`, which would ignore the normal login. Codex calls `-c`, which carries all our settings, deprecated. If a CLI rejects one of our options, work waits and the user is told to update it, although a newer version can also have removed the option. Nothing compares versions, because no minimum is known. The errors of a program that is logged out or too old are recognised by their text and fields, see [quirks](quirks.md#agents). If these change, the work fails with the original text. The tests use a fake agent, so they would not notice a change.
- **Cost.** Parallel workers, reviews and replanning multiply token use. `choreographer status` shows the cost that the agents report, and the TUI the limits of a Claude subscription, but nothing limits a project or warns you. A run that is cut off reports nothing, so its cost is only marked as missing. `cost_usd` limits a single run and is not set by default. Codex reports no cost, so its runs show as unknown and the limit has no effect.
- **Graph quality.** Missing dependencies cause conflicts and wasted runs. You approve plans, specifications are written late, and merged results are checked.

## Open questions

The default applies until we decide otherwise. All defaults are what the code does today, with the details below.

| Question | Default | Today |
|---|---|---|
| Can reviewers and the planner finish work without a client? | The current turn finishes, but no new one starts | The same holds for workers and merges |
| Does a connected MCP session count as a client that keeps work going? | No, because an idle Claude session would keep starting work | Only opening a project in the TUI counts. An MCP call can start the daemon, but no work |
| Should an agent be able to approve plans and reviews through MCP when you tell it to? | No, with a possible opt-in per project later | There is no tool for it, and no opt-in |
| Should slow checks run on every merge? | Yes, with a separate faster list if this becomes a problem | All checks run, unless exactly the same files were checked before, for example while the work waited for its review. There is no faster list |
| Should finished branches be kept after a merge? | Delete the branch, and keep the commits through the integration branch | Merged branches are deleted. Branches of cancelled work and of work without changes stay |
| Should Linux be supported? | macOS first, without blocking Linux | CI runs only on macOS. Some code has a Linux variant, such as cloning directories, but we have not tested it |
