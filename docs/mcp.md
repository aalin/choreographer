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

## Let an agent supervise a project

An agent can follow a project while you do something else. It waits for a question, looks at the task and the code, answers or recommends, and waits again until the work is finished.

### What you write to it

Start Claude Code or Codex in the project, and write for example:

> Supervise this project with the tools of choreographer until all work that runs now is finished. Begin with everything that waits already, and then wait for events and look at each new one. Read a question, its task and the code before you decide. Answer questions with `answer_question` and decide about approaches with `decide_approach`. Review finished work with `read_task`, `read_changes`, `read_files` and `read_checks`, and then use `decide_work`. If you are told that a permission is missing, use `recommend` instead. For finished work, that needs a permission too: if it is also missing, leave the review to me and tell me here what you would decide. Leave plan changes to me. At the end, say what you decided and what waits for me.

Say when it should stop, and what you want to decide yourself. An agent cannot see which permissions it has. So do not write “if you have my permission”: Codex then only recommended in our try, although it had one.

Keep the project open in the TUI or the web app. A waiting agent does not do that, and without it no new work starts.

### What it does

| Step | Tool | Permission |
|---|---|---|
| See where the project stands, and what waits already | `read_overview`, `read_questions` | none |
| Wait, the first time without a cursor | `wait_for_events` | none |
| Look at the question, approach or work that the answer names | `read_questions`, `read_task`, `read_changes`, `read_files`, `read_checks` | none |
| Recommend an answer, and you decide | `recommend` | none |
| Answer a question | `answer_question` | `answer_worker_questions`, `answer_planner_questions` or `answer_idea_questions` |
| Decide about an approach | `decide_approach` | `approve_approaches` |
| Recommend a decision about finished work | `recommend` | `recommend_work_decisions` |
| Send finished work back, or approve it | `decide_work` | `request_work_changes`, `approve_work` |
| Give a worker advice | `message_worker` | `message_workers` |
| Continue failed work, or give work up | `retry_work`, `cancel_work` | `retry_and_cancel_work` |
| Wait again, with the cursor of the last answer. What has happened since then is returned at once | `wait_for_events` | none |

You accept plan changes yourself, and you review finished work unless you permit the agent to do it. In our try, both agents retried failed work without being asked, which costs tokens. So `retry_work` and `cancel_work` need a permission. If you give it, write when the agent should use them.

### Permissions

Ask for what the agent may do in `choreographer.toml`, for example to answer and advise workers, and to retry or cancel their work:

```toml
[mcp]
answer_worker_questions = true
message_workers = true
retry_and_cancel_work = true
```

Then press `E` in the TUI and confirm each one. Without this, the agent can still read, wait, and recommend answers and decisions about approaches. `E` also shows what connected agents decided for you.

### Settings that let it wait

An agent that asks you before every call cannot work alone. Allow its tools, but note that this includes `stop_project`, which needs no permission.

Claude Code, in `~/.claude/settings.json`. Its time limit is long enough:

```json
{ "permissions": { "allow": ["mcp__choreographer"] } }
```

Codex, in `~/.codex/config.toml`. The time limit is only necessary for waits that are longer than the default of 50 seconds:

```toml
[mcp_servers.choreographer]
command = "choreographer"
args = ["mcp"]
default_tools_approval_mode = "approve"
tool_timeout_sec = 660
```

