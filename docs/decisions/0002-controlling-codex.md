# 2. Controlling Codex

Tested on 2026-12-28 with codex-cli 0.180.0 on macOS, logged in with ChatGPT.

## Decision

Build the first Codex adapter on `codex exec --json` and `codex exec resume`. It supports the same loop as Claude. We don't need interrupting without exit or steering, which are the main advantages of `codex app-server`, and the CLI still labels that command experimental.

```sh
# Both run in the worktree and read the prompt from standard input
codex exec --json --disable plugins --disable apps <settings> -
codex exec resume --json --disable plugins --disable apps <settings> <thread-id> -
```

The settings are the same for both, because a resumed session does not keep them:

```sh
-c 'sandbox_mode="workspace-write"'     # read-only and --ignore-rules for reviewers and the planner, read-only also for a worker before its approach is approved
-c 'approval_policy="never"'
-c 'developer_instructions="..."'
-c 'mcp_servers={choreographer_run={command="...",args=["mcp","worker"],env_vars=["CHOREOGRAPHER_RUN_TOKEN","CHOREOGRAPHER_RUN"],default_tools_approval_mode="approve",required=true},<other>={enabled=false}}'
-c 'shell_environment_policy.set={...}'
-c 'shell_environment_policy.include_only=[]'
```

## Findings

- **MCP servers can be set for a single run** with `-c`. With `default_tools_approval_mode="approve"`, our tools ran without a prompt.
- **A question can end the turn**, and the answer reaches the resumed session.
- **We cannot choose the session ID.** Codex reports it in the first event, `thread.started`. A crash before that event means starting over.
- **The `workspace-write` sandbox allowed editing and running a test script in a worktree.** `git add` and `git commit` worked too in this test, but see below.
- **SIGINT and SIGTERM** both ended the process with exit code 1 and without a closing `turn.*` event. Both sessions could be resumed and still knew what came before.
  A message to a running worker therefore interrupts the turn and continues with `codex exec resume`.
- **Your own Codex configuration applies**, including MCP servers. One of them was still starting and was left out of the turn, with a warning on stderr.
- The help text calls `-c` deprecated for legacy configuration keys. We must watch this.

## Findings from building the adapter

Also with codex-cli 0.180.0, on the same day. Most of these tests used the real CLI with a temporary `CODEX_HOME` and a local server in place of the model, so they cost nothing. One real task ran through the daemon.

Sandbox:

- **A resumed session falls back to `read-only`**, even if it started with `workspace-write`. `resume` has no `-s`, so we pass `sandbox_mode` as a setting in every turn.
- **There is no network** in `workspace-write` or `read-only`. A command fails with an ordinary error such as `Could not resolve host`, and nothing in the events says that the sandbox is the reason.
- **`git add` fails in our worktrees**, because the git metadata is outside the worktree. It only works if the repository is in a temporary directory, which the sandbox allows. Workers do not need it, because the daemon makes the commits.
- **MCP servers run outside the sandbox.** Ours can reach the daemon and write files with `read-only` too.
- **The user's `.rules` files can lift the sandbox.** A rule that allows `touch` let a `read-only` session create a file. Reviewers and the planner therefore ignore rules. For workers they apply, like Claude's own settings do.

Blocked actions in the events:

- **A blocked command** ends with the status `failed` and the output `Command denied by sandbox`. We report it as denied. The output of the rest of the script is lost.
- **A request to leave the sandbox, and an edit outside the project**, are refused without any event. They only appear on stderr, so we do not report them. The agent sees the refusal.
- **The worker asks.** In the real task it called `ask_question` after a blocked command and ended its turn. The answer reached the same session.

Tools and environment:

- **Codex passes only the variables in `env_vars` to an MCP server.** The run's token can therefore stay out of the command line. But `choreographer mcp` from the user's own settings would not see `CHOREOGRAPHER_RUN`, and would give a worker the tools for connected agents.
- **So we switch all other MCP servers off.** `codex mcp list --json` names them before each turn. Servers of plugins cannot be switched off this way (`invalid transport`), so plugins and apps are off as a whole.
- **Settings for a server are merged** with an entry of the same name. Ours has a name of its own, `choreographer_run`.
- **With `required=true` a turn does not start without our tools.** It fails with a clear message instead.
- **`shell_environment_policy` can remove variables from commands**, and with them the protection against pushing. `set` restores them, unless `include_only` is used, so we empty that list. By default commands get everything, so we also blank the token there.

