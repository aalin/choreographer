# Use Choreographer from your own agents

`choreographer mcp` is an MCP server. With it, a Claude Code or Codex session of yours can explain a project's plan, propose changes, and control the work.

## Setup

Claude Code, for all your projects:

```sh
claude mcp add --scope user choreographer -- choreographer mcp
```

Codex:

```sh
codex mcp add choreographer -- choreographer mcp
```

`choreographer` must be on your `PATH`. Otherwise use its full path.

## Tools

All tools use the project in the current directory, unless the agent passes another `project`.

| Tool | Effect |
|---|---|
| `list_projects` | Lists the known projects and their state |
| `read_plan`, `read_task`, `read_history` | Read the graph, one task with its work, and the changes to the graph. Of finished tasks, `read_plan` only gives the numbers, unless `all` is true. It leaves out fields without a value. `read_history` is described below |
| `search` | Finds what was written in the project: the conversation, instructions, questions, reviews, summaries and the log. It returns the best passages with their kind, task and date |
| `change_plan` | Changes the graph, also the order in which tasks start, which are on hold, and which one worker does together as a group (`group_tasks`, `ungroup_tasks`). `read_plan` lists them in this order |
| `tell_planner`, `read_conversation` | Write to the planner, and read its answers |
| `read_work` | Shows the state of an assignment with the steps and notes of its worker, and what the worker did: its messages and calls in short, without their results |
| `pause_project` | Starts nothing new. Current runs finish |
| `resume_project` | Allows new work after a pause or a stop |
| `stop_project` | Ends the running processes and keeps their work. The project starts again when you open it or it is resumed |
| `cancel_work` | Gives up an assignment, and stops its worker if it is running. The task is open again, without a specification, and so are all tasks of a group, which is dissolved |
| `retry_work` | Continues an assignment that failed |

`read_work`, `cancel_work` and `retry_work` take the number of an assignment, not of a task. `read_task` shows it as the `id` in `work`.

If a worker had to show its approach first, `work` in `read_task` has the newest version as `approach`, with its questions, your answers, your comment and its state: `waiting`, `approved` or `commented`. Only you can approve it or comment on it.

`read_history` returns the newest 20 revisions, the newest first, and at most about 20,000 characters. If older ones are left out, `more` in the answer says with which number to go on. Long texts such as specifications are replaced by their length, and `read_task` has them. The parameters can be combined:

- `since`: only revisions after this number, to see what has changed.
- `before`: only revisions before this number, to go further back.
- `task`: only revisions with an edit about this task, including the one that added it.

## Limits

- Images are only those that you added in the TUI. `set_images` in `change_plan` replaces the images of a task by their numbers and needs no approval. An agent cannot add a file by its path. `read_task` lists the images of a task with number, name and path.
- Changes follow the same rules as those of the planner. New, removed and reworded tasks wait until you accept them in the TUI. An agent cannot accept them, because Choreographer could not tell your decision from the agent's.
- The history shows that a change came from a connected agent. The project's log does the same when an agent pauses, resumes or stops the project, or cancels or retries work.
- An agent can only cancel or retry work of the project that it names. Work that is done or cancelled cannot be cancelled, and only failed work can be retried.
- A connected agent does not count as a client. Work only starts while the project is open in the TUI, also after `resume_project` and `retry_work`.
- Agents that Choreographer runs cannot use these tools, even if they are in your global settings.
