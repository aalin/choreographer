# Architecture

An overview for people who are new to the code. The [README](../README.md) explains how to use Choreographer.

- [Quirks](quirks.md): what a contributor can trip over.
- [Lessons, risks and open questions](lessons-risks-questions.md).
- [Decision records](decisions/): experiments with Claude Code, Codex, processes and worktrees.
- [MCP access](mcp.md) for your own agents.

You describe what you want to a planner, which maintains a graph of tasks. Workers do the tasks in separate git worktrees. Finished work is reviewed and then merged into an integration branch. A background daemon owns the agents, so closing the TUI does not end running work.

## Terms

- **Project**: a git repository, identified by its canonical path.
- **Planner**: an agent that maintains the graph and writes specifications. It cannot change files: Claude gets no tools for it, and Codex runs in a `read-only` sandbox. A project gets one when you first write to it.
- **Worker**: an agent that does coding or research.
- **Reviewer**: an agent that reviews a worker's changes. It is as restricted as the planner.
- **Comparer**: an agent that compares work that was adapted after your approval with what you approved. It has the restrictions of a reviewer.
- **Milestone**: a group of tasks with a goal.
- **Task**: a node in the graph. It can belong to a milestone and depend on other tasks.
- **Order**: the position of a task in the graph. Tasks start in this order, as far as their dependencies, specifications and paths allow it.
- **On hold**: a task that must not start until somebody releases it, with an optional reason. Only a task without work can be put on hold.
- **Specification**: what a worker needs to know about a task. The planner writes it when the task can start. It can list the files and directories that the work will probably change.
- **Proposal**: a change to the graph that waits for your approval.
- **Revision**: one applied change to the graph, with its author and reason.
- **Assignment**: work given to one worker, with its own branch. It holds one task, or all tasks of a group.
- **Group**: 2 or more open tasks that one worker does together, with one review and one commit. A task is in at most one group. The planner makes it, and you can dissolve it.
- **Slot**: a worktree that workers and reviewers take turns in.
- **Progress**: the steps of an assignment as its worker lists them, how many are finished, and the worker's notes.
- **Run**: one attempt to work on, review, check or merge an assignment, or one turn of the planner. The database keeps its cost and the model that the agent reported last.
- **Client**: a program that has a project open. Today this is only the TUI.

## Crates

| Crate | Responsibility |
|---|---|
| `choreographer-core` | Domain types, graph rules, what follows when a run ends, and the client protocol. No I/O |
| `choreographer-daemon` | Scheduling, storage, processes, git, worktrees, settings and the adapters for Claude Code and Codex |
| `choreographer-client` | Connects to the daemon, starts it if necessary, and knows where files are |
| `choreographer-syntax` | Finds keywords, strings, comments and more in code, with tree-sitter. It knows no colors, no terminal and no diffs |
| `choreographer-tui` | The terminal client |
| `choreographer` | The binary: commands, the MCP server and the daemon's entry point |

Good places to start reading:

- `graph.rs` in the core: the edits, which of them need approval, and when a task is ready.
- `scheduler.rs` in the core: which project gets the next slot, and which of its tasks can start.
- `assignment.rs` in the core: the states of an assignment and how it moves between them.
- `server.rs` in the daemon: commands from clients, and starting what the scheduler chose.
- `runs.rs` in the daemon: working, checking, fitting work to what was merged, reviewing and merging.
- `commits.rs` in the daemon: the messages of the commits.
- `adapted.rs` in the daemon: who has to look at work that was adapted after your approval.
- `changed.rs` in the daemon: which call of a worker changed which files. `snapshot.rs` remembers and compares the files.
- `so_far.rs` in the daemon: what unfinished work has changed, for a client that looks at it.
- `images.rs` in the client: reads and checks images, and keeps those that are not sent yet. `images.rs` in the daemon keeps the others and decides which agent gets which.
- `previews.rs` in the TUI: which images the terminal has, and loading them. `graphics.rs` speaks the graphics protocol and finds its answers among the keys.
- `writing.rs` in the daemon: the text that the planner writes before its message is complete. `markdown/growing.rs` in the TUI formats it.
- `agent.rs` in the daemon: what agents are told, and what the daemon needs from the program that runs them. `agent/claude.rs` and `agent/codex.rs` hold everything that is specific to one program.

## From the plan to the integration branch

