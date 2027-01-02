# Quirks

What a contributor can trip over. The linked records and code comments have the details.

## Agents

- **Exit code 0 does not mean success.** With Claude only a `result` event with subtype `success` does, and with Codex only `turn.completed`. See decisions [1](decisions/0001-controlling-claude.md) and [2](decisions/0002-controlling-codex.md).
- **A `result` event of Claude is not always the end.** Claude can begin another turn in the same process, for example after a notification about a background command. A new `init` event therefore cancels the wait for the process to end, unless the agent has already reported. See [decision 1](decisions/0001-controlling-claude.md).
- **Deny rules do not stop a push.** `supervise.rs` makes every push URL invalid through git's environment variables instead. This applies to everything in a run, also to setup commands and checks.
- **Your own hooks and settings apply** to all agents. MCP servers do not, and with Codex neither do plugins and apps.
- **A repository's own agent settings never apply**, also if you trust it in Claude Code or Codex. Without this, `claude -p` runs the hooks and the `apiKeyHelper` of a repository that nobody has trusted. `agent/left_out.rs` looks for them before each start, and in doubt finds some. Only then do the options change, so other repositories notice nothing. See decisions [1](decisions/0001-controlling-claude.md#settings-of-a-repository) and [2](decisions/0002-controlling-codex.md#settings-of-a-repository).
- **Leaving out these settings also leaves out instructions.** Claude then does not load `AGENTS.md`, skills and the `CLAUDE.md` of other directories, and Codex no `AGENTS.md`. The agent is told to read them itself.
- **`.claude/settings.local.json` counts as yours**, unless git tracks it or it is in the worktree, for example through `[workspace] copy`.
- **A resumed Codex session forgets its sandbox**, so every turn passes all settings again.
- **A lost session is recognised by the agent's error text**, `No conversation found` for Claude and `no rollout found` for Codex. The next run then starts a new session with everything that is known about the task.
- **An unusable program is recognised by what it reports**, and work then waits as at a limit. `agent/claude.rs` and `agent/codex.rs` have the rules. Seen on 2026-12-31 with empty settings and made-up keys, with Claude Code 2.1.358 and codex-cli 0.180.0:

  | Case | Claude | Codex |
  |---|---|---|
  | Logged out | exit 1, `result` with `"api_error":"no_credential"` and “Not logged in · Please run /login” | exit 1, no event, stderr ``Error: Not logged in. Run `codex login` or set CODEX_API_KEY.`` |
  | Rejected key | exit 1, `result` with `"api_error_status":401`, `"api_error_type":"authentication_error"` and “Invalid API key · Fix external API key” | exit 1, `turn.failed` with “unexpected status 401 Unauthorized: Incorrect API key provided: …”, after 5 to 10 attempts |
  | Rejected login | the same fields, “Failed to authenticate. API Error: 401 OAuth access token is invalid.” | not seen |
  | Unknown option | exit 1, no event, stderr `error: unknown option '--x'` | exit 2, no event, stderr `error: unexpected argument '--x' found` and the usage |
  | Unknown value | exit 1, stderr `error: option '--permission-mode <mode>' argument 'x' is invalid. …` | a feature: exit 1, stderr `Error: Unknown feature flag: x` |

- **`codex exec` ignores `OPENAI_API_KEY`.** With only this variable it is logged out. It reads `CODEX_API_KEY`.
- **Claude ignores an unknown `--effort`** with a warning on stderr, and uses the default.
- **Not every message of Claude shows that the model has answered.** Claude Code writes some itself, for example about an error, with the model `<synthetic>`. So only `AgentEvent::Step` proves that a worker has read its prompt.
- **`output.jsonl` has lines of ours**, with the type `choreographer`: setup commands, checks and notes, and calls again together with the files that they changed. The rest is what the agent wrote, unchanged.
- **`output.jsonl` lacks the pieces of messages** that Claude reports for the planner (`stream_event`). They only go to the clients.
- **A whole message of the planner can be incomplete.** After an interruption, Claude reports the text so far like any other message, and says only in the next `message_delta` that it is cut off. See [decision 1](decisions/0001-controlling-claude.md).
- **Tokens are sums over the session**, in `modelUsage` of Claude's `result` and in `usage` of Codex's `turn.completed`. The `usage` of a `result` is only about its turn. A sum can also start from zero again.
- **Claude repeats steps.** Several `assistant` events can have the same `message.id` and the same `usage`, whose `output_tokens` are too low. Models can have `[1m]` at the end in one place and not in another.
- **`num_turns` of a `result` is not the number of steps.** A run with 18 steps and 42 calls of tools reported 43. So the different `message.id` of the main agent are counted. Codex reports no steps.
- **A killed Claude may lose its tokens.** The next sum of the session does not always include them, so `store/usage.rs` compares it with the steps.
- **The input of Codex includes cached tokens**, both read and written. With Claude they are separate. A failed turn reports nothing, and one without an answer of the model reports zeros. See [decision 2](decisions/0002-controlling-codex.md).
- **Silence counts as inactivity.** A long test run gives no output, so `idle_minutes` must be longer than that.

