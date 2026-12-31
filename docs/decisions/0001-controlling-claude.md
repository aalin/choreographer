# 1. Controlling Claude Code

Tested on 2026-12-28 with Claude Code 2.1.358, model `haiku`, on macOS with a normal claude.ai login. To repeat it:

```sh
cargo run -p choreographer-daemon --example claude_spike -- <empty-dir>
```

## Decision

Run `claude -p` with stream-json in both directions and our own `--session-id`. Give it our MCP server through `--mcp-config`. Continue a session with `--resume`.

```sh
claude -p --verbose --input-format stream-json --output-format stream-json \
  --permission-mode auto --permission-prompts none \
  --strict-mcp-config --mcp-config '<json>' \
  --allowedTools 'mcp__<server>__<tool>,...' --session-id <uuid>
```

## Findings

- **Input** is one JSON line per message: `{"type":"user","message":{"role":"user","content":"..."}}`. Close stdin after the `result` event, and the process exits.
- **A question can end the turn.** The agent called `ask_question` and stopped. Our answer, sent to a resumed session, reached the next tool call.
- **The session ID stays the same** after a resume, so one ID identifies the whole conversation.
- **Every way of stopping a running tool call could be resumed**, and the agent still knew what came before:

  | Method | Process | `result` event |
  |---|---|---|
  | `interrupt` control message | keeps running and accepts new messages | `error_during_execution` |
  | SIGINT | exits with 0 in about 1 s | `error_during_execution` |
  | SIGTERM | exits with 143 in about 1 s | none |

  Exit code 0 does not mean success. Only a `result` with subtype `success` does. The control message is what the Agent SDK uses, but the CLI documentation does not describe it, so SIGINT is the fallback.