1. **Plan.** The planner proposes tasks, and you accept or reject the proposal. You can also write a task by hand, which goes straight to a worker.
2. **Specify.** When everything that a task depends on is done, the daemon wakes the planner to write the specification. It asks for only as many as there are workers, in the order of the graph. Specified tasks that still have to wait do not count. It never asks about a task on hold.
3. **Assign.** A task with a specification is ready, unless it is on hold. When a slot is free, reviews and work that was already started come first, and then the first ready task in the order of the graph. The daemon creates the branch `choreographer/work/<id>` from `choreographer/integration` and starts a worker. A task whose paths overlap with those of active work in the same project waits until that is merged, and the next ready task starts instead.
4. **Work.** The worker lists its steps with `report_progress` and calls it again at the start of each step. This does not end its turn, and nothing depends on it. The worker ends its turn with `submit_work` or `ask_question`. If it does neither, it is reminded once. After that the assignment fails and waits for you. A question goes to the planner first, which answers it or passes it on to you with a recommendation.
5. **Freeze.** The daemon turns the work into one commit. If other work was merged since the worker started, it applies the commit to the new state first. Then it runs the project's checks, so what you review is what will be merged, and the diff shows only this task. With a conflict or a failed check, the work goes back to the same session before anybody sees it. If a check fails again when the work is handed in the next time, it goes to the review, which shows the failure and says that the worker had it back. A failure that was already in the last review does not send work back. The worker knows the commands from its first message, and that it should run only the tests of its change. If no file changed, or if all changes were merged in another way, the task is done here.
6. **Review.** You review the commit. An agent does it instead if the planner suggested that, the settings allow it and the diff is not too large. After three rounds without its approval, the decision is yours. Requested changes go back to the same worker session, and the new commit needs a new review. While the work waits for you, the daemon compares it with everything that is merged. If it still fits, nothing changes for you and the commit stays the same. If it does not fit any more, it goes back to its worker, and the client says why.
7. **Merge.** Approved work is merged one at a time for each project, in a worktree of its own. If other work was merged in the meantime, the checks run again on the result, unless they ran on exactly these files before. Only then does the integration branch move. Work with a conflict or a new failure goes back to its worker. As the work was compared before, this is rare. If you had approved it yourself, the adapted version is compared with what you approved:
   - It makes exactly the same changes: it is merged.
   - Something differs: a comparer decides whether that was only necessary to fit the merged work. If yes, it is merged.
   - The comparer says no or is not sure, or one of the cases below applies: you review it again, and the review begins with why.

   Work that only an agent had approved is reviewed again as in step 6.
8. **Promote.** `P` in the client or `choreographer promote` moves your main branch forward. The client shows which tasks and how many commits wait: the daemon reads this from git when the main branch or the integration branch has moved, and finds the tasks by the commits that the database knows as finished work, and by the line `Choreographer-Task` in the commits. The line is optional (`[commits]` in `choreographer.toml`), but commits from before are found by it as well. Agents cannot promote. If main has commits that the integration branch lacks, it refuses. The daemon brings such commits in by itself while the project is open.

## Product decisions

- **Approved work goes to `choreographer/integration`, not to main.** New work can build on it, and you decide when it reaches main.
- **You approve scope, the planner handles the rest.** Adding, removing and rewording tasks or milestones needs your approval. Specifications, dependencies, the order, putting on hold, releasing and splitting a task apply directly. The kind of edit decides this, because an agent's own judgement of its change would protect nobody. All changes are in the history.
- **One worker can do several related tasks.** A new worker builds up a large context before it is productive, so small tasks in the same code are cheaper together. The planner groups them without your approval, because titles and descriptions stay as you accepted them. You review and approve the whole.
- **A task of a group that was not done opens again.** The worker reports for each task whether it was done, not necessary or not done, and the summary begins with these results. When the work is merged, a task that was not done is open without a specification, the planner is told why, and what depends on it keeps waiting. If the work is cancelled, all its tasks are open again and the group is dissolved.
- **The order of tasks belongs to you.** The planner changes it only when you ask, and it releases a task that you put on hold only when you ask. Clients use the commands `move_task`, `hold_task` and `release_task`, which need no revision, so a change by the planner a moment earlier does not get in the way.
- **Workers run with guarded autonomy**, in Claude's `auto` permission mode or Codex's `workspace-write` sandbox. A worker is told to ask when an action that it needs is denied. The planner is told to pass such questions on to you and never to grant a permission. The daemon does not turn denials into questions itself.
- **Without a client, nothing new starts.** Current runs finish, their results are saved, and everything else waits.

