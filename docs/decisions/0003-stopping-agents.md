# 3. Stopping agents and their commands

Tested on 2026-12-28 with Claude Code 2.1.358 and codex-cli 0.180.0 on macOS, while each agent was running `sleep` in its shell tool.

## Findings

- Both CLIs start shell commands in **a new session and process group**. A signal to the agent's process group does not reach them.
- In all four tests (SIGINT and SIGKILL, for each CLI) the command was gone three seconds after the signal.
- We did not test commands that detach on purpose, such as a development server started with `nohup`.

## Decision

- Start each agent in its own process group, but do not rely on the group to clean up.
- Before stopping an agent, record all of its descendants. Send SIGINT to the agent, wait, then terminate whatever is left of that list.
- Save the process ID and start time of the agent, so that a restarted daemon can recognise it safely.
- A process that detached and lost its parent cannot be found this way. Mark each run in its environment, and look for that mark when a slot is cleaned.
- If supervising an agent fails, for example because the disk is full, stop it at once: record its processes, kill its group, then terminate the rest of that list. Killing the group works without `ps`, but processes that detached can then go on, which is logged.
