# 2. Controlling Codex

Tested on 2026-12-28 with codex-cli 0.180.0 on macOS, logged in with ChatGPT.

## Decision

Build the first Codex adapter on `codex exec --json` and `codex exec resume`. It supports the same loop as Claude. We don't need interrupting without exit or steering, which are the main advantages of `codex app-server`, and the CLI still labels that command experimental.

```sh
codex exec --json -s workspace-write -C <worktree> \
  -c 'mcp_servers.choreographer={command="...",args=["..."],default_tools_approval_mode="approve"}' \
  '<prompt>' < /dev/null

# Run in the worktree
codex exec resume --json -c '<same MCP setting>' <thread-id> '<prompt>' < /dev/null
```

## Findings

- **MCP servers can be set for a single run** with `-c`. With `default_tools_approval_mode="approve"`, our tools ran without a prompt.
- **A question can end the turn**, and the answer reaches the resumed session.
- **We cannot choose the session ID.** Codex reports it in the first event, `thread.started`. A crash before that event means starting over.
- **The `workspace-write` sandbox allowed everything we tried in a worktree**: editing, running a test script, and `git add` and `git commit`, although the worktree's git metadata lies outside the worktree.
- **SIGINT and SIGTERM** both ended the process with exit code 1 and without a closing `turn.*` event. Both sessions could be resumed and still knew what came before.
- **Your own Codex configuration applies**, including MCP servers. One of them was still starting and was left out of the turn, with a warning on stderr.
- The help text calls `-c` deprecated for legacy configuration keys. We must watch this.

## Not tested

- `codex app-server` itself. We only confirmed that it can generate a schema of its protocol.
- Network access inside the sandbox, and what a blocked action looks like in the events.

Both have to be checked when the Codex adapter is built.