[Events, and waiting for them](#events-and-waiting-for-them) has the time limits and the kinds of events.

### Tasks and dependencies

There are no separate tools for these:

- **Propose tasks:** `change_plan` with `add_task`. The agent reads the plan with `read_plan` first and passes its `revision`. New tasks wait until you accept them in the TUI or the web app.
- **Show dependencies:** `read_plan` gives `depends_on` for each task, without those that are finished. With `all`, it gives everything. `change_plan` with `set_dependencies` changes them at once, without your approval.

## Tools

All tools except `list_projects` use the project in the current directory, unless the agent passes another `project`. `list_projects` lists all known projects and takes no `project`.

| Tool | Effect |
|---|---|
| `list_projects` | Lists the known projects and their state |
| `read_plan`, `read_task`, `read_history` | Read the graph, one task with its work, and the changes to the graph. Of finished tasks, `read_plan` only gives the numbers, unless `all` is true. It leaves out fields without a value. `read_history` is described below |
| `read_overview` | Says in one short answer where the project stands: whether work can start, the milestones, what is worked on, what waits for whom, what is blocked or has failed, and what happened last |
| `search` | Finds what was written in the project: the conversation, instructions, questions, reviews, summaries and the log. It returns the best passages with their kind, task and date |
| `read_documentation` | Looks up how Choreographer works and is set up, in its README, in `docs/tui.md`, in `docs/web.md`, in `docs/settings.md` and in this document. With `words`, it returns the best passages in short form, each with a number. With this number as `passage`, it returns that one in full, and with neither all headings |
| `read_settings` | Shows the settings that apply to the project now, each with its value and its source: `choreographer.toml`, `config.toml` or the default. It also shows the provider, model and effort of each role, where both files are, mistakes in them, and which commands you have not trusted yet. Of `workspace.env`, it only shows the names. It changes nothing |
| `change_plan` | Changes the graph, also the order in which tasks start, which are on hold, and which one worker does together as a group (`group_tasks`, `ungroup_tasks`). `read_plan` lists them in this order. `because_of` names the findings or decisions of workers that are behind the change |
| `tell_planner`, `read_conversation` | Write to the planner, and read its answers |
| `read_work` | Shows the state of an assignment with the steps and notes of its worker, and what the worker did: its messages and calls in short, without their results |
| `read_changes` | Lists the files that an assignment has changed, or returns the diffs of the `files` that the agent names. This also works while the work is unfinished |
| `read_checks` | Shows the latest results of the commands in `[checks]` for an assignment, with the output of those that failed |
| `read_files` | Reads files, or only the lines from `from_line` to `to_line`, and lists directories. It reads the integration branch, or the files of an assignment |
| `read_questions` | Shows the questions and approaches that wait for a decision, and on request those that are settled |
| `read_decisions` | Shows what connected agents have decided, the newest first |
| `list_ideas`, `read_idea` | List the ideas of the project, and read one with its draft, decisions, questions and tasks |
| `read_idea_history`, `compare_idea_revisions` | List the revisions of an idea's draft or read one of them, and show what changed between two |
| `read_events` | Shows what has happened since a cursor, the oldest first |
| `wait_for_events` | Waits until something happens that needs a look, or until a time limit is over |
| `recommend` | Recommends an answer to an open question, or a decision about an approach or finished work. You decide. Only for finished work, it needs the permission `recommend_work_decisions`, see [Reviewing finished work](#reviewing-finished-work) |
| `message_worker` | Gives the worker of a task advice. Needs the permission `message_workers`, see below |
| `suggest_idea_changes`, `tell_idea` | Give the agent of an idea feedback on its draft, or write to it. Need the permission `message_ideas`, see below |
| `answer_question` | Answers a question of a worker, the planner or an idea in your place. Needs a permission for each of the three, see below |
| `decide_approach` | Approves the approach of a worker, or requests changes. Needs the permission `approve_approaches`, see below |
| `decide_work` | Approves finished work, or sends it back with changes. Needs the permission `approve_work` or `request_work_changes`, see [Reviewing finished work](#reviewing-finished-work) |
| `pause_project` | Starts nothing new. Current runs finish |
| `resume_project` | Allows new work after a pause or a stop. It only starts while the project is open in the TUI or the web app |
| `stop_project` | Ends the running processes and keeps their work. The project stays stopped until you open the project in the TUI, tap “Start” in the web app, or it is resumed. Resuming alone starts no work, see `resume_project` |
| `cancel_work` | Gives up an assignment, and stops its worker if it is running. The task is open again, without a specification, and so are all tasks of a group, which is dissolved. Needs the permission `retry_and_cancel_work`, see below |
| `retry_work` | Continues an assignment that failed. Needs the permission `retry_and_cancel_work`, see below |

`read_work`, `read_changes`, `read_checks`, `read_files`, `cancel_work` and `retry_work` take the number of an assignment, not of a task. `read_overview` shows it, and `read_task` as the `id` in `work`. Only for `read_files` it is optional: without it, the tool reads the integration branch.

If a worker had to show its approach first, `work` in `read_task` has the newest version as `approach`, with its questions, the answers, the comment and its state: `waiting`, `approved` or `commented`. You decide about it, or a connected agent with `decide_approach`.

`read_history` returns the newest 20 revisions, the newest first, and at most about 20,000 characters. If you left the decision about a change to the architect, `accepted_by` and `why_accepted` say so. If older ones are left out, `more` in the answer says with which number to go on. Long texts such as specifications are replaced by their length, and `read_task` has them. If findings or decisions of workers were behind a change, `because_of` has them as they were then. The parameters can be combined:

- `since`: only revisions after this number, to see what has changed.
- `before`: only revisions before this number, to go further back.
- `task`: only revisions with an edit about this task, including the one that added it.

### Questions and decisions

`read_questions` returns the questions of workers, of the planner and of ideas, and the approaches of workers, the newest first. Reading needs no permission and settles nothing. Each entry has:

- An identifier that never changes: `worker-12`, `planner-34`, `idea-7`, or `approach-5-2` for version 2 of the approach of assignment 5. The number in `idea-7` is that of the question, not of the idea. Questions that were asked together have one identifier and are answered together. The questions of an approach belong to it.
- Its task and assignment, or its idea, if it has one.
- The full text with the options, their numbers and explanations, what the one who asked recommends, and whether several can be chosen.
- What the planner recommends, if it passed the question on.
- What connected agents recommend, each with its name, the time and the reason.
- Its state, and who has it now: the planner or you.
- If it is settled, the answer, with who gave it and why. Nobody recorded this for decisions of earlier versions of Choreographer, so the answer then says that it is not known.

Without parameters, it returns only what is open. The parameters can be combined:

- `task`: only those of work on this task, also of earlier attempts. Questions of the planner and of ideas belong to no task.
- `origin`: `worker`, `planner`, `idea` or `approach`.
- `state`: `open`, `answered`, `approved`, `commented`, `dismissed`, `withdrawn`, `closed` or `all`. An approach is `commented` if another version was requested. You dismiss a question, and the planner withdraws one. It is `closed` if its work or idea ended before a decision.

The answer also says when nothing new starts after a decision, because the project is not open in the TUI or the web app, or is paused or stopped.

`read_decisions` returns what connected agents have decided, each with agent, time and reason, and with its task and assignment or its idea, if it has one. What else it has depends on the kind:

- **A question:** the question and the answer.
- **An approach:** its version, whether it was approved or changes were requested, what has to be different, and the answers to its questions.
- **Finished work:** the commit, and whether it was approved or which changes were requested.

If there are older ones, it says with which number to go on as `before`. It marks nothing as read. The name of the agent is only what its program calls itself.

### Recommendations

`recommend` tells you what a connected agent would answer or decide. For questions and approaches it needs no permission, because it settles nothing: the question stays open, nobody is woken and no work starts. It also works while the planner still has a worker's question. It takes:

- `asked`: the identifier from `read_questions`, such as `worker-12` or `approach-5-2`.
- `assignment` and `commit`: instead of `asked` for finished work, see [Reviewing finished work](#reviewing-finished-work).
- `reason`: why. It is required.
- `answers`: for one or several of the questions, the numbers of `options`, or `own` words. A question of a worker, the planner or an idea needs at least one. For an approach, they are optional.
- `decision`: only for an approach or finished work, and required there: `approve`, or `request_changes` with what should be different in `changes`.

You see it in the TUI and the web app next to the question or above the approach, marked with `☆` and the name of the agent, such as “Codex, a connected agent, recommends”. `★` marks what the worker or the planner recommends. A recommendation that arrives while you answer changes nothing that you have chosen or written.

A newer recommendation of an agent with the same name for the same question replaces its earlier one. Different agents can recommend different things. A new version of an approach starts without any. A question that is settled, or a version of an approach that is not the newest, is refused with the reason.

### Ideas

`list_ideas` returns the ideas of the project, the newest first. Each has its number, title, state and times, how many questions wait for you, whether there is a draft, and whether one became tasks. `state` limits it to `open`, `planned` or `closed`. An idea that you opened again is `open`, also if an earlier draft became tasks.

`read_idea` takes the number of an `idea` and returns:

- What you proposed at first, and the images of the whole conversation with name and path.
- The whole draft with its revision and time, and whether it still fits the plan. If it became tasks, it says so.
- The decisions with who made them. A decision that follows from the answer of a connected agent names this agent, and not you. If you left the question to the architect, it names the architect. `decided_by` in `read_task` does the same.
- All questions, open and settled, with the same identifiers and texts as in `read_questions`. The number in `idea-7` is that of the question, not of the idea.
- The tasks in the plan that came from the idea, with their state.
- The conversation, only if `conversation` is true. Messages of the [architect](settings.md#the-architect) are marked as only advice, and questions to it as such.

Each idea counts its drafts from 1. Every change gives a new revision, also when the draft is removed, and all of them are kept. Drafts from before Choreographer kept revisions cannot be restored if they were replaced, removed or accepted. `read_idea` says so for ideas that are old enough. A draft that existed at the update is revision 1, and its time is not known.

`read_idea_history` lists the revisions of an `idea`, the newest first: number, time, how many milestones and tasks it has, and whether it removed the draft or became tasks. With a `revision`, it returns that one in full, as `read_idea` does with the newest.

`compare_idea_revisions` shows what changed in an `idea` from the revision `from` to the revision `to`. Without them, it compares the newest with the one before it. It returns:

- Milestones and tasks that were added or removed, in full.
- Those that changed, with the old and new title, text and milestone, and the dependencies that were added or removed. What stayed the same is left out.
- Whether their order changed.

The agent of the idea chooses the keys of new tasks and can rename them. Tasks with the same key count as the same one, and after that those with the same title. So a task that got a new key and a new title at once is shown as removed and added. If a key was given to a different task, that is shown as one task that changed. Milestones are compared in the same way.

These tools need no permission and change nothing. To give feedback on a draft, see [Feedback on ideas](#feedback-on-ideas).

### Events, and waiting for them

[Let an agent supervise a project](#let-an-agent-supervise-a-project) shows how an agent uses them.

An event has a time, a kind, its task and assignment if it has any, and how that stands now. The kinds are:

| Kind | Meaning |
|---|---|
| `question` | A worker, the planner or an idea asks something. The planner can have a worker's question first |
| `approach` | A version of an approach waits for a decision |
| `passed_on` | The planner left a worker's question to you |
| `settled` | A question or an approach does not wait any more: it was decided, dismissed or withdrawn, or its work or idea ended |
| `finished` | Work is complete. This comes again if the work changes afterwards, or could not be merged and waits for you. While it waits for a review, the event has the commit and how many checks passed |
| `merged` | The work is in the integration branch |
| `failed` | The work has failed |
| `draft` | An idea has a new draft, or its draft was removed. The event has the idea, its title and the revision. Putting a draft into the plan is no such event |

Both tools take these parameters, which can be combined:

- `cursor`: from the last answer of one of the two tools. It stays valid after a restart of the daemon. A cursor of another project, or one that never existed, is refused.
- `kinds`: only these kinds. Without them, `read_events` returns all, and `wait_for_events` ends for all but `settled`, `merged` and `draft`. It says how many others it left out.
- `task`: only events of work on this task. Questions of the planner and of ideas belong to none.
- `idea`: only events of this idea, which are its drafts and its questions.

Every answer ends with a cursor, also when the time is over or nothing fits. Without a cursor, `read_events` begins with the newest 20 events and names the cursor for reading all from the first one, and `wait_for_events` only counts what happens after the call. One answer has at most 50 events and says if more follow. Events from before this version of Choreographer were not recorded.

`wait_for_events` waits for 50 seconds, or for the `seconds` that the agent names, up to 600. Agent programs break off calls that take too long (checked in December 2026):

- **Codex** after 60 seconds. For longer waits, set `tool_timeout_sec` of this server in Codex's `config.toml`.
- **Claude Code** after about 28 hours, or after 30 minutes without a sign of life from a local server like this one. `MCP_TOOL_TIMEOUT` or `timeout` of the server can set less. After two minutes, it moves a call to the background, and the agent gets the answer later.

The same agent can use other tools during a wait. The wait ends when the agent cancels it or goes away, or the daemon stops. Then the agent goes on from its last cursor. Waiting does not keep the project open. Both answers say when new work cannot start, as `read_questions` does.

### Answering questions and deciding about approaches

A connected agent can decide in your place if you permit it. Each permission is a line under `[mcp]` in `choreographer.toml`, which you confirm with `E` in the TUI:

| Permission | Allows |
|---|---|
| `answer_worker_questions` | `answer_question` for questions of workers |
| `answer_planner_questions` | `answer_question` for questions of the planner |
| `answer_idea_questions` | `answer_question` for questions in ideas |
| `approve_approaches` | `decide_approach`: approving an approach, requesting changes, and answering the questions of the approach |

`answer_question` takes:

- `question`: the identifier from `read_questions`, such as `worker-12`.
- `answers`: one entry for each question that was asked together. Each has the number of the `question`, and `options` with the numbers of the chosen ones or an answer in `own` words. If several can be chosen, both are possible. A `comment` is optional.
- `reason`: why the agent decides like this.

A worker's question can only be answered after the planner has passed it on to you. An agent that waits hears of that with `passed_on`.

`decide_approach` takes:

- `approach`: the identifier with the version that the agent has read, such as `approach-5-2`. An older version is refused, and the answer names the newest.
- `decision`: `approve` or `request_changes`.
- `changes`: what the worker has to do differently. Required for `request_changes`, and only for that.
- `answers`: as above, to the questions of the approach. An approval needs all of them.
- `reason`: as above.

For both tools:

- **All of it is saved, or nothing.** If an answer is missing or wrong, the agent is told what to correct.
- **The first decision counts**, whether it is yours or an agent's. A later one is refused, and the agent is told who decided. If an agent repeats exactly its own decision, it is told that it was already recorded, and nothing happens again.
- **Those who asked are told** that the decision is from this agent and not from you. They do not read the `reason`, which is for your list of decisions. So `changes` or a `comment` must have all that they need.
- **The work goes on as after your decision.** The answer says if nothing can start now, because the project is not open, or is paused or stopped.

### Reviewing finished work

A connected agent can review finished work instead of you, as far as you permit it. The three permissions are independent, and you confirm each with `E` in the TUI:

| Permission | Allows |
|---|---|
| `recommend_work_decisions` | `recommend` for finished work. You decide |
| `request_work_changes` | `decide_work` with `request_changes`: the work goes back to its worker |
| `approve_work` | `decide_work` with `approve`: the work is merged as after your approval |

`decide_work` takes:

- `assignment`: the number of the assignment.
- `commit`: the whole commit that the agent has reviewed. `read_changes` and the event `finished` show it. If the work has a newer version, the decision is refused.
- `decision`: `approve` or `request_changes`.
- `changes`: what the worker has to do differently. Required for `request_changes`, and only for that.
- `reason`: why, for your list of decisions. The worker does not read it.

An agent may approve all work that waits for you, also if its task was not marked for a review by an agent. An approval is refused with the reason unless all of this is true:

- The commit is the version that waits for the review now.
- The project has commands in `[checks]`, and all of them passed for this version. A command that you added later did not run for it, so you decide then.
- No conflict and no failed check is known together with the work that was merged since.
- `always_human` and `human_paths` in `[review]` do not ask for you.

More about these decisions:

- **The first decision counts**, whether it is yours or an agent's, as for approaches.
- **The worker is told** that the changes are from this agent and not from you.
- **After 3 requests in a row for the same work**, connected agents cannot send it back again until you decide about it. All agents count together. `max_change_requests` in your `config.toml` changes the number. An approval is still possible.
- **If you loosen `[review]`, or remove or change a command in `[checks]`**, you have to confirm `approve_work` again. Stricter rules and more checks keep it. Choreographer only compares the commands, not the scripts that they start. If a check is a script of the project, such as `bin/check`, put its path in `human_paths`, so that you see its changes.
- **If approved work has to be adapted** to other merged work, it is reviewed again, because you have not approved it yourself.
- **Recommendations belong to a version.** A newer version makes them outdated. They wake nobody and start nothing.
- **You see all of this in the TUI and the web app.** The review shows the recommendations about its version at the top, marked with `☆`, and below them what an agent asked for when it sent the work back. The output of the task and the list under `E` in the TUI, and the details of the task and the list of decisions in the web app, show each decision with its reason, such as “Approved by Codex, a connected agent”, also after the work is merged.

The agents that Choreographer runs never get these tools. Bringing the work into your main branch stays with you.

### Messages to workers

`message_worker` takes the number of a task and the text. It needs the permission `message_workers`: put `message_workers = true` under `[mcp]` in `choreographer.toml` and confirm it with `E` in the TUI. Without it, nothing is sent, and the agent is told how you can give it.

- A running worker stops what it is doing, reads the message and goes on. Work that is paused or has failed keeps the message until it goes on. The answer says which of these applies, and whether work cannot start now.
- The worker is told the name of the agent, and that this is advice and not from you: it grants no permission, replaces no decision and changes no scope.
- While the worker waits for an answer, for a decision about its approach or for a review, the message is refused. The agent is told to use `answer_question` or `decide_approach` if you permit it, and otherwise `recommend` for a question or an approach. For finished work, it is told to use `decide_work` if you permit it, and otherwise `recommend`, or to tell you what it would change.
- You see the message with the name of the agent in the output of the task, in the review and in the log, such as “Codex, a connected agent”. The name is only what its program calls itself.

### Feedback on ideas

With the permission `message_ideas`, a connected agent can advise the agent of an idea. Put `message_ideas = true` under `[mcp]` in `choreographer.toml` and confirm it with `E` in the TUI. The agent then repeats these steps:

1. **Read the draft** with `read_idea`, and note its revision and the cursor of a call of `read_events`.
2. **Give feedback** with `suggest_idea_changes`: the `idea`, the `revision` and the `text`. If the draft has changed since, this is refused, and the answer names the newest revision.
3. **Wait for the next revision** with `wait_for_events`, the `kinds` `["draft"]`, the `idea` and the cursor. This also ends if the draft is removed. The agent of the idea can also answer without a new draft, for example if it takes nothing over. So if the time is over, `read_idea` with `conversation` shows what it said.
4. **Compare:** `compare_idea_revisions` with the revision that it had read as `from` shows what changed up to the newest, and `read_idea` returns the new draft in full. The agent goes on with step 2 if something is still missing.

`tell_idea` takes the `idea` and the `text`, for everything that is not about a draft. It also works while there is none.

- The agent of the idea is told the name of the connected agent, and that this is advice and not from you. With `suggest_idea_changes`, it is also told the revision of the draft. It decides what to take over and says so in the conversation. It asks you before it departs from a decision of yours.
- Neither tool accepts a draft or changes the plan. That stays with you.
- After 3 messages of connected agents in a row, more are refused until you write or answer in the idea. Both tools and all agents count together. An answer of a connected agent to a question neither counts nor starts the count again. `max_idea_messages` in your [`config.toml`](settings.md#settings-of-all-projects-in-configtoml) changes the number.
- Closed ideas and those that became tasks take no messages. Only you can open them again.
- If the agent of the idea has failed, it reads the message only after you have written or answered there. The connected agent is told so, and also if nothing can start because the project is not open, or is paused or stopped.
- You see each message in the conversation of the idea in the TUI and the web app, with the name of the agent, such as “Codex, a connected agent”. Feedback from `suggest_idea_changes` also shows the revision of the draft.

### Retrying and cancelling work

`retry_work` and `cancel_work` need the permission `retry_and_cancel_work`: put `retry_and_cancel_work = true` under `[mcp]` in `choreographer.toml` and confirm it with `E` in the TUI. Without it, the work stays as it is, and the agent is told to leave the decision to you. Retrying costs tokens, and cancelling removes the specification of the task.

`pause_project`, `resume_project` and `stop_project` need no permission.

### Changes, checks and files

`read_changes`, `read_checks` and `read_files` say which version they are about: a commit, or unfinished work with the commit that it is based on. `read_changes` and `read_checks` also say whether the results of the checks belong to the changes as they are now. Reading never changes a worktree, so it does not disturb a worker.

These answers, and those of `read_questions`, `read_decisions`, `list_ideas`, `read_idea`, `read_idea_history` and `compare_idea_revisions`, have at most about 20,000 characters. A longer one ends with the number to go on from: the agent calls the same tool with the same parameters and this number as `start`. `read_overview` always stays below 6,000 characters and says how much it leaves out.

`read_files` reads the worktree while a worker uses it. While work waits, for example for an answer, it reads what the work has saved. Work that is over has no files of its own any more, and then the integration branch has what was merged. It never reads:

- anything outside of the project, and nothing through a link. It only names the target of a link
- files that git ignores, such as `.env`, and `.git`
- binary files, and files of more than 1 MB. It names them with their size

## Limits

- Images are only those that you added in the TUI or the web app. `set_images` in `change_plan` replaces the images of a task by their numbers and needs no approval. An agent cannot add a file by its path. `read_task` lists the images of a task with number, name and path.
- Changes follow the same rules as those of the planner. New, removed and reworded tasks wait until you accept them in the TUI or the web app. An agent cannot accept them, because Choreographer could not tell your decision from the agent's.
- The history shows that a change came from a connected agent. The project's log does the same when an agent pauses, resumes or stops the project, or cancels or retries work.
- An agent can only cancel or retry work of the project that it names. Work that is done or cancelled cannot be cancelled, and only failed work can be retried.
- A connected agent does not count as a client. Work only starts while the project is open in the TUI or the web app, also after `resume_project` and `retry_work`.
- `[mcp]` in `choreographer.toml` can ask for permissions for connected agents, and you confirm or revoke each with `E` in the TUI. `answer_question`, `decide_approach`, `decide_work`, `message_worker`, `suggest_idea_changes`, `tell_idea`, `retry_work` and `cancel_work` need them, and `recommend` only for finished work. There is no tool and no command to confirm them. See [Settings](settings.md#permissions-of-connected-agents).
- The shell of a connected agent is no way around this. The daemon refuses commands for what you decide, such as `choreographer trust`, `choreographer add` or `choreographer import`, and retrying or cancelling work, tells the agent which tool to use instead, if there is one, and notes it in the project's log. Commands that read, pause, stop or resume still work, such as `choreographer status`.
  - This also applies to what you type inside the agent, such as `! choreographer trust` in Claude Code. Use a terminal that no agent has started.
  - It only works for Claude Code and Codex, and not for a Codex whose app server was started by an app or an editor.
  - It does not stop an agent that hides. Connected agents run as you, so one can hide where a command comes from, change Choreographer's data, or move your main branch with git or `choreographer promote`. If you do not trust an agent that far, do not give it a shell without a sandbox. See [architecture](architecture.md#decisions-from-the-shell-of-a-connected-agent).
- Agents that Choreographer runs cannot use these tools, even if they are in your global settings.