<a id="settings-of-a-repository"></a>Settings of a repository, tried on 2026-12-31 with a `CODEX_HOME` of its own and a local server in place of the model:

- **Without trust, nothing in `.codex` applies**: no settings, hooks or MCP servers. `AGENTS.md` and `.agents/skills` do. `codex exec` does not ask, and only warns.
- **With trust, settings and MCP servers apply.** Trust in the main checkout also counts for its worktrees. Hooks need a second trust, for their exact content, and were skipped without it. In a worktree, `hooks.json` was read from the main checkout.
- **`-c projects={"<path>"={trust_level="untrusted"}}` takes the trust away for one turn**, also when resuming. It even stopped hooks with `--dangerously-bypass-hook-trust`, and your own hooks still ran. We pass it for the worktree and the main checkout, but only if the repository has a `.codex`.
- **Codex then also ignores `AGENTS.md`**, unlike without a decision about trust. Our instructions tell the agent to read it. Skills stay.
- `codex mcp list` gets the same setting. Otherwise we would switch off a server that the turn does not know.

Images:

- **`--image=<file>` attaches an image** to `codex exec` and `codex exec resume`, once for each file. The form with `=` matters: with a space, the option also takes the arguments after it, such as the session. We found this in the help text, and tests with a scripted agent check the command. No real turn was tried.
- The prompt also names the paths, because both sandbox modes can read files outside of the worktree. An agent can therefore read other files, too.

Model and effort, tried on 2026-12-29 with codex-cli 0.180.0, first without a login, then with three short real turns:

- **`--effort <LEVEL>` sets the effort** for `codex exec` and `codex exec resume`. `-c model_reasoning_effort=...` works too, but prints a warning that it is deprecated.
- **Codex does not check the value.** With `--effort banana` the turn starts and only the API refuses it, with `[ReasoningEffortParam] [reasoning.effort] [invalid_enum_value] Invalid value: 'banana'` and a list of values. Our settings therefore check it before.
- **The valid values depend on the model.** `codex debug models --bundled` lists them: `low`, `medium`, `high` and `xhigh` for all, `max` and `ultra` for most, and `persistent` for one. We accept all of these. The API also names `none` and `minimal`, which no listed model has, but not `ultra` and `persistent`. We tried only `low` in a real turn.
- **A model that does not exist is only noticed by the API.** Codex first gives a warning about missing metadata as an item of type `error`, and then ends the turn with `turn.failed` and `The 'no-such-model' model is not supported when using Codex with a ChatGPT account.` The text can differ with an API key, so we look for the name of the model in the error and keep Codex's own words.

Turns:

- **An `error` event is not the end.** Codex sends it while it reconnects. Only `turn.completed` and `turn.failed` end a turn.
- **An unknown session** ends with exit code 1 and `no rollout found for thread id` on stderr.
- **The model is not reported** in any event that we recorded, so clients show none.
- **Changed files have no diff.** `file_change` has only paths and whether a file was added, changed or deleted. The daemon compares the files itself and shows a diff. Commands have their output and exit code, but not when they began, so the times are ours.
- **The size of the context is not reported.** Only `turn.completed` has `usage`, and none of its fields is the size after the last step. A planner that uses Codex therefore keeps its session.
- **`usage` covers the whole session**, also after `resume`. This and the next sentences come from the source code of 0.180.0 and the main branch in December 2026, not from an experiment. `input_tokens` includes `cached_input_tokens` and `cache_write_input_tokens`, and `output_tokens` includes `reasoning_output_tokens`. `turn.failed` has no `usage`, so its tokens are in the sum of the next turn. If Codex shortens the context, it can start to count from zero during a turn. Then the turn reports the sum before that and what followed, so the next run can get some tokens twice.
- **A reached usage limit has no structured form that we know of.** `turn.failed` only has a `message`, so such a run fails like any other. We have not seen a real one.
- **There is no cost**, only tokens. `cost_usd` in `[limits]` has no effect, and the usage of these runs is shown as unknown.

## Not tested

- `codex app-server` itself. We only confirmed that it can generate a schema of its protocol.