## Processes

- **A signal to an agent's process group does not reach its commands.** They run in sessions of their own. See [decision 3](decisions/0003-stopping-agents.md).
- **macOS hides the environment of its own programs.** The mark that identifies a run's processes therefore does not find all of them, and `process.rs` also follows the process tree.
- **Codex keeps its MCP servers below a second process.** Codex 0.180.0 in a terminal starts another `codex` from `~/.codex/packages/app-server-daemon`, and that one starts `choreographer mcp`. Seen on macOS on 2026-12-31. Claude Code 2.1 starts its servers itself, and its process is called `claude`.
- **An installation replaces the program of a running daemon.** `cargo install` puts a new file at the same path. An agent that started after that got an MCP server of the new version, which the daemon refuses if `PROTOCOL` differs, so finished work could not be handed in. The daemon therefore copies its program to `program/choreographer` in its data directory when it starts, and uses only that for agents and in `turns/bin`. `own.rs` has the code. It is no hard link, because that would change if somebody overwrites the installed file in place. macOS accepts the signature of the copy. On APFS, it needs no space of its own until the original is replaced, and then as much as the program. Without the copy, for example on a full disk, the daemon uses the installed path and writes the reason to its log.
- **Agents inside a run cannot use the tools for connected agents.** `choreographer mcp` refuses to start when `CHOREOGRAPHER_RUN` is set. Codex does not pass this variable on to the user's MCP servers, so `agent/codex.rs` switches them off. The integration tests remove this variable, because a worker may run them. To start `choreographer mcp` without a role, a test must use `Setup::connected_agent`, or `Setup::connected_command` in the script of an agent. They put a shell named `claude` above it. Started directly, its nearest agent would be the one that runs the tests, and the daemon would refuse the decisions of all tests while it runs.
- **Start every program with `choreographer_client::start`**, also in tests. macOS cannot create a pipe that other programs do not inherit. The standard library marks it in a second step, and a program that another thread starts in between keeps the pipe open. Reading git's output then waited for an agent, while the agent waited for the daemon. `start.rs` therefore starts one program at a time, and Clippy rejects `spawn`, `output` and `status` of `Command`.
- **The end of a process says nothing about its last output.** Its last lines can still be in the pipe, or come between waiting in vain and asking whether it has ended. But a pipe is not always closed at the end either, because something that the process started may keep it open. `lines.rs` therefore asks the system how much is in the pipe after the end, and reads exactly that. Before this, a turn whose result came at that moment failed with “The agent ended without a result (exit status: 0)”, and the planner waited for the user.
- **macOS answers `EINVAL` when a timeout is set on a socket that the other side has closed.** During the greeting this means that the daemon has just ended, see `set_greeting_timeout`. A socket path that is too long gives the same kind of error, `InvalidInput`, but is a real error.

## Turns for heavy commands

Tried on 2026-12-28 with the real Claude Code 2.1.358 and codex-cli 0.180.0 on macOS, with a local server in place of the model. `turns.rs` has the code.