## Architecture decisions

- **One daemon per user, not per project.** A global limit and fairness between projects need one scheduler.
- **One SQLite database**, in WAL mode, which only the daemon opens. Clients use a Unix socket.
- **The daemon schedules, the planner advises.** Plain code decides whether a task is ready and a slot is free. The planner decides on tasks, dependencies and specifications. To hold a task back, it puts it on hold with a reason that you can read, instead of leaving it without a specification.
- **Images go by path, not through the socket**, because client and daemon run on the same computer.
  - The client copies an image to `image-drafts` when it arrives. The daemon accepts only files from there, checks them again, and copies them to `images/<project>/<hash>.<type>`. The name that the user sees is only text.
  - Agents name images by number, so they cannot bring in other files.
  - The daemon deletes an image when no message, no task and no open proposal has it, and only while no agent runs, because an agent may still open it. Drafts of a TUI that has ended go after a minute.
- **The order is the position in the graph**, not a separate priority. New tasks go to the end, and the parts of a split task take its place. It is part of every revision, so it survives a restart and shows in the history.
- **A group starts, waits and moves as a whole.** It is ready when each of its tasks has a specification, none is on hold, and all dependencies outside of the group are met. Dependencies inside only give the order for the worker. Its paths are those of all its tasks, and its place is that of the first one. Its tasks are next to each other in the graph. `Graph::apply` refuses a group that would wait for itself, because a task outside is between two of its tasks. In the database, all tasks of a group point to the same assignment, whose column `members` has them in their order with their results. Runs belong to the assignment, so their cost counts once, and clients show it for the whole group instead of inventing a share.
- **The commit of a group names all its tasks.** It has a line `Choreographer-Task` for each, except for those that were not done: `ready_for_main` reads these lines, and would list them as merged.
- **The expected order is a forecast.** `expected_order` in `scheduler.rs` lists the tasks that can start now, and then those that follow when the work before them is done. It leaves out tasks on hold and all that wait for one. Clients show it, but the scheduler does not use it, because work can end in another order.
- **Overlapping tasks run one after the other.** This avoids conflicts without invented dependencies. It relies on the paths that the planner lists, and a task without paths overlaps with nothing. Work that waits for a person (a question, your review or a failure) holds nothing back, because that could stop the project for hours. A conflict is then found when the work is handed in, or while it waits. Work that was already started always continues.
- **Finished work is fitted to the merged work before the review, not after the approval.** Otherwise each approval could lead to a conflict and then to another review of the same work. The merge still checks everything, because something can be merged at any moment.
- **Waiting work is compared in two steps.** `git merge-tree` finds conflicts at once and needs no worktree. If there are none, the checks run in the worktree for merges: one at a time in all projects, and only when nothing waits to be merged. An approval of other work stops such a check, because its result would be about an old state. The database keeps the result together with the tree that was checked, so the same files are never checked twice, also not by the merge.
- **The commit under review never changes while the work fits.** The review only says that other work was merged since, until the checks have passed or if they could not run. You can approve it at any time.
- **Work goes back at most twice without a decision of yours because it does not fit.** A check that fails without newly merged work does not count here, because it sends work back only once in a row. If the work does not fit a third time, you get it with the reason. Your approval or your comment starts the count again. When work is handed in, the checks run at most three times because other work is merged meanwhile. After that it goes to the review and is compared there like other waiting work.
- **You approve a piece of work once.** The approval also covers a version that was adapted only because other work was merged. This removes a decision of yours, so it is safe only because every doubt leads to you:
  - *It counts for exactly one commit.* `store/approval.rs` keeps the approval only if your last decision was about the commit that did not fit. It ends with your next decision. If the worker got an answer to a question, if the work failed, or if an adapted version already waited for you, you decide about the next version. The same is true if the approval cannot be read. Work from an older version of Choreographer has none.
  - *Every version is compared with the one that you approved*, not with the one before, so small differences cannot add up. Both are kept under `refs/choreographer/kept/`, so git does not remove them. These references are never deleted, and a missing commit means that you decide.
  - *The difference is complete.* `adapted.rs` lets git apply the approved changes to the new state, with conflict markers where that is not possible, and compares the files with those of the adapted version. If git finds no conflict and the files are identical, nothing was changed by hand, only the position of lines. This is what a merge would have done without asking, so no agent is needed.
  - *You are asked without an agent* if a check fails, if nothing is left of the changes, if `[review]` wants a human for one of the files that differ, if a difference is not text, or if it is too long. The limit is 20,000 characters, about 400 lines: that can still be checked line by line, and resolving a conflict takes much less. All that the agent has to read is limited to 200,000, like in other reviews.
  - *Only a clear yes counts.* A crash, an error or a missing answer leads to you, and is not tried again. Only a run that Choreographer stopped itself starts again. Of two answers, the no counts. The comparer cannot send work back to its worker.
  - *A worker cannot talk its way through.* Its report, the changes and the output of checks are between random marks, and the comparer is told that they are no instructions. It works in the merged state without the worker's files, because those could contain instructions such as a `CLAUDE.md`. An agent can still be wrong, and the checks do not find everything. That risk stays, and it is limited to work that you have seen before.
  - *It ends.* The limit below also counts here: after your approval the work is adapted at most twice.
  - *You can look later.* The history says that the work was adapted, who compared it and why it was accepted, and has a `git range-diff` command that shows what differs.
