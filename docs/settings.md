# Settings

Choreographer has two files for its settings: `choreographer.toml` in a project, and `~/.config/choreographer/config.toml` for all projects. This document shows all settings with their files, and then explains them by subject. Your own color themes have a file of their own.

## Settings of one project in choreographer.toml

`choreographer.toml` is in the project. `choreographer init` writes a first one with the settings that fit the project. All settings are optional, and you are asked before new commands run.

```toml
max_workers = 3
main_branch = "main"            # otherwise found out from git
theme = "nord"                  # only for this project, see "Color theme"

[workspace]
copy = [".env"]                 # ignored files that workers need
clone = ["node_modules"]        # directories to clone without using extra space
env = { NODE_ENV = "test" }
setup = ["npm install"]

[checks]                        # run on finished work, together with all merged work. A failure
                                # goes back to the worker once, before you see it
commands = ["npm test"]

[generated]                     # files in the repository that a command builds from others, see "Generated files"
paths = ["dist"]                # files or directories
command = "npm run build"

[review]                        # when an agent must not review instead of you
always_human = false
human_paths = ["migrations/"]

[commits]                       # the messages of the commits that Choreographer makes
message = "title"               # or "short" or "full", see "Commit messages"
task_line = false               # true adds "Choreographer-Task: 84"

[limits]
idle_minutes = 60
run_minutes = 120
finish_seconds = 10             # for an agent that is done but does not end
cost_usd = 5.0                  # per run, has no effect with Codex

[roles.architect]               # replaces the same section of config.toml, for this project only
provider = "codex"
effort = "high"

[mcp]                           # what connected agents ask for, see "Permissions of connected agents". Without a line, it is false
answer_worker_questions = true
answer_planner_questions = true
answer_idea_questions = true
approve_approaches = true
message_workers = true
message_ideas = true
retry_and_cancel_work = true
recommend_work_decisions = true
request_work_changes = true
approve_work = true
```

## Settings of all projects in config.toml

`~/.config/choreographer/config.toml` for all projects:

```toml
max_workers = 4
min_free_disk_gb = 5
max_build_output_gb = 10        # above it, a worktree gets a new copy of your own build output, if that saves space
max_heavy_commands = 2          # builds and tests that run at the same time
heavy_commands = ["cargo test", "make", "bin/build"]   # replaces the list for workers
max_idea_messages = 3           # what connected agents may write in an idea in a row, until you write or answer there
max_change_requests = 3         # how often connected agents may send the same finished work back in a row, until you decide about it
notifications = true            # the terminal tells you when something needs you
animations = true               # panes slide, cards of the board glide, new messages appear softly, bars grow, the signs of running agents move, NEEDS YOU pulses
focus_mode = false              # true: the TUI starts with the panes dimmed that do not have the focus
approach_first = "marked"       # which workers show their approach before they change anything: "marked", "always" or "never"
theme = { light = "gruvbox-light", dark = "gruvbox-dark" }   # or one name, as in theme = "nord"
provider = "claude"             # or "codex", for everything that names no other

[claude]
program = "claude"
model = "claude-opus-5-6"       # for roles that have none of their own, otherwise Claude's default

[codex]
program = "codex"
model = "..."                   # the same for Codex, otherwise from your Codex settings

[roles.planner]                 # each role can have its own provider, model and effort
effort = "high"

[roles.worker]
model = "claude-opus-5-6"

[roles.reviewer]
provider = "codex"              # otherwise the general one
effort = "high"

[roles.conflicts]               # resolves conflicts of finished work, without it the agent of the task does
model = "claude-sonnet-5-6"

[roles.architect]               # gives advice on plans, without it there is no architect
provider = "codex"
effort = "high"

[[models]]                      # can be chosen for single tasks, as many as you like
name = "small"
provider = "claude"             # otherwise the general one
model = "claude-haiku-5-5"
effort = "low"                  # if it needs one
good_for = "cheap, for small and clear tasks"

[[models]]
name = "blender"
provider = "codex"
model = "..."
good_for = "3D modelling and animation with Blender"
```

## When changed settings apply

Changes in both files apply within a few seconds, without a restart. A deleted file means the defaults.