- **`flock` works in both sandboxes, also on files that can only be read.** Writing next to them is blocked. A command can see whether another process of its own command still exists, which the keeper of a turn needs.
- **Closing a file does not always end its lock.** A program that another thread starts at that moment has a copy of it until it runs. `Lock` in `turns.rs` therefore releases it explicitly.
- **Claude replaces `PATH` before each command** with the one from your shell settings. A directory that we put in front of it when we start Claude ends up behind yours, or is lost. The script in `CLAUDE_ENV_FILE` runs after that, so it puts ours in front. Your own script from `[workspace] env` runs first. If your Claude settings set this variable, ours may not run.
- **Codex starts a login shell**, which puts `/usr/bin` and Homebrew before our directory. Workers therefore get `allow_login_shell=false`. Their commands do not read `.zprofile`, but have the environment of the daemon.
- **Neither sandbox allows `nice`.** On macOS, `taskpolicy -c utility` works in Claude's sandbox, and it lowers the priority of all children from 31 to 20. We did not try it in the one of Codex. `background` is too much: on a busy computer such a command hardly ran.
- **Claude does not stop a command at the limit of its tool.** It moves it to the background, so a command can wait longer than that.
- **Some commands get no turn**: those that are not in the list, those that a shell function or an absolute path such as `/usr/bin/make` starts, and programs that `npx` or a script finds in directories of their own, unless the whole command is in the list. A script that is not in the list takes a turn for each heavy command in it.
- **Scripts such as `bin/check` have no entry in `PATH`.** For Claude they are shell functions, so `bash bin/check` is not noticed. For Codex there are none. There the worker is told to use `take-turn bin/check`. `timeout 110 bin/check` works with both.
- **A limit inside a script counts the wait**, as in `timeout 110 bash -c "cargo test"`. Directly in front of a benchmark it does not: `timeout 600 take-turn --alone x` becomes `take-turn --alone timeout 600 x`.
- **Ctrl+C reaches `take-turn --alone` and the benchmark**, because the terminal sends it to the whole group. So `take-turn` passes it on only if it did not come from the terminal, or if the benchmark has left the group, as `timeout` does. A second one makes some programs end without cleaning up.
- **A benchmark must inherit which signals are ignored**, for example by `nohup`. So `take-turn` registers its own handlers only after the start of the benchmark.

## Git and worktrees

- **Clone `target` before checking out files, and never share it.** Otherwise Cargo silently runs code from another worktree. See [decision 4](decisions/0004-worktrees-and-build-output.md).
- **`refs/choreographer/kept/` holds versions of approved work** that was adapted later. `git log --all` shows them. The commands in the history need them.
- **`refs/choreographer/reviewed/<work>` holds the version for which you last requested changes**, so that the next one can be compared with it. There is at most one for each piece of work. It is removed when the work is merged or cancelled.
- **Filters of git run more often**, such as those of Git LFS, because each comparison of a worker's files runs `git add` with an index of its own. Files of LFS go to the directory of the snapshots, and not to your repository.
- **The integration branch starts at your current commit**, whichever branch that is on. It is created when the planner or a worker first needs it.
- **Do not check out `choreographer/integration`.** Merges fail while it is checked out in a worktree, because its files would silently stay behind.
- **Your git hooks and commit signing are off** for commits and merges by the daemon. They can ask questions or refuse unfinished work.
- **`copy` and `clone` only take what git ignores.** Any other file under `copy` is an error, because a worker could commit a secret. Any other directory under `clone` is skipped without a message.
- **The size limit of a slot only counts directories under `clone`.** Other build output is neither counted nor cleared.
- **The files count more than the worker's report.** Research that changed a file is reviewed and merged like other changes.
- **A failed check does not block a merge if it had already failed in the review.** The reviewer accepted it. For the same reason it does not send work back when it is handed in again. Only if the work had a conflict in between is that forgotten, and the failure goes back to the worker once more.
- **The review of a merge commit shows only what differs from git's own result.**

## Settings and data

- **`choreographer.toml` is always read from your checkout**, never from a worktree. A worker's change to it has no effect until it is in your checkout.
- **Environment variables need your trust, like commands.** Variables such as `PATH` decide which program runs.
- **Never edit a released entry in `MIGRATIONS`** in `store.rs`. Add a new one.
- **Increase `PROTOCOL`** in `protocol.rs` when older programs could not read a message. `Hello` and `Welcome` must stay readable for every version.
- **Data is in `~/.local/share/choreographer`**, not in `~/Library/Application Support`, because some build tools cannot handle a space in the path.
- **`CHOREOGRAPHER_HOME` gives you a separate installation**, with its own daemon and `config.toml`. The path must be short, because macOS limits socket paths to 104 bytes.