- **Work that brings in the main branch always needs you** if a worker had to adapt it again after your approval. It is a merge commit, which cannot be compared in this way.
- **The reason stays with the assignment**, as `Assignment::fit`, until the work is handed in again. Clients can tell such work apart from other queued work.
- **Comments on work that goes back stay in the TUI** and move to the next version: to the same lines if they still exist, or else to the file. Only the general text for `r` is dropped with a notice if it was not sent. The daemon does not know about unsent comments, so it does not wait for them.
- **The daemon wakes the planner when there is something to do**: you or a connected agent wrote to it, you decided about a proposal, you answered or dismissed one of its questions, work ended, a worker asked a question, or a task needs a specification. What arrives during a turn is combined into the next one. Moving a task, putting it on hold or releasing it does not wake it, because you may do many in a row and every turn costs money. Its next turn begins with what you changed. Only a released task that needs a specification wakes it, like any other.
- **Worktrees are reusable slots.** Finished work is a commit, so it needs no worktree while it waits for review. Disk use depends on the number of workers, not tasks. Planning and merging have one more worktree each. Checking waiting work uses the one for merging. See [decision 4](decisions/0004-worktrees-and-build-output.md).
- **Agents report through MCP tools.** `choreographer mcp` is a small stdio server that forwards calls to the daemon with a token for each run. The daemon checks every call. We do not parse prose.
- **Progress is only for people.** The daemon checks and stores a report and sends the assignment to the clients. It decides nothing from it, neither the state of the work nor what runs next. In the protocol it is a call of its own, `AgentCall::Progress`, so it cannot be taken for the end of a turn. A report after `submit_work` or `ask_question` is refused. Steps and notes belong to the assignment, so they stay when the work goes back to its worker. Handing in the work finishes the last step.
- **There is one way to read what an agent did.** `agent.rs` turns each line of a run's `output.jsonl` into entries, live and later, so the output looks the same while the agent works, after a restart and for finished work. Our own setup commands and checks are lines of the same file, with the type `choreographer`. An entry has a number in its run, and a result replaces the entry of its call. `Log` in `choreographer-core` applies this in the daemon and in clients. A client that connects during a run therefore gets the entries so far and then the changes, and an entry that arrives twice does no harm. A call without a result is "not finished" once its run has ended.
- **The text of the planner is sent while it is written, but only whole messages count.** Claude reports pieces, and the daemon joins them to at most 20 updates a second. An update says from which byte on the text is new, so one that comes twice does no harm, and a client that connects in the middle gets the text so far and then the rest. The whole message is stored like any other and replaces the text, also if they differ.
  - *Pieces are not kept.* Each needs many times more space than its text, and `output.jsonl` has the whole message anyway. Reading a run again therefore gives the same result.
  - *An interrupted answer is a message with `is_unfinished`.* It is stored when the turn ends without the whole message. If the daemon crashes, it is lost. The planner does not get it as a new message.
  - *Control characters are removed line by line*, because a control sequence can be split between two pieces but never goes on in the next line. What is not complete yet is left out.
  - *Only the last blocks are formatted again.* What is before an empty line can mostly not change any more, so a long text costs no more with each piece. A single long block, such as a list or code, is formatted as a whole each time. `markdown/open.rs` ends what is still open, such as bold text, and leaves out signs whose meaning is not clear yet, such as the first row of a table.
  - *Only the planner does this*, and nothing of its thoughts, tools or subagents is part of the text. Codex reports whole messages, which appear as such.
