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
- **Auto mode works unattended.** It wrote files and ran commands without prompts.
- **Denied actions are listed** in `permission_denials` on the `result` event, with the tool and its input. The agent also sees the denial and carries on, so the turn still ends with `success`.
- **`rate_limit_event`** reports the use of each limit window and when it resets. The scheduler can use this in Milestone 5.
- **Your hooks and settings apply** to workers, because they run with your normal configuration.

## Consequences

- **Deny rules are not a safety boundary.** A rule for `git push` blocked `git push`, but not `git -C <dir> push`, which the agent chose by itself. Pushing must be prevented in another way, for example with a git configuration for workers in which push URLs are invalid.
- The process must be able to write to `~/.claude`. Without that a session runs normally, but cannot be resumed.
- Remove `CLAUDE*` variables from the environment, so that a daemon started from a Claude session does not pass them on.
