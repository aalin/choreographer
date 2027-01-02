# Choreographer

A planner keeps a graph of tasks, coding agents do them in parallel in separate git worktrees, and reviewed work is merged into the branch `choreographer/integration`. A background daemon owns the agents and all data. TUI, commands, MCP server and web page are clients.

## How to find your way

- Search the symbol. `rg '^//!' crates/<crate>/src` shows each module's purpose.
- Never read whole: `workers.rs` (integration tests), `app.rs` and `view.rs` in the TUI, `server.rs`, `store.rs`, `runs.rs` and `worktree.rs` in the daemon, `graph.rs` in the core, `mcp.rs`.
- Unit tests: `mod tests` at the end of a file, or `tests.rs`.

## Crates (in `crates/`)

- `choreographer-core`: domain types, graph rules, scheduling, protocol. Clients share `known.rs` (data for them), `needs.rs` (what needs the user), `state.rs` (names), `queue.rs` (what starts next), `board.rs` (columns), `layout.rs` (graph), `spent.rs` (usage), `times.rs` (durations), `draft.rs` (ideas), `to_architect.rs` (`@architect`) and `diff.rs`.
- `choreographer-daemon`: storage, processes, git, worktrees, settings, adapters for Claude Code and Codex.
- `choreographer-client`: connects to and starts the daemon, file places (`paths.rs`), starts programs (`start.rs`), color themes (`themes.rs`).
- `choreographer-syntax`: finds keywords, strings, functions in code. `marks.rs`: diffs.
- `choreographer-texts`: texts of TUI and page.
- `choreographer-tui`: the terminal client.
- `choreographer-web`: web page and server.
- `choreographer`: the binary with its commands (`main.rs`), the MCP server (`mcp.rs`) and the integration tests.

## Where changes begin

### TUI (`crates/choreographer-tui/src`)

`App` in `app.rs` has the state and reacts. `view.rs` draws it. `lib.rs` connects both to the terminal and the daemon, and carries out each `Action`.

- **Key:** `App::key` in `app.rs`, or what it calls: `decide` (answers for agents), `review_key`, `board_key`, `usage_key`. Keys of text boxes are in `form.rs` and `editor.rs`. Hints: `hints`, `pane_hints`, `details_hints`, `work_hints` and `form_hints` in `view.rs`.
- **Button:** draw it with the styles in `view/style.rs` and record its place with `app.hits.borrow_mut().add(area, Target::...)`. `Target` is in `mouse.rs`, and `App::activate` does what a click means. `Target::Key` does the same as a key.
- **Question before an action:** `Confirm` and `App::confirmed` in `app.rs`, drawn by `view/decision.rs`.
- **View in the middle pane:** `View` with `View::name`, `App::views` and `App::show_view` in `app.rs`, then `draw_details` in `view/details.rs`. `View::SoFar` shows all places.
- **Other parts:** `view/status.rs`, `view/paused.rs`, `view/plan.rs` (with `app/finished.rs`), `view/chat.rs` (conversations, state in `app/conversation.rs`, `app/architect.rs`), `view/ideas.rs`, `view/board.rs`, `view/usage.rs`, `view/graph.rs` (picture: `view/picture.rs`, `picture/`), `view/review.rs`, `view/opening.rs`, `view/output.rs`, `view/find.rs` (search). Their state: similar modules, or `app/`.
- **Colors of states:** `view/state.rs`. **Text boxes:** `Purpose` in `form.rs`, `App::submit`, `own_editor.rs`.
- **Colors:** `theme.rs`, `theme/`. Themes: client's `themes/`, `app/themes.rs`, `view/themes.rs`. **Help:** `view/help/`, `app/help.rs`. **Movement:** `animation.rs`, with `slide.rs` (panes), `app/focus_mode.rs` (dimmed panes), `glide.rs` (cards), `appearing.rs` (messages), `bars.rs`, `signs.rs` (agents) and `pulse.rs`. **Markdown:** `markdown.rs`. **Image previews:** `previews.rs`, `graphics.rs`. Agents: `seen.rs`. **Wheel:** `wheel.rs`. Connected: `permissions.rs`, `settled.rs`.
- **From the daemon:** `App::event`, `App::response` (replies).

### Web page (`crates/choreographer-web`)