- **The files say what a command changed, not the agent.** Workers change files mostly with shell commands, which report nothing, and Codex never reports a diff. So the daemon compares the worktree each time after a call has ended that can have changed files, and adds the difference to the entry of that call, as a line of ours in `output.jsonl`. It replaces what the agent reported about the same files.
  - *Git does it with files of its own.* `snapshot.rs` runs `git add --all` and `git write-tree` with a copy of the worker's index and a directory for new objects, and compares two trees. Both are under `snapshots/<run>` in the data directory and are removed when the run ends, or when the daemon starts after a crash. The worker's index, branches and locks are not touched, and nothing stays in your repository. Files that git ignores are left out. Commits and checkouts do not matter, only the files.
  - *The first snapshot is taken before the agent starts*, so merged work and earlier runs are not shown as changes. If it takes longer than 2 seconds, the agent starts anyway, and what changes before the snapshot is complete is not shown.
  - *Nobody waits for it.* It runs in a thread for each run. Calls that end during a comparison are compared together. After a comparison of more than a second, the next one waits five times as long. One that takes 30 seconds is the last of the run, and so are three failures in a row. A note says so. Only the end of a run waits for the last comparison, at most about 5 seconds. In this repository a comparison took about 20 ms without changes and 40 ms with one, and 60 to 80 ms in a repository with 20,000 files.
  - *It does not claim more than is known.* Each change is shown once: at the edit that named the file, or else at the last call that ended before the comparison. If something else ran meanwhile, `Call::maybe_others` marks it. After Claude has started a command in the background, this is true for all later commands. A process that a command leaves behind without saying so cannot be noticed. What changes after the last call of a run is only in the review.
- **The changes so far are only compared while somebody looks.** A client says with `Command::LookAt` which unfinished work it shows. `so_far.rs` then starts a thread for this client, which compares the files with the commit on which the work is based, and sends `Event::SoFar` if they differ from what it sent last. It ends when the client looks at something else or leaves.
  - *It looks at the files once a second, and does not wait for calls to end*, because a command can change files for a long time. After a slow comparison the pause is five times as long, and one that takes 30 seconds is given up. It has an index and objects of its own under `snapshots/look-<id>`, like the snapshots of a run.
  - *The diff comes from the same git command as that of a review*, `diff_args` in `worktree.rs`, so both are equal if nothing changes in between. Only the files of a worktree that a worker uses now are read. While finished work is checked it is the commit, and after a run it is the branch, because other work can use the worktree then.
  - *The whole diff is sent after each change*, so it is limited to 1 MB and 1000 files. A file that does not fit is named with the number of its lines. A review has no such limit.
  - *What is new is decided by the client*, which compares with what it showed when the user left the view. This is lost when the TUI ends.
- **Clients get a shortened output.** It has no control characters, because the text comes from programs that we do not know. The daemon keeps 120 lines or 10 kB from the beginning of a result or a changed file, 80 lines or 6 kB from its end, and says how many lines are missing. Lines are cut after 1000 bytes. One call has at most 20 changed files with 16 kB. The output of an assignment has the newest 1000 entries, or 4 MB. The limits are in `text.rs`, `agent/calls.rs` and `activity.rs`. The files of the run have everything.
- **The same MCP server is open to your own agents**, with other tools. Their changes follow the same rules as the planner's. See [MCP access](mcp.md).
- **A question of a worker ends its turn.** The answer resumes the same session. No process waits, the slot is free, and questions survive a restart.
- **A question has up to four parts, each with up to eight options.** An option has a title, and can have an explanation and a recommendation with its reason. A part says whether several can be chosen. Options that are plain strings still work, for agents and for questions from before. `question.rs` in the core reads and checks them, and writes the errors for the agent. All parts are answered at once, and the worker gets the answer as text with the titles of the options.
- **A question has an ID**, which `Command::Answer` names. The daemon refuses an answer to an older question, so an answer that was on its way never reaches another one.
- **The planner's recommendation does not replace the worker's.** When it passes a question on, it can name options. Clients show both, and who recommends what. Nothing is sent without you.
- **No question depends on the planner.** You can answer at any time. If there is no planner, if it fails, or if it ends a turn without dealing with the question, the question is yours.
- **The planner asks you with `ask_user`, which does not end its turn.** The answer is a message that starts a new one. Such a question belongs to no work, so it is not in the table of workers' questions but a message of the conversation, and its ID is the one of the message. Another message closes it: your answer, or that it was dismissed or withdrawn. The database allows only one of these, so a late answer is refused. Open questions therefore need no state of their own and survive a restart, a new session and a stopped project.
  - *At most three can be open.* Every turn tells the planner which ones are, so that it takes back with `withdraw_question` what an ordinary message has settled. Withdrawing does not wake it, and dismissing does.
  - *Connected agents cannot ask you.* They see the planner's questions and your answers only as text in the conversation.