- **One process can have several turns**, each from a `system` event with subtype `init` to a `result`. If a command was still running in the background when a session ended, the next `--resume` begins with an empty turn about it, and the real turn follows at once. The last `result` counts. An agent that stays open for 10 seconds after it (`finish_seconds`) is stopped. After `submit_work`, `ask_question` or `submit_review`, further turns do not extend this time.
- **Auto mode works unattended.** It wrote files and ran commands without prompts.
- **Denied actions are listed** in `permission_denials` on the `result` event, with the tool and its input. The agent also sees the denial and carries on, so the turn still ends with `success`.
- **`total_cost_usd` covers the whole session**, not only the run. In 14 resumed runs of one session it only grew, up to $3.07, while `usage` covered the single run. The [documentation](https://code.claude.com/docs/en/agent-sdk/cost-tracking) confirms this since version 2.1.277. Before that, each run started at zero. The totals are saved when the process exits normally, so the cost of a killed run is probably lost. `--max-budget-usd` still counts only the current run.
- **`rate_limit_event`** reports the use of each limit window and when it resets. It comes during a run, and any part of it can be missing. The daemon stores the newest report of each window, and the TUI shows what is left. It is as old as the last turn, and other programs use the same limits. If its `status` is `rejected` and `isUsingOverage` is not true, nothing new starts with Claude until `resetsAt`. A run that then ends with `api_error_type` `rate_limit_error` continues after that.
- **The size of the context** is the sum of `input_tokens`, `cache_read_input_tokens` and `cache_creation_input_tokens` in `message.usage` of an `assistant` event. The `usage` of the `result` event adds up all steps, so it says nothing about the size. Subagents have a context of their own, and placeholders report zeros.
- **The model** is in `model` of the `init` event and in `message.model` of every `assistant` event. If it changes during a run, only the later messages show it. We ignore messages with a `parent_tool_use_id`, which come from subagents, placeholders such as `<synthetic>`, and an option such as `[1m]` at the end.
- **Results of tools** come in `user` events. A block `tool_result` has the ID of its call and the text for the model, as a string or a list of blocks. Next to the message, `tool_use_result` says more, in a form of its own for each tool: `stdout` and `stderr`, `structuredPatch` with line numbers, or `numLines`. After a failure it is only a string. Claude Code does not document this, so every field is optional for us, and without it we show the text for the model. A new file has no patch, so its lines have no numbers.
- **Events of subagents** have the call that started them in `parent_tool_use_id`.
- **`--include-partial-messages` reports a message while it is written.** Each event of the API is a line with the type `stream_event`, with the original in `event` and a `parent_tool_use_id`. We use it only for the planner. Tried with version 2.1.358, once until the end and once with a SIGINT. The [documentation](https://code.claude.com/docs/en/agent-sdk/streaming-output) describes the same order:
  - `message_start`, and for each block `content_block_start`, pieces in `content_block_delta`, the whole block as an `assistant` event, and then `content_block_stop`. At the end come `message_delta` with the `stop_reason`, and `message_stop`. Text has the type `text_delta`. Thoughts and the input of tools have other types.
  - **After an interruption, the text so far comes as a normal `assistant` event.** Only the `message_delta` after it, whose `stop_reason` is `null`, says that it is not complete. We did not try a SIGTERM. The daemon keeps the pieces if no whole message comes.
  - A line has about 400 bytes for a few words, so we do not keep these.
  - Subagents report no pieces, according to the documentation. It does not say whether an answer begins with a new `message_start` when a request is repeated. We expect it, and then drop the text so far. The whole message is right in any case.
- **`Read(//absolute/path)` in `--allowedTools` allows a file outside of the worktree**, with two slashes for an absolute path. Workers and reviewers get one rule for each image of their task, and the planner one for the images of its project. Tried once with version 2.1.358 and `--permission-mode auto`: Claude opened the image. We do not use `--add-dir`, which would also let workers write there.
- **These rules are not a barrier.** In the same turn, Claude also opened an image that no rule named. In `auto` mode an agent can read most files of the user, with or without images. The rules only make sure that it can open its own.
- **Your hooks and settings apply** to workers, because they run with your normal configuration. Those of the repository do not, see [below](#settings-of-a-repository).

## Settings of a repository

Tried on 2026-12-31 with version 2.1.358, in a worktree of a test repository, with a `CLAUDE_CONFIG_DIR` of its own and a local server in place of the model. The hooks only wrote a file.

| In the repository | Never trusted | Trusted |
|---|---|---|
| Hooks in `.claude/settings.json` | run | run |
| `env` | applies | not tried |
| `apiKeyHelper` | runs, and its key is used if there is no `ANTHROPIC_API_KEY` | runs |
| Hooks in a skill | run when the skill is used | not tried |
| Hooks of a plugin that the settings enable | do not run | run |
| `permissions.allow` | ignored, with a warning | not tried |
| `.mcp.json` | not started, because of `--strict-mcp-config` | not started |

- **The role makes no difference.** With `--tools Read,Grep,Glob`, the hooks ran too.
- **A worktree makes no difference.** `settings.json` comes from the worktree. `settings.local.json` comes from the worktree or from the main checkout, and so does trust.
- **`--setting-sources user` leaves out all of this**, and `user,local` keeps `settings.local.json`. Your own settings, `CLAUDE.md`, skills, `ANTHROPIC_API_KEY` and login keep working. The login was checked with one real run.
- **It also leaves out the repository's `CLAUDE.md`, rules, skills, commands and agents.** `--add-dir <worktree>` with `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1` brings back `CLAUDE.md`, `.claude/CLAUDE.md`, imported files and rules, also in a resumed session, and no hooks. It does not bring back `AGENTS.md`, skills, or the `CLAUDE.md` of a directory below, so our instructions name these.
- **`--plugin-dir .claude` would bring back the skills**, but as a plugin, which can have hooks.
- **We only do this if there is something to leave out**: anything in `.claude` that we do not know as harmless, or a skill, command or agent with hooks, servers or embedded commands. A skill's `allowed-tools` alone does not count. It runs nothing, but Claude then needs no permission for these tools while it uses the skill.
- **Not tried:** a command embedded in a skill that really runs. In our test the permission check refused it.

## Consequences

- **Deny rules are not a safety boundary.** A rule for `git push` blocked `git push`, but not `git -C <dir> push`, which the agent chose by itself. Pushing must be prevented in another way, for example with a git configuration for workers in which push URLs are invalid.
- The process must be able to write to `~/.claude`. Without that a session runs normally, but cannot be resumed.
- The cost of a run is the difference to the previous total of its session. The daemon stores the session of each run for this. A total that is lower than the previous one counts from zero.
- Remove `CLAUDE*` variables from the environment, so that a daemon started from a Claude session does not pass them on.
- A message to a running worker interrupts the turn with SIGINT and continues with `--resume`. Standard input still gets one prompt as text and is then closed. We did not test when Claude reads a message that arrives there during a turn.