## Terminals

`notify.rs` decides how each terminal is told that something needs the user. "Tried" means with Rex 1.0.1 and tmux 3.6a, without a window of Rex. The rest is from the documentation in December 2026.

| Terminal | Understands | We send |
| --- | --- | --- |
| Rex | [OSC 7501](https://www.superlogical.com/rex/docs/build/program-status), a status that lasts until it is cleared. OSC 9 and 777, and it also accepted 99. (Tried) | OSC 7501, `blocked` |
| kitty | [OSC 99](https://sw.kovidgoyal.net/kitty/desktop-notifications/), and OSC 9 as an older form | OSC 99 with `o=unfocused` |
| Ghostty | [OSC 9](https://ghostty.org/docs/vt/osc/9) and 777 | OSC 9 |
| tmux | The bell. It drops the others, unless they are wrapped and `allow-passthrough` is on, which it is not by default. (Tried) | OSC 9, wrapped, and the bell |

- **Rex gets no OSC 9**, because it could then notify twice. The status also marks the tab, and no `rex` command is needed.
- **Text for OSC 9 must not begin with a number and a semicolon.** That means something else, such as progress.
- **The focus is only reported when it changes** in Rex and tmux, not when we ask for the reports. Until the first change nobody knows whether the user looks, so we notify. Rex and kitty then decide themselves. Both Rex and tmux report the focus of a single pane, but tmux only with `focus-events on`, which is not the default.
- **Rex does not restore a saved title**, but tmux does. The title is therefore first set to the project's name, without the number.
- **`TERM_PROGRAM` decides, not `REX_BLOCK`.** Programs inherit `REX_BLOCK`, also in a tmux that runs in Rex.

`clipboard.rs` copies with OSC 52. Nothing here was tried with a window of these terminals.

| Terminal | Writing to the clipboard | Longest sequence |
| --- | --- | --- |
| kitty 0.49 | Allowed by default, see [`clipboard_control`](https://sw.kovidgoyal.net/kitty/conf/#opt-kitty.clipboard_control) | Splits OSC 52 after 256 KiB and puts the parts together (`vt-parser.c`). `clipboard_max_size` is 512 MB |
| Ghostty 1.4 | Allowed by default, see `clipboard-write` | 8 MiB (`osc.zig`) |
| Rex | Its documentation has a permission only for reading, and an event `terminal.clipboard_written` for writing. It uses the parser of Ghostty | Not documented |
| tmux | Only with `set-clipboard on`. The default `external` drops it | 1 MiB (`tmux.h`) |

- **An image on the clipboard does not arrive as a paste.** Terminals send an empty paste or nothing, so `arrival.rs` asks a program of the system, and only after `ctrl+v` or an empty paste. A file that is dragged arrives as its path, quoted or with escaped spaces.
- **`osascript` finds no clipboard in a sandbox**, such as the one of a worker. Tests never read the real clipboard.
- **`pbcopy` is not used**, also not on macOS. In a session on another machine it would reach the clipboard of that machine, and both ways together would write twice.
- **The limit is 100 KB**, which is 134 KB as a sequence, so no terminal gets it in parts or drops it.

`pointer.rs` sets the shape of the pointer with OSC 22. This is from the documentation in December 2026, and was not tried.

- **[kitty](https://sw.kovidgoyal.net/kitty/pointer-shapes/) has a shape for each screen**, and an empty name brings back the default one. So the shape is reset before the alternate screen is left. [Ghostty](https://ghostty.org/docs/vt/osc/22) does not document an empty name, so `default` is sent as well.
- **Terminals do not report that the pointer leaves the window.** The highlight stays until the terminal loses the focus, a key is pressed, or the pointer comes back.

`graphics.rs` shows images with the [graphics protocol of kitty](https://sw.kovidgoyal.net/kitty/graphics-protocol/) and Unicode placeholders. "Tried" means with a server of Rex 1.0.1 without a window, so nobody has seen a picture there. The rest is from the source code in December 2026.

| Terminal | Placeholders | The query for features (`e=T,U=1`) |
| --- | --- | --- |
| Rex 1.0.1 | Yes, with the code of Ghostty. (Tried) | An error about something else (Tried) |
| kitty | Since 0.28, and our query works since 0.31 at the latest | Since 0.50 |
| Ghostty | Yes, our query works in 1.3.1 and later | Not found in its source code |

- **A placement that must fail shows the support.** The query for features is too new. All three refuse a placeholder with a parent, with an error that says "virtual placement", before they look for the image. So nothing is stored.
- **Crossterm reports the answer as keys**, beginning with alt+_ and G. `Answers` in `answers.rs` takes them out again. Everything else that we send has `q=2`, so there are no more answers.
- **The color of the background** (OSC 11) comes back as keys as well, beginning with alt+]. Crossterm 0.29 cannot ask for it.
- **Terminals can announce a change between light and dark** (mode 2031), but crossterm 0.29 must not get that: after `CSI ? 997 ; 1 n`, it takes all keys up to the next `u` or `c` for the rest of the sequence. So we ask again when the window gets the focus.
- **The color of the text has only the lower 24 bits of the number of an image.** The upper 8 are a third mark in the cell, so the color of the underline stays free for the marks of links.
- **Clearing the screen keeps the images**, also after the size of the window has changed. They have to be deleted by their numbers. Each screen of kitty has its own, so this happens before the alternate screen is left.
- **Raw pixels with zlib (`o=z`) are safer than PNG.** Ghostty decodes zlib itself, but PNG only if the program around it brings a decoder. Rex 1.0.1 takes pixels with zlib: one of 3680 to 3332 pixels, which is 1.75 MB when it is sent, was there after 9 ms. (Tried, also without a window. PNG was not tried.)
- **Nothing about other pictures may come between the parts of one picture.** kitty stops loading it when a picture is deleted. Ghostty goes on, and takes the next picture for the rest of the one that was cut off. So `picture.rs` holds other commands back until the last part is sent, and `Used::end` first ends a picture that is not complete.
- **A picture under a number that is visible must not be replaced**, because its place would be empty until all parts are there. The graph has two numbers and uses them in turn.
- **Tmux takes the query for a title**, so it is not sent there.
- **A swipe on a trackpad sends hundreds of steps of the wheel, also after the fingers have left it.** If each is drawn, a key waits behind all of them. `wheel.rs` handles equal steps that wait together, so there may be no drawing between two steps. What a step needs to know from drawing, such as which lines of a diff are higher than the screen, has to be found out in another way (`look_around`), or `most_steps` has to say 1.

`own_editor.rs` and `lib.rs` give the terminal to the user's own editor and take it back.

- **`event::read` of crossterm 0.29 cannot be interrupted** without its feature `event-stream`. It returns for SIGWINCH, though, also if the size is the same. So the process sends that signal to itself, and the thread that reads the terminal stops without polling.
- **The mouse, or a key, can still be on its way when we stop asking for it.** The position of the cursor is asked for as the last thing, because its answer comes behind everything else. All keys before it belong to the text box.
- **`ctrl+c` in an editor also reaches us** if the editor or its shell does not use raw mode. A signal that is ignored stays ignored in the editor, but one with a handler does not. So there is a handler that does nothing while the editor is open.
- **`Terminal::clear` of ratatui 0.30 asks for the position of the cursor**, which takes keys away from the reader. A new `Terminal` draws everything as well.

## Headless Chrome

What `bin/try-web` found with Chrome 159 on macOS:

- **It leaves a directory in the temporary directory after each run**, and ignores `TMPDIR`. `MAC_CHROMIUM_TMPDIR` moves it. The path has to be short, because it contains a socket.
- **Its offline mode does not end an answer that has begun**, such as the live connection of the page. `bin/try-web` cuts the connection itself.
- **`--remote-debugging-pipe` needs no port**, and Chrome ends when the program at the other end is gone, also after `kill -9`.
- **`--host-resolver-rules` can lead `localhost:1234` to another port**, and the page keeps its address, which our server checks.
- **`Page.navigate` loads nothing if only the part behind `#` changes.** So `bin/try-web` opens an empty page in between, to get what a link from elsewhere shows.
- **Our worker never runs on `localhost`**, see `worker.ts`, so the copy for a computer that cannot be reached is not there.
- **A command in `sandbox.excludedCommands` of Claude Code stays in the sandbox if it has a heredoc, a redirection to a file, `cd`, or a pipe to a command that is not listed.** So give `bin/try-web` a file with steps, and nothing around it.

## Chrome and the page

- **After a modal dialog has closed, an element can become inert again**, when an animation of a script starts on it later. Then no tap arrives there and it takes no focus, but `inert`, `pointer-events` and all computed styles look right. It lasts until a style of the element changes. Found with Chrome 159, in up to 9 % of the tries on a page with two boxes and a dialog, and more often after garbage collection, so it seems random. It does not happen if the element has another style while the dialog is open, so `places.module.css` has a rule with `interactivity: inert` for that time.

## termgrab

What `bin/screenshots` found with termgrab 0.1.0 and Kitty 0.49.1:

- **It only warns about a missing font and takes another one**, so the script looks for the font first. With the name of the family, Kitty takes the normal width, also if "Extended" is installed.
- **Kitty takes the semi-bold letters of this font for bold ones**, so the script names the bold ones in a configuration of its own. `get_font_files` in `kitty.fonts.common`, called with `kitty +runpy`, tells which files it takes.
- **Images can arrive later than the text around them**, and termgrab only waits for text. The TUI leaves their place free until the terminal has them. So the script waits for the placeholder U+10EEEE, which is text on the screen.
- **An image can still be missing in the first screenshot**, without an error: in 2 of 10 tries with the graph. The cause is in termgrab or Kitty and not known. Look at `docs/graph.png` and `docs/review.png` after each run, and run the script again if their images are missing.
- **The TUI sees a real Kitty without the focus**, which shows desktop notifications. The sample project turns them off.
- **The strip around the cells has the color of the cells next to it**, so the theme of the terminal is not visible.
- **Sizes are in points.** On a display that is not Retina, the pictures have half as many pixels in each direction.

## Tests

- **`write` in the script of a fake planner streams a message** word by word, and `begin_text` and `piece` send single pieces.
- **The description of a task is the script** that the [fake agents](../crates/choreographer/tests/support/fake-agent) play. The planner and reviewers play files instead.
- **Up to three workers run the tests at the same time**, next to builds. A test must therefore not depend on how fast something is:
  - **Set the time** where code measures it, such as `clock` and `caution` in the TUI's `App`. Do not draw twice and compare if the screen contains a time.
  - **Wait for an event.** `happens` asks the daemon again when it announces a change, `happens_or` also explains a timeout, and `eventually` waits for files and processes. Do not sleep and hope. Their limit is long, because it only matters when something is broken.
  - **Lock the file `waiting` of the run** if `idle_minutes` is short, and release it only for the silence that the test is about. The daemon then does not count the time. Otherwise it stops an agent that only starts slowly, before its first line.
  - **Let a client that follows events read all the time**, in a thread if necessary. The socket only has room for a few events, and the daemon disconnects a client that takes nothing for 5 seconds.
  - **Start a copied program once before it counts**, such as with `--version`. macOS checks a new file at its first start, which took over a second for ours. A client only waits 10 seconds for the daemon.
  - **Count work instead of measuring time**, such as how many blocks were formatted.
- **Do not copy programs or executable scripts in a test, link them.** macOS checks each new file at its first start, and does so one after the other for the whole computer. On 2026-12-31 this took about 2 seconds for our program and up to half a second for a script of two lines, while a link to a file that has already run started at once. The copy that each test made was most of the time of `workers.rs`, although the processors had little to do. `Setup` therefore links the program to where the daemon keeps its copy, and `fake_agents` links the agents. Never write to a link, because that changes the original. Files that are only read, such as `fake-agent`, can be copied.
- **Starting programs is what costs the rest of the time** in the integration tests, mostly git and `ps`. The computer starts about 430 small programs per second, however many tests run at once. Opening a project starts git, so do not ask in a loop, and let `happens_after` ask only after events that can decide the check. In the fake agents, use what the shell can do itself, such as `${0%/*}` instead of `dirname`. `at_once` runs the cases of a long test side by side.
- **A check that waits needs `INTERRUPTIBLE`.** A shell that waits for a program ignores an interrupt, and the daemon only kills it after 10 seconds.
- **A few libraries are optimized in `Cargo.toml`**, because the TUI tests draw thousands of screens. All of them would double the time of a clean build.