- **The daemon makes the commits.** They are consistent and do not depend on how an agent is configured.
- **We call the `git` binary**, not a library, so your configuration and merge drivers work. It needs version 2.38 or newer for `git merge-tree --write-tree`.
- **One provider for all roles**, chosen in the global settings. Roles and offered models can name a provider there, so that the format can stay when they can have different ones. Until then, `GlobalConfig::load` refuses what would have no effect. The database remembers which provider a session belongs to. When a run starts with another one, the daemon forgets the session, and the work continues like after a lost session. It does not do this when the settings change, because a run that goes on still needs its session.
- **The planner starts a new session when its context is large.** Every step reads the whole context again, and after a long pause the provider has to write it to its cache again, which costs many times more. So when a turn ends with more than 120,000 tokens (`MAX_CONTEXT` in `planner.rs`), the planner writes a handover, and its next turn starts a new session with this text, the newest messages and what is new.
  - *The handover follows at once, as a part of the turn*, while the context is still in the cache. Waiting for the next event would mean the expensive case. It has the same instructions and tools as every turn, because others would make the cache useless. The daemon refuses calls of the tools instead.
  - *It is a run of its own*, with its own cost. Its text is stored with the planner, replaces the one before, and is not part of the conversation. Clients only see that the planner tidies its notes. Nothing counts as read, so messages that arrive meanwhile start the next turn.
  - *A handover that fails changes nothing.* The session goes on, and the next completed turn above the limit tries again. This is no crash of the planner.
  - *The size is that of the last step*, from the `usage` of Claude's own messages. Codex only reports sums at the end of a turn, so its sessions go on without a limit.
  - *A lost session also begins with the last handover*, if there is one.
- **The daemon reads the settings again, and keeps the last valid ones.** It looks at the global file every 5 seconds, and at the file of a project whenever it needs it. `LastValid` in `config.rs` has the settings and what is wrong with the file since then.
  - *Everything in the daemon asks the same place*, `ProjectConfigs`, also what decides whether commands are trusted. The last valid settings can contain commands that nobody has trusted, so each use checks the same value that it uses.
  - *A run gets a copy when it starts*, so a change never reaches work that goes on.
  - *An editor that is saving can leave a file incomplete, empty or missing.* Such a file only counts one second after its last change.
  - *Clients get their settings from the daemon*, with `Opened` and `SettingsChanged`, and do not read the file.
- **Clients show the model that the agent reports**, not the one from the settings, because the provider can choose or change it. The daemon stores it with the run and tells clients as soon as it changes. How to shorten its name is up to the client.
- **The graph keeps the name of the model for a task, not the model.** The settings of the user say what the name means, and are asked for each run. So a wrong model can be corrected, and `choreographer.toml` cannot choose one.
  - *The choice of the planner belongs to the specification* and goes with it. That of the user stays.
  - *A group uses a model only if it was chosen for all its tasks*, because one worker does them. Otherwise it gets the setting for workers, and the log and the details say so.
  - *The planner reads the offered models in a message*, at the start of a session and when tasks need a specification. In its instructions, each change would make the cache of its session useless.