- **Page:** `page/src/app.tsx`, top: `{header,bar}.tsx`, shared: `{headings,boxes}.module.css`, connection: `live.ts`, updates: `latest.ts`. Touch: `{finger,motion,swipe}.ts`. Times: `elapsed.tsx`. Tests: `page/tests`. Styles: `.module.css`, `{base,fonts}.css`. Theme: `theme.{rs,ts}`. Fields: `text-field.tsx`. Icons: `icons.tsx`. After changes (also Rust): `bin/build-web`. Never edit `page/dist`, `types.ts`. Offline: `page/worker/`, `unreached.tsx`. App icons: `bin/build-icons`.
- **Inbox:** `inbox.tsx`, `{waiting,decided}.ts`. **Project:** `{overview,review}.rs`, `{project-list,projects-sheet}.tsx`. **Task:** `details.rs`, `.tsx`. **Output:** `output.rs`, `.tsx`, `log.ts`. **Graph:** `graph.rs`, `{graph,graph-rows}.tsx`, `{related,rows,view,camera,pinch}.ts`. **Board:** `board.rs`, `.tsx`, `gliding.tsx`. **Both:** `above.tsx`, `views.tsx`, `shown.ts`. **Files:** `files.rs`, `.tsx`, `file-{content,picture,tree}.tsx`, `columns.tsx`, `reading-files.ts`, `{tree,search,paths}.ts`, `path-link.tsx`. **Usage:** `usage.rs`, `.tsx`, `chart.ts`, `limits.tsx`. **Connected agents:** `settled.rs`, `.tsx`, `decisions.ts`, `{advice,reviewed}.tsx`. **Conversation:** `chat.rs`, `{talk,planner,architect}.tsx`, `{outbox,to-architect}.ts`. **Ideas:** `ideas.rs`, `.tsx`, `answers.ts`, `idea-sheet.tsx`. Drafts: `drafted.rs`, `.ts`, `seen-draft.ts`. **Images:** `images.rs`, `{attach,viewer}.tsx`, `{unsent,shrink,pictures,saved-name,beside,groups}.ts`. **Requests:** `FromPage` in `messages.rs`, `server.rs`. **Protection:** `guard.rs`, `devices.rs`. **Notifications:** `news.rs`, `push.rs`, `{tap,tidy}.ts`. **`--tailscale`:** `tailscale.rs`.

### Between client and daemon

- **Command, reply or event:** `Command`, `Reply` and `Event` in `crates/choreographer-core/src/protocol.rs`. `State::execute` in the daemon's `server.rs` handles commands. `State::publish` sends events.
- **Command of the program**: `Action` in `crates/choreographer/src/main.rs`.

### Tools for agents