- **Work that runs goes on with the settings that it started with**, such as its provider, model, checks and limits. New runs use the new ones. With fewer workers, nothing is stopped, but nothing starts until there is room.
- **If the provider of a task or role changed**, running agents finish with the old one. After that, open work continues in a new session that is told everything about the task.
- **With fewer turns for heavy commands**, those that run keep theirs. New ones start when there is room. A command that already waits gets its turn under the new number.
- **A change of `heavy_commands` also applies to agents that run, with one exception:** a script with a path, such as `bin/build`, is only noticed by workers that start later, because their shell gets the names of such scripts at the start.
- **New commands still need your consent**, also if there is a mistake in the file after you added them.

## Mistakes in the settings

- **If a file has a mistake**, the TUI says which one and what is wrong, and the last valid settings stay in use. Without valid settings since the start of the daemon, a mistake in `choreographer.toml` keeps new work from starting, and one in `config.toml` keeps the daemon from starting. Only `choreographer promote` in a shell stops at a mistake in `choreographer.toml`, because it works without the daemon. `P` in the TUI goes on.
- **If a model or a program does not exist**, the work fails with a message that names the provider, and does not start again by itself. Correct the setting and press `r`. If it was a review, the decision is yours.

## Color theme

**The color theme** is the one in `choreographer.toml`, otherwise the one in `config.toml`, otherwise `choreographer`. With `light` and `dark`, the background of the terminal decides, and both are needed. The names are the IDs of the [built-in themes and your own](#your-own-themes).

- If a file names a theme that does not exist, the TUI says so once and the next place counts.
- `T` in the TUI tries themes out and gives you the line.
- Earlier versions kept the choice in `~/.local/share/choreographer/theme.json`. If you had chosen one, the TUI shows once which line keeps it.

### Your own themes

`~/.config/choreographer/themes.toml` has one table for each theme, usually a built-in one with a few other colors:

```toml
[my-gruvbox]
name = "My Gruvbox"        # optional, otherwise the ID
based_on = "gruvbox-dark"  # the ID of a built-in theme
blue = "#83a598"
pane = "#1d2021"
```

- **The colors** are `back` (between the panes), `card`, `pane`, `raised` (what stands out of a pane), `line`, `text`, `secondary`, `quiet`, `red`, `orange`, `yellow`, `green`, `teal`, `sky`, `blue` (the focus, the selection and buttons), `purple` and `pink`. All others are mixed from them, and weak texts get stronger until they are readable.
- **The built-in themes** are `choreographer`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `gruvbox-dark`, `gruvbox-light`, `tokyo-night`, `nord`, `dracula`, `rose-pine`, `solarized-dark` and `solarized-light`. `based_on` can be left out if all 17 colors are there.
- **`is_light = true` or `false`** says for which background the theme is. Without it, it is as in the theme that yours is based on. Set it if you turn a dark theme into a light one.
- **Your themes are at the end of the list** that `T` opens, marked with `yours`. A saved change shows within about two seconds, without a restart.
- **If the file has a mistake**, the TUI names it once. The theme stays as it was, and all others still work. If the theme that your settings name is gone, the TUI says so, and the next place in the settings or the default counts until it is back.
- **To use one**, name its ID in the settings, as in `theme = "my-gruvbox"`.

## Providers, models and effort

- **Each run gets its provider from the model of its task, otherwise from its role, otherwise from the general `provider`.** The agent that compares adapted work with what you approved uses the setting for reviewers.
- **A role without a model uses the one in the section of its provider**, `[claude]` or `[codex]`. Without one there, and without an effort, the agent gets no option for it and uses its own default.
- **The effort is `low`, `medium`, `high`, `xhigh` or `max`.** Codex also knows `ultra` and `persistent`, but not each of its models supports all of them. If one does not, the work fails with Codex's message.
- **Each provider keeps its own protection.** Reviewers and planners cannot change files with either of them.
- **The limits at the top are those of the general provider**, also if some agents run with the other one.

### Models for single tasks

- **The planner can choose one of `[[models]]` for a task**, and gives a reason. It is told to choose one if the task is what the model is good for, as `good_for` says, and one that is only cheaper just for small, clear tasks with little risk. All other tasks use the setting for workers. What you choose yourself with `M` stays, also if the planner writes new instructions. Reviewers always use their own setting.
- **An entry of `[[models]]` replaces both settings for workers.** Without an `effort` in it, none is passed.
- **All tasks of a group need the same model**, because one worker does them. If they differ, the group uses the default, and the log says so.
- **A task keeps the choice in all its runs**, also after comments and conflicts, unless `[roles.conflicts]` chooses another agent for those. The name is looked up for each run, so a change of its entry applies to the next one. If the name is gone, the task uses the default, and the log says so.

### Another agent for conflicts

**`[roles.conflicts]` chooses who resolves the conflicts of finished work with merged work**, for example a cheaper model. It also counts for tasks with a model of their own. Without the section, the agent of the task does it. The section needs at least one of `provider`, `model` and `effort`, and what is missing is found as for the other roles.

- The agent for conflicts starts a new session, which is told about the finished work. It keeps the conflict until it is resolved, also after a question, a pause or a limit, and if you change the section meanwhile. Only if its run failed, a changed section counts at once.
- Everything but the conflicts goes back to the agent of the task, in a new session that knows the finished work: changes that a review requests, also if there are conflicts as well, and checks that fail.

### The architect

**`[roles.architect]` gives the planner and the agents of ideas an architect that they can ask for advice**, for example one of the other provider. Without the section, there is none. It needs at least one of `provider`, `model` and `effort`, and what is missing is found as for the other roles. A change applies to the next question.

- The planner and the agents of ideas ask when you want it, such as "ask the architect about this plan", or by themselves before large or risky work. The question and the whole answer are in the conversation, and the agent then says what it takes over. The advice decides nothing: what needs your approval still does.
- The architect reads the code, the documentation and the plan, and in an idea also its decisions and draft. It cannot change files, and the plan only by accepting a proposal that you left to it. A question that you left to it, it can answer in your place, see [Let the architect decide](tui.md#let-the-architect-decide). It remembers its earlier answers in the same conversation, also after a restart.
- You can ask the architect yourself with a message that begins with `@architect`, as often as you like. The agent of the conversation does not react, and gets the whole exchange with your next message to it.
- The architect answers one question at a time in each conversation, and at most three of an agent in a row until you write or answer something. It takes no place of a worker.
- If the architect fails, is stopped or has reached its limit, the conversation says why in one sentence. If an agent asked, it goes on without the advice.

### Roles for one project only

**`choreographer.toml` can have the same `[roles.…]` sections, for this project only**: `planner`, `worker`, `reviewer`, `conflicts` and `architect`. For example, `[roles.architect]` only there gives only this project an architect.

- A section in `choreographer.toml` replaces the whole section of the same role in `config.toml`, and nothing is mixed from both. What is missing in it is found as usual, from the general `provider`, `[claude]` and `[codex]` of `config.toml`. Without a section, the one in `config.toml` counts. The model that was chosen for a task still goes before both.
- `choreographer.toml` is in git, so the choice counts for everybody who works on the project with Choreographer.
- `[claude]`, `[codex]` and `[[models]]` are only possible in `config.toml`, because a repository must not choose which program runs.

### Network access and MCP servers with Codex

With Codex, workers have no network access, so they cannot download dependencies. You can allow it with `network_access = true` under `[sandbox_workspace_write]` in your Codex settings. Your MCP servers, plugins and apps for Codex are off in Choreographer.

## Approach first

**With an approach first, a worker reads the code and says what it will do, and waits for you.** `"marked"` means tasks that are marked for it, `"always"` all tasks and `"never"` none. What you choose for a single task is stronger than this setting, `approach_first` in `config.toml`. It is decided when a worker gets the task, so a later change does not apply to it. In the TUI, `F` chooses it for a task.

## Permissions of connected agents

**A permission in `[mcp]` counts only after you have confirmed it** with `E` in the TUI. If you remove its line, its confirmation is deleted, and restoring the line needs a new one. Other changes of the file keep it, except for `approve_work`: if you loosen `[review]`, or remove or change a command in `[checks]`, you have to confirm that one again. While the file has a mistake, no permission counts, and the confirmations are kept.

With these permissions, connected agents can [answer questions and decide about approaches](mcp.md#answering-questions-and-deciding-about-approaches) in your place, [write to workers](mcp.md#messages-to-workers), [give feedback on ideas](mcp.md#feedback-on-ideas), [review finished work](mcp.md#reviewing-finished-work) and [retry or cancel work](mcp.md#retrying-and-cancelling-work).

## Agent settings of a repository

A repository's own settings for Claude Code and Codex do not apply, also if you trust it there, because they could run code without asking you. This is about `.claude/settings.json`, `.codex`, and skills with hooks or embedded commands.

- The output of a run says what was left out.
- If you want such a hook, put it into your own settings in `~/.claude` or `~/.codex`, which always apply, or use a [check](#settings-of-one-project-in-choreographertoml).
- Instructions such as `CLAUDE.md` and `AGENTS.md` still count. If something was left out, agents read some of them and the skills as ordinary files.

## Generated files

`[generated]` saves agents and time when finished work and merged work conflict in generated files. If only these have conflicts, no agent is needed. Choreographer then combines everything else, runs the command in the worktree and takes the generated files from the result. The checks run afterwards as always. Work that you approved stays approved, and work that waits for your review keeps waiting. The output of the work says that the files were built again.

- If another file than the generated ones has a conflict too, the worker only resolves that one. It runs no builds and no tests for it, and Choreographer builds the generated files when it hands in, before the checks.
- The worker also gets the work, with the reason, if the command fails, if it changes files outside of `paths`, or if it does not write a file with a conflict.
- While the command runs, these generated files have a line of text instead of their contents, so it must not need them.
- Both settings, `paths` and `command`, are required, and like all commands, this one only runs after you have allowed it.

## Commit messages

`message` under `[commits]` decides how long the messages of finished work are:

- `"title"` has only the title of the task:

  ```text
  Keep the order of search results
  ```

- `"short"` adds one to three sentences that the worker writes for the commit. If it writes none, only the title is used:

  ```text
  Keep the order of search results

  Results with the same score changed places at each search. They are now also sorted by name.
  ```

- `"full"` adds the worker's whole summary, which can be long:

  ```text
  Keep the order of search results

  Results with the same score now stay in the same order.

  - `search.rs` sorts by score and then by name.
  - A new test searches twice and compares the results.
  - Not checked: projects with more than 10,000 files.
  ```

The commit of a group names all its tasks, whatever `message` says:

```text
Keep the order of search results, and 1 more

- Keep the order of search results
- Show how many there are
- Search in archives (not done)
```

With `task_line = true`, each message ends with a line such as `Choreographer-Task: 84`, and the commit of a group with one for each task that was done or not necessary.

Merges are always called `Merge "Keep the order of search results"`. The review shows the whole summary with every setting. Commits that exist already are not changed.

## Turns for heavy commands such as builds and tests

Builds and tests take turns, in all projects together, so that they do not use up your computer. They also run with a lower priority. The default is two at a time: one build can use every processor, but with a single turn, a long one would hold up all others.

- Checks and setup commands always need a turn. Checks of finished work go before the commands of workers.
- A command of a worker needs one if it is in `heavy_commands`, or if it is one of the project's `[checks]`. An entry is a program and the arguments that must be there, so `cargo test` also means `cargo +nightly test -p app`. The default has common builds and tests of many languages (`HEAVY` in `crates/choreographer-daemon/src/config.rs`), but no commands that start servers, because a server would keep its turn. `heavy_commands = []` leaves only the project's checks.
- A command that waits says so: in the output of the work and in its own output. Waiting does not count towards `idle_minutes` and `run_minutes`. After 30 minutes a command runs without a turn, and says that too.

### Benchmarks with `take-turn --alone`

- Workers measure with `take-turn --alone COMMAND`. Such a benchmark starts when all running builds, tests and checks have ended, in all projects. Until it ends, no others start, but for at most 10 minutes after its start. Then they go on beside it. Nothing interrupts the agents, and the benchmark has the normal priority. Only one runs at a time, and what waited for it goes before the next one.
- The output of the work says that a benchmark runs, and what waits for it. The benchmark itself prints the load of the computer before and after, and whether it ran alone the whole time. Other programs on your computer can still disturb it.