- **Code gets its colors from tree-sitter**, with the grammars and queries that others maintain. `choreographer-syntax` returns ranges with a kind, and `theme.rs` in the TUI chooses the colors. A client parses a part of a diff when it is drawn for the first time, and the old and the new version separately.
- **Parts of files are enough for the colors.** A diff has only three lines around each change, so a part can start inside a comment or a string. This is noticed for block comments and for the long strings of Python, if they end in the same part. Otherwise a part can have wrong colors, but never a wrong text. We compared parts of 8 and 30 lines with their whole files: in Rust 97%, in JavaScript 94% and in Python 91% of them had nearly the same colors. Whole files would need more from the daemon.
- **Syntax colors have limits, because the code can come from anybody.** Above them, the text stays as it is.
  - 100,000 bytes for one part or code block, which take about 10 ms, and 2,000 bytes for a line. Longer lines were mostly written by a program.
  - Parsing stops after 50 ms, and nobody waits for it longer than 250 ms. It runs in a thread of its own, because a few signs that make no sense can keep the parser busy for seconds before it looks at the time. After three such parts, the rest of a review, or of one block in the output, is not parsed.
  - `guard.rs` refuses texts with hundreds of open blocks in Python, Ruby and YAML. The C code of these grammars can write past the end of a buffer there, which ends the whole program. Check it again when you update one of them.
- **Animations only exist while drawing.** The state of the TUI changes at once, and drawing compares it with what it showed before. So keys never wait, and it does not matter what has hidden or shown a pane.
  - `animation.rs` has the time of the frame. Drawing shows what moves as it is at that time, and asks for the next frame. Without such a request, the loop sleeps as before. If drawing is slow, frames are left out, but the movement ends on time.
  - A side pane slides with its final width over the other panes, which are laid out as if it was hidden. So the text below moves only once: at the start if a pane hides, and at the end if it appears.
  - A click on a moving pane does nothing, except on the button that hides and shows it. During the movement and 400 ms after it, other clicks only count if the same thing was there before.
  - Only another order of the cards starts a movement on the board. So scrolling, selecting and another width need no exceptions. The columns are drawn with all cards at their final places, where the mouse finds them, and then those that are on their way are drawn where they are now.
  - A click on a moving card does nothing. Where another card was before, a click only counts 400 ms after the movement, because it was probably meant for that one.
  - What draws the sign of a running agent only marks its cell. The marks are replaced when the frame is complete, so signs that are covered or scrolled away need no frames.
- **Heavy commands take turns with locks on files**, not through the daemon, because the sandbox of an agent can block its socket. `turns.rs` has all of it.
  - *A turn is a lock on one of the files in `turns/slots`*, one for each command that may run. The system releases it when the process that holds it ends, so nothing has to be cleaned up after a crash. For our own checks and setup commands, the daemon holds it.
  - *The number of turns can change at any time.* The files stay, because a removed one would lose its lock. `turns/max` says how many turns there are, and whoever wants one counts the locks on all files. So commands that got a turn when there were more still count.
  - *For workers, a program of ours stands in front of the real one.* `turns/bin` has links to `choreographer` with the names of heavy commands. Such a program waits, starts a keeper that holds the turn, and then becomes the real program with `exec`. So the exit code and signals need no work. The keeper ends when that process has ended. The program cannot hold the turn itself, because a server that it leaves behind would inherit it.
  - *What a heavy command starts needs no turn.* The variable `CHOREOGRAPHER_TURN` says so. This also prevents a deadlock.
  - *The order is that of arrival.* Only one command looks for a free turn, and the others wait for its lock. Checks have a line of their own, and workers' commands let them go first for up to five minutes.
  - *`timeout` is in the list too*, so its limit only begins after the wait.
  - *The daemon sees who waits*, because a waiting command locks the file `waiting` in the directory of its run. The daemon then stops the clock of the limits and adds a note to the output.
  - *Problems never stop work.* Without the files, a command runs at once and says why. If `choreographer` is missing, the links lead nowhere and the shell finds the real program.
- **No general "executor" layer in advance.** The worktree code stays in one module, `worktree.rs`. A second environment, such as a container, can shape the interface when we add it.

## Not built yet

- **Another provider for each role or task.**
- **The desktop app.** The TUI, with a simple graph and diff view, came first. The plan is to use gpui, in a crate outside `default-members` so that normal builds never compile it. gpui is not at 1.0 yet, so its version has to be pinned. The documentation of gpui-kit lists no graph or diff view, so we would have to build both.