1. The schema: `worker_tools`, `planning_tools` (planner and connected agents), `idea_tools` or `user_tools` (connected agents) in `crates/choreographer/src/mcp.rs`, or `reading_tools.rs`. `tools` chooses by role and has those only for the planner, and `read_call` turns a call into a message.
2. The message in `protocol.rs`: `WorkerCall`, `PlanCall`, `IdeaCall`, `TalkCall`, `ControlCall`, `ReadCall`, `WaitCall`, `SignedCall` (with the agent's name).
3. What it does in the daemon: `State::report`, `State::control_call` in `server.rs`, `State::plan_call`, `State::talk_call` in `planner.rs`, `State::idea_call` in `idea.rs`, `State::signed_call` in `steer.rs`, `reading.rs` (`ReadCall`), `reading/`, `waits.rs`, `store/happened.sql`, `store/idea_feedback.sql`.
4. `Role::tools` in the daemon's `agent.rs` allows it. Tools for connected agents: `docs/mcp.md`.

A new kind of change to the plan is an `Edit` in the core's `graph.rs`, which also decides if it needs approval.

### Daemon (`crates/choreographer-daemon/src`)

- **What agents are told:** `WORKER`, `PLANNER`, `REVIEWER`, `COMPARER` in `agent.rs`, `INSTRUCTIONS` in `architect.rs`. Messages of single runs: `prompt` and `review_prompt` in `runs.rs`, `prepare_turn` in `planner.rs`.
- **Starting agents and reading output:** `agent/claude.rs` and `agent/codex.rs`, shared: `agent.rs`, repositories' settings: `agent/left_out.rs`. `supervise.rs` watches and stops a run. `process.rs` finds and ends its processes, and `peer.rs`, `peer/` refuse commands of agents.
- **Runs:** `runs.rs` works, checks, reviews and merges. `start_next` and `start_merge` in `server.rs` start them. The core's `assignment.rs` decides what follows (`after_run`, `after_review`, `after_merge`), and its `scheduler.rs` what starts next. `reuse.rs` picks earlier sessions. `since.rs`: what is new since a review.
- **Groups of tasks** (one worker, one assignment): `Group` and `Graph::together` in the core's `graph.rs`. `assign`, `set_results` and `reopen_undone` in `store/plan.rs`.
- **Messages to workers:** `steer.rs`. **Connected decisions:** `deciding.rs`, `reviewing.rs`. **Fresh planner session:** `fresh.rs`.
- **Ideas:** `idea.rs` in core and daemon, `store/idea.rs`, `store/drafts.rs`. **Who decided:** `settled.rs`, `store/settled.rs`, `asked.rs`. **Advice:** `recommended.rs`, and `architect.rs`, `store/architect.rs`, `handed_over.rs`.
- **Git:** `worktree.rs` (worktrees, diffs, merging), `commits.rs` (messages), `promote.rs` (integration branch to main), `files.rs` (reads its files; types: core).
- **Database:** `store.rs` and `store/`. Schema changes: a new entry at the end of `MIGRATIONS`.
- **Settings:** `GlobalConfig` and `ProjectConfig` in `config.rs`. For the TUI: `ClientSettings` in `protocol.rs`. For agents: `settings.rs`. All: `docs/settings.md`. Permissions of connected agents: `require_permission` in `permissions.rs`.
- **Tokens and steps of runs:** `tokens.rs`, `store/{usage,reason}.rs` (each run), `context.rs` (what fills the context).
- **Reached limits:** `limited.rs`, core's `reached.rs`.
- **Turns for heavy commands:** `turns.rs`.

## Rules

- **Raise `PROTOCOL` in `protocol.rs` by one** if older programs cannot read a changed message, and say in the summary that the daemon must be restarted. Git sees no conflict if two changes raise it, so compare it when adapting.
- **Colors are constants in `theme.rs`**, named by what they mean. Only `theme/` mentions others. Add new ones to `theme/palette.rs`, and their backgrounds to `theme/readable.rs`.
- **What looks like a button must react, and every action has a key.** The hints, `view/help.rs` and `docs/tui.md` change with it.
- **Texts for the user are plain and short**, with the same words. Those of TUI and page: `crates/choreographer-texts/texts.json`, except built sentences. Names of states: core's `state.rs`.
- **Start programs only with `choreographer_client::start`**, also in tests. Clippy rejects other ways, and `start.rs` says why.
- **The core does no I/O**, and only the daemon opens the database.
- **Texts of agents and commands can contain anything.** Clean them with `text.rs` in the daemon before they reach a client.
- **Nothing may depend on how fast a test runs.** Set the time or wait for an event. See "Tests" in `docs/quirks.md`.

## Tests

Write few, focused tests. Run only yours, once. `bin/check` runs when you hand in.

`-q` and `tail` keep the output short. Always add `-p choreographer`, so Cargo reuses builds:

```sh
# one unit test, by part of its name
timeout 600 cargo test -q -p choreographer -p choreographer-tui --lib exactly_what_looks_like 2>&1 | tail -n 40
# one integration test: starts a real daemon, so only if needed
timeout 600 cargo test -q -p choreographer --test daemon files_are_only_accessible 2>&1 | tail -n 40
# lints of one crate, and format
timeout 600 cargo clippy -q -p choreographer -p choreographer-tui --all-targets -- -D warnings 2>&1 | tail -n 40
cargo fmt --all
```

- The binary `choreographer` has no library: use `--bins` instead of `--lib` for `mcp.rs`.
- Integration tests: `daemon.rs`, `workers.rs` (from a task to a commit) and `turns.rs` in `crates/choreographer/tests`. Scripted agents: `support/`. They and `choreographer-web`'s server tests need sockets, which Claude Code's sandbox forbids.
- For tests of the TUI, `app::tests` creates states (`opened`, `working`, `press`), and `view::tests` draws and clicks (`sized`, `click`).
- `bin/try-tui` shows the TUI with sample data. Only if the result is visible. `bin/screenshots` makes the documents' pictures. Only if your task asks.
- `bin/try-web FILE` follows steps in Chrome. See `--help`. No pipe or heredoc.
- Never touch the user's daemon or data: run `choreographer` only with a `CHOREOGRAPHER_HOME` of your own.
- No other build directories.
- Put temporary files into your own `mktemp -d`. Delete only there, by printed path, never through `$TMPDIR`: unsandboxed, that is the user's.

## Documents (search them)

- `docs/architecture.md`: terms, and why things are as they are.
- `docs/quirks.md`: surprises with agents, processes, git, terminals, Chrome and tests. Read before such work.
- `docs/mcp.md`: connected agents.
- `docs/lessons-risks-questions.md`: risks, open questions.
- `docs/decisions/`: experiments: stopping agents (0003), worktrees with build output (0004).
- `README.md`: only overview and first steps. Details go into `docs/{tui,web,settings}.md`. Scripts: `docs/development.md`.

## Keep this file up to date

Change what is named here with it. No tasks, no history. Below 120 lines and 1,500 words.
