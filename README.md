<img src="crates/choreographer-web/page/icons/icon-512.png" alt="" width="128">

# Choreographer

Choreographer runs coding agents in parallel on one project. You describe what you want to a planner, which maintains a graph of tasks. Workers (Claude Code or Codex) do the tasks in separate git worktrees. You review the results, and approved work is merged into the branch `choreographer/integration`.

It is an early version for macOS. See [docs/architecture.md](docs/architecture.md) for how it works and what is not built yet.

![The board with the tasks as cards in the columns On hold, Next, Working, Needs you and Done](docs/board.png)

*Every task is a card. Move between the cards with the arrows, and press `enter` to open one in the panes.*

## Start

You need git 2.38 or newer, Rust and a login for Claude Code or Codex. Claude Code is the default, see [Settings](#settings). Your project must be a git repository with at least one commit, because each worker starts from a commit.

```sh
cargo install --path crates/choreographer
cd your-project
choreographer
```

If the directory cannot be opened, the screen says why and shows the commands that help. Run them in another terminal, then press `r` to try again.

`choreographer init` in the project writes a first `choreographer.toml`, with the settings that fit its files. It is optional.

- `m` writes to the planner. It proposes a plan. `o` shows the proposal, and `a` accepts it.

  ![A new plan: the user describes a small shop in the conversation on the right, and in the middle are the milestones and tasks that the planner proposes, below the buttons Accept and Reject](docs/plan.png)

- The top of the screen says what goes on. **NEEDS YOU** has a button for every decision that waits for you. It pulses softly while something waits, flashes when something new arrives, and stays still while you have one of the decisions open or write a text. It only does so with 24-bit colors. **NOW** says what each running agent does, or why nothing runs. For a worker that reports its progress this is its current step, such as `Task 3: 3/6 Write the tests`. If a worker is free although there are tasks to start, it also says why. Click an item to go there. If not all fit, `+2 more` shows the others.
- The symbol of a task says whether it needs you: `?` a question, `◆` an approach or a review and `✗` a failure do. `●` goes on by itself, `○` waits, `■` is on hold or paused and `✓` is done. The words next to it say what for. While an agent works, its sign turns: `◐`. It stands still as `●` while the agent waits, for example for its turn to run a heavy command, and while another window has the focus.
- A time such as `12m` after the state of a task, in the list, on the board, and in NOW, says since when it is in that state. In NEEDS YOU it says how long a decision has been waiting for you, and a finished task says how long it took from start to end, such as `took 3h 5m`. The details of a task say when the work started and ended, and have two sums, such as `3h 5m in total, agents worked 24m`: the first is the whole time from the start, also while the work waited, and the second only what its agents needed in all runs together. If there is little room, the times are left out first. They are also missing if they are not known, such as for old work.
- If a project wants to run commands, they are listed below NEEDS YOU. `t` allows them, but only after you have seen all of them. The button **t allow these commands** does the same, but asks once more, because a click can be an accident.
- Tasks then start by themselves, in the order of the plan. A task that has to wait, for another task or because a worker changes the same files, lets the next one go first. New tasks are at the end. A number such as `1st` or `2nd` shows the place of a task in the expected order, and the words next to it say what it waits for. To change the order, tell the planner. `o` also takes you to a question of a worker, or to finished work that needs a review.
- The tasks are on the left, the details of the selected task in the middle, and the conversation with the planner on the right. `1`, `2`, `3` or `tab` moves the focus, and the arrows act on the pane that is brighter and has a blue title. A bar at the right edge of a pane shows that it can be scrolled. Drag its handle, or click on the bar beside it to move the handle there. `<` and `>` hide or show the sides, and so do the buttons `‹` and `›` in the titles.
- The list of tasks shows what is still open. The finished tasks of each milestone are behind a line such as `▸ 12 finished`. Click it to show or hide them, or go to it with the arrows and press `enter` or `space`. Work that waits for a review stays visible. The lines are closed when you start the TUI, and one opens by itself when you go to a finished task from elsewhere, such as the search or a link. If the task that you look at becomes finished, it stays visible until you select something else.
- To resize the panes, drag the border between two of them, which has a handle `┃` in its middle. A double click on it brings back the normal width. `+` and `-` make the pane with the focus wider or narrower, where the middle takes from both sides, and `=` brings back all normal widths. While the picture of the graph has the focus, these keys zoom it instead. In a smaller terminal the panes shrink, and your widths come back with its size. Two panes next to each other have a width of their own.
- The widths and the hidden panes are kept for each project in `~/.local/share/choreographer/layouts`. Without the file, you get the normal layout. If the TUI is open twice, the last change wins.
- `Z`, or the button **Z Focus** in the title of the details, switches the focus mode on and off. The pane with the focus keeps its colors, and the other panes are dimmed, the one under the mouse only a little. Text in them stays readable, and pictures stay bright. It lasts until you leave the TUI, and `focus_mode = true` in the [settings](#settings) turns it on at the start. If only one pane is visible, nothing is dimmed, and the mode needs a terminal with 24-bit colors.
- A narrower terminal shows the tasks and one other pane, and `3` or `m` shows the conversation in place of the details. Below 60 columns you see one pane.
- Everything that you or the agents wrote is shown as Markdown, with headings, lists, tables, code and links: the conversation, descriptions and instructions, proposals, questions, the output, notes and summaries. Results of tools, logs and errors stay plain.
- Code has colors in reviews, in the diffs of the output, and in code blocks that name their language: Rust, TOML, JSON, Markdown, shell, Ruby, JavaScript, TypeScript, Python, HTML, CSS and YAML. In reviews and in the diffs of the output, the background and the sign at the start say what was added or removed. If a line only changed a little, the words that changed have a stronger background. Very long parts have no colors for the code.
- The conversation looks like a chat: your messages are on the right, those of the planner, the [architect](#settings) and connected agents on the left, each in its own color. The name and the time are above the first of several messages in a row, and a line shows where a day begins. What happened to a task is a short line in between, such as `✓ Task 3 (Search for products) is merged.`, and the task has the full report.
- A message that you send is there at once. Below it you see how far it is: `○ Sending`, `✓ Sent`, and `✓✓ Read` once the planner works with it. If it could not be sent, it says why, and `m` or a click opens the text again.
- While you read further up, nothing moves. A button such as `↓ 2 new messages` at the end of the conversation, or `G`, goes to the first new one, and without a new one to the end.
- With Claude, the answers of the planner appear while it writes them. Until then, the last line of the conversation says what it does and for how long, such as `Reading view.rs, 12s`. The view follows the text only while you are at its end, and stays still while you select something. When its session has become long, it says `Tidying its notes` after an answer. It then writes down what still matters, and goes on in a new session, which costs less. The conversation stays as it is, and a message that you write meanwhile is answered afterwards. If the planner is interrupted, what it wrote stays and is marked with `○ Not finished`. Codex reports only whole messages.
- When the planner asks the architect, its question has the title `Planner asks the architect`, and the whole answer comes from `Architect`. Until then, the end of the conversation says `The architect is thinking` and for how long, also while the planner works. In a paused or stopped project it says `Waiting for the architect`, because the question may still wait to start. `K`, or the button **K Stop** there, stops it after a question, and if the planner asked, it goes on without the advice. In the conversation about an idea, it is the same.
- To ask the architect yourself, begin a message with `@architect`, in the conversation with the planner or about an idea, also in the first message of a new one. The box then has the title `Ask the architect` in its color. The question has the title `You ask the architect`, and the answer comes from `Architect`. The planner or the agent of the idea stays quiet meanwhile. With your next message or answer to it, it gets everything that you and the architect said. Without an architect in the [settings](#settings), or while it still has a question of the conversation, nothing is sent and your text stays in the box.
- `N`, or the button **N start fresh** below the conversation, lets the planner go on in a new session, for example before a long break. Every step of a long session costs more, most of all after a break. First you see how large the session is, and whether this is worth it yet. The planner finishes its turn, writes short notes and goes on with them, and a line says when it is done. The conversation stays visible. Above 120,000 tokens, the planner does this by itself.
- The output shows what a worker or reviewer did, one block after the other: messages, commands with their results, changed files as a diff, and lists of steps. The mark says how it went: green for finished, red with the error for failed, blue while it runs, and an open circle if the run ended first. Long results are closed: click `+ 34 lines` or the title to open one, and press `e` to open or close all. What a subagent did has a bar `┊` at its left. While the agent works, the last line says what it does now and for how long. The output follows what is new only while you are at its end.
- Very long results show their beginning and end. Everything is in `~/.local/share/choreographer/runs`. Each command shows what it changed in the files, also if it was a script, and for Claude and Codex alike. A closed block names all changed files with the number of added and removed lines. The files are compared after a command has ended, so if several run at the same time, or one goes on in the background, the block says that another command may have made some of the changes. Files that git ignores are left out, and binary files, links and files above 1 MB are only named.
- Click a link to open it in your browser. If its text is not the address itself, or if a part of the address is not visible, a box in the middle of the screen shows where it leads and asks first. The links are also hyperlinks of the terminal, in those that support them, such as kitty and Ghostty: they show where a link leads when the mouse is over it, and open it with their own key and click. As the TUI uses the mouse, you may have to hold shift as well.
- Click the number of a task in a text, such as #85, task 85 or tasks 84 and 56, to open the task. What you are writing stays.
- `L` goes to the next link that is visible in the pane with the focus: an address, the number of a task, an image, or a button that copies code. `enter` opens it, or copies the code, and `esc` leaves the links.
- Workers list the steps of their task and leave short notes: what they did, what they found out and what comes next. While a worker runs, the current step and the newest note are above its output. The view **Progress** has all steps and notes, also after the work has ended. The bar counts finished steps and says nothing about the time that is left. A worker that reports nothing has no such view.
- What you review already fits everything that was merged before. If other work was merged while a worker was busy, both are combined and checked first, and the worker solves conflicts before you see anything, except in [generated files](#settings), which are built again without an agent. If something is merged while finished work waits for you, it is compared again. You only notice this if it does not fit any more: then it goes back to its worker, the last line and the history say why, and your comments move to its next version. Until this is known, the review says "Other work was merged since". You can still approve it, because the merge checks it again. If the work does not fit three times in a row, you decide. You approve work once: if it has to be adapted after that only because other work was merged, an agent compares it with what you approved. You are asked again if something else changed, a check fails, `[review]` wants you to see the files that differ, or the agent is not sure, and the review then says why.
- A review that you open gets the whole width: the tasks and the conversation slide away, and come back as they were when you leave it. `z`, or the button **z show panes**, brings them back during the review, and **z whole width** hides them again. `<`, `>`, `1`, `3` and `tab` bring back one side only, and so does `m` with the conversation. While you only move through the list with the arrows, a review appears beside it. In a terminal with less than 60 columns, nothing changes.
- `f`, or the button **f files** above the changes of a review, lists the changed files with the number of added and removed lines, and of your comments. Below each file are the functions, methods and types with changed lines: `+` was added, `~` changed and `-` removed. The arrows, the wheel and `page up/down` move, `enter` or a click jumps to the first changed line, and `esc` goes back to where you were. The languages are Rust, Ruby, Python, JavaScript and TypeScript, also with JSX. Something that was moved or renamed is listed as removed and added, because nothing is guessed. Changes outside of functions and types, such as imports, only count for the file. The line above the changes names the file and the function of the cursor. **Changes so far** has the same list, with files only.

  ![Finished work with the title Review, its summary, its changed files and the buttons Approve, Request changes and Reject](docs/review.png)

  *Press `a` to approve the finished work, `r` to request changes, or `x` to reject it.*
- At the top of a review, `☆` marks what your [connected agents](docs/mcp.md#reviewing-finished-work) recommend about this version: to approve it or to request changes, with the name of the agent and its reason. Nothing is decided by that. It scrolls away with the summary, and a `☆` above the changes reminds you of it. One that arrives while you read moves neither the cursor nor your comments. If a connected agent sent the work back before, the review says below it what the agent asked for.
- `x`, or the button **x Reject**, rejects finished work, from the review and from the other views of the task. A box asks why, and you can leave it empty. Your comments are not sent, and the branch of the work is kept. The task is then on hold with your reason, so that nothing starts until you release it with `H`. If one worker did several tasks together, all of them are on hold.
- **Changes so far**, next to the output, shows everything that a worker has changed since it started, while it still works. It looks like a review and has the same keys to move, but you cannot comment or approve there. It follows the files at most once a second, also while a command still runs, and stays at the line that you read. `▌` marks what is new since you last looked, until you leave the view and come back. While a worker waits for an answer, you see its last state. When the work is finished, the review takes the place of the view, and for two seconds the keys that decide only say so. Very long files are named with their number of lines, and the review has all of them.
- `v` switches the details between the worker's output, its changes so far, its progress, its approach, its instructions and the review. `g` shows the graph of the open tasks. While it has the focus, `d`, or a button such as **d Show 42 finished** above it, adds the finished tasks and hides them again. In terminals that can show pictures, such as Rex, kitty and Ghostty, the graph is a picture of all these tasks. Zooming in shows more of the title and of the state, not larger letters. Each box also has the name of the task's milestone, except for small ones in the picture and where a long state leaves no room. Small boxes have the number, the beginning of the title and the color of the state, and the smallest only the number and the color. `s`, or the button **s Show as text**, switches to the text and back until you close the TUI. The wheel zooms the picture towards the pointer, dragging moves it, and shift with the wheel or a sideways swipe moves it sideways. `+` and `-` zoom around the selected task, or around the middle if it is not visible, and `=` shows everything again. The buttons **+ Zoom in**, **- Zoom out** and **= Show all** do the same, and show only their keys if there is little room. The text keeps its size: there the wheel and dragging move it. `f`, or the button **f Fill window**, gives the graph the whole window. `f` again, **f Show panes** or `esc` brings back the panes, and so does opening a task or showing another pane. The zoom and its place stay until you close the TUI, and the graph fills the window again the next time, unless you left that with `f` or `esc`. The graph of a proposal always shows every task that it adds or changes. If not all tabs fit, `+2 more` shows the others, and the open one stays visible wherever there is room for both.

  ![The graph of all tasks in the whole window: boxes in the colors of their states, with arrows from each task to those that need it, and below them the description and the links of the chosen task](docs/graph.png)

  *The graph as text, after `f` for the whole window and `d` for the finished tasks.*
- The instructions of a task list the tasks that it **Needs**, **Waits for** and is **Needed by**, each with its state. Click one to open it, or select it with `]` and `[` and press `enter`. `backspace`, or a button such as **Back to 73**, leads back to the task and the place in its text that you came from, also over several steps. Selecting a task in the list, on the board or in the graph starts again, without a way back. A list of more than six tasks shows five, those that are not done first, and a line such as `+4 more, 3 done` shows the rest. While you look at a proposal, the states are still those of the current plan.
- `/plan` in a message to the planner starts an **idea**, such as `/plan Regular customers get a discount`. You discuss it before any task exists, with an agent of its own that reads the code and the plan but changes nothing. `i`, or the button **i ideas** at the bottom, shows all ideas next to the conversation of the chosen one. The arrows or a click choose, `enter` writes, `n` starts a new one, and `esc` or `i` goes back. Each idea keeps its messages, its position and your unsent text. `x` closes an idea without tasks, after a question, and `r` opens it again. The button says how many ideas wait, because their agent answered, asks, has a draft for you or failed. Below 100 columns you see either the list or the conversation. The search does not find messages of ideas.
- The **open questions** of an idea and the **decisions** so far are next to its conversation, each decision with `(you)` or `(agent)` for who made it. `a`, a click on the question or its button **Answer** opens the same list as for a question of the planner, and you can also answer with a message. `tab` goes to the next question, `X` dismisses one without an answer, and `J` [lets the architect decide](#let-the-architect-decide). `[` and `]` or the wheel scroll. In a window with less than 110 columns, `v` or a click above the conversation switches to them. An idea with open questions is in NEEDS YOU, such as `? Idea: Coupons for regular customers`. `d`, or the button **d let the agent decide**, ends the discussion after a question: the agent withdraws its questions, decides what is open and drafts the tasks. Nothing is in the plan yet.
- The **draft** of an idea is below its decisions: the milestones and tasks that the agent would add, each task with its number in the draft, its description and what it comes after. `1` is a task of the draft, and `#12` is one of the plan. When the agent changes the draft, `(new)`, `(changed)` and `(removed)` say what is different since you last wrote or answered. When the agent has finished a draft and has no open question, the draft is in NEEDS YOU, such as `◆ Draft: Coupons for regular customers`, until it is in the plan or gone, or the idea is closed. A click there, or `o`, only shows it. `A`, or the button **A Put into the plan**, adds the tasks after a question. This ends the discussion, closes questions that are still open, and the planner prepares the tasks. If the draft does not fit the plan any more, you see why, and can ask the agent for a new one. Afterwards the tasks of the idea are listed in place of the draft. A click opens one, or `L` selects it and `enter` opens it.

  ![The ideas: a list on the left, the conversation about a discount in the middle, and its open question, decisions and draft with three tasks on the right](docs/ideas.png)

  *Press `a` to answer the question, `enter` to write to the agent, or `A` to put the draft into the plan.*
- `b`, or the button **b Board** above the tasks, shows all tasks as cards in five columns: **On hold**, **Next**, **Working**, **Needs you** and **Done**. The top card of Next starts first. On hold shows first the paused work, then the tasks that you or the planner put on hold, and below them the tasks that wait for one of these. The arrows move between the cards, and `enter` or a second click shows a card in the panes, where you can decide about it. `b` or `esc` closes the board. A narrower terminal shows some columns only as a title or a button, which opens them.
- `u`, or the button **u Usage** in the title of the details, shows what tokens were used for: today (`d`), in the last 7 days (`w`) or in all time (`a`). A chart shows when, and `[` and `]` or a click on a column show its exact numbers. A bar shows on what kind of work: **Work** is the first work on a task, **Conflicts** resolves conflicts with other merged work, **Failed checks** repairs work whose checks failed, and **Requested changes** makes the changes that you or a reviewing agent asked for. **Planning**, **Architect**, **Reviews** and **Other** are the rest. A run that goes on after a question or an interruption keeps its kind, runs from before this was recorded count as **Work**, and kinds that used nothing are left out. Below are all tasks and the planner, the largest first, and `s` shows milestones instead. `g` switches to a map, in which each task is as large as its share. `enter` or a click shows the tasks of a milestone, or the runs of a task with their models, times, steps and tokens, and from there `enter` opens the task. `esc` goes back. Charts and order are about **new context** and **output**. **Cached** tokens, which an agent reads again at every step, cost much less but are many more, so they are only a number, until `c` includes them. `$` shows dollars instead of tokens, everywhere in this view. They are the list prices that Claude reports, and with a subscription not what you pay. Codex reports no cost, so its runs are `unknown` there. `≥` means at least this much, because some runs were cut off, still go on or reported nothing. Merges without an agent are not counted. Steps are not known for Codex.

  ![The usage of the last 7 days in tokens: a column for each day, a bar with the kinds of work, and the tasks with the largest first](docs/usage.png)

  *Press `d`, `w` or `a` for another period, `$` for dollars, or `enter` for the runs of a task.*
- `f` in the runs of a task or of the planner shows **what fills the context** of the agent at the end of a session: instructions, files, output of commands, results of other tools and its own text, and below that the largest single items, such as a file that was read three times. A session goes on over several runs, for example when you send work back. `[` and `]` show the sessions of the reviewers, or earlier ones. The size of the whole context and of the instructions is measured, and `~` marks what is estimated from the length of the text. **Not visible** is what is left, such as thoughts. If the context was compacted, you see what is there since then. Codex does not report the size, so there you see only the estimated parts.
- To change which task starts first, drag its card up or down in **Next** or **On hold**, or select it and press `shift+↑` or `shift+↓`. A line shows where the card will be, and the column scrolls while you hold the card at its upper or lower edge. `esc` cancels. Work that has begun goes first, and a task still waits for the tasks that it needs, so some places cannot be reached. Then the line is at the closest possible place, and the last line of the screen says why, such as “#85 still waits for #63”. A task on hold stays on hold.
- `/`, or the button **/ find** in the first line, finds a task while you type: by its number, by parts of words in its title or description in any order, and also with a small typing mistake. The best match is at the top. A word such as `running`, `next`, `on hold`, `paused`, `needs you`, `review`, `conflicts`, `fixing`, `failed`, `merged` or `cancelled` limits the list to tasks in this state, followed by those with the word in their title, and works together with other words, as in `running colors`. The arrows and the wheel move, and `enter` or a click goes to the task: on the board and in the graph if it is visible there, otherwise in the list and the details. `esc` or a click beside it closes the search, and nothing has changed. Without a text, it offers the tasks that you looked at last, and then what runs and comes next.
- The same field finds everything else that was written in the project: messages of the conversation, instructions, questions of workers with their answers, comments of reviews, summaries of finished work, and the log. The results are below the tasks, grouped by kind, each with its passage, its task and its age. All words have to be in the same text, in any order and without regard to case and accents, and the beginning of a word is enough. Words for states limit only the tasks. `enter` or a click opens the text at the passage and marks it for a moment, also in an old part of the conversation. A log entry opens the task that it names. Of the instructions, only the newest version is found, and what belongs to a cancelled attempt is not found any more once a new one has started.
- `H`, or the button in the details, puts the selected task on hold, so that it does not start. You can say why, or leave that empty. `H` again releases it at once.
- If its work has begun, `H` pauses it instead, also for a whole group and for work that you added with `n`. The worker stops, and keeps its files and its conversation. The task then says `paused by you` or `paused by the planner`, with the reason, and `H` again lets it go on as soon as a worker is free. Paused work takes no place of a worker and holds back no other task that changes the same code. A question or an approach of paused work is not in NEEDS YOU. You can still answer it in the details, but the worker goes on only after `H`. A pause of more than about an hour costs more tokens, because the context of the worker has to be loaded again. Work that waits for your review, is being merged or has failed cannot be paused. `p` still pauses the whole project.
- `w`, or the button **w write to worker**, sends a message to the worker of the selected task, for example “also make the tabs look like buttons”. A running worker stops what it is doing, reads the message and goes on with its files and its conversation. If its work waits for its next turn, is paused or has failed, it reads the message when it goes on. The box says which of these applies. The output shows each message with who wrote it, when, and whether the worker has read it, also those of the planner and of connected agents. The review shows the messages that the worker has read below its summary. If a message cannot be sent, because the worker has asked something or handed in its work, the text stays and you see what to do instead.
- If your settings offer models for tasks, the instructions of a task say which one it uses, who chose it and why, such as `Model: small (Claude, Haiku 5.5), chosen by the planner: only a text changes`. `M`, or the button **M model**, opens the list to choose another one or the default, until a worker has the task.
- A worker can show its **approach** before it changes anything: what it will do, and what it has to know first. The instructions of a task say whether its worker does, and who decided it: you, the planner, or the setting `approach_first`. `F`, or the button **F approach first**, switches it until a worker has the task. In a group, one task that needs it is enough for all of them. While the worker reads, its state is `prepares its approach, changes nothing yet`.
- The planner can give several small, related tasks to one worker as a group. You then review and approve them once, and they become one commit. The details of each task link to the others under **Done together with**, and its card on the board says “with 5 and 6”. All tasks of a group have the same state, and they move together when you change the order. The summary begins with the result of each task. One that was not done opens again when the rest is merged. If you cancel the work, all of them open again. `U` dissolves a group that has not started, and each task then starts on its own.
- What needs you is decided in one place, at the top of the details. It has the color, the symbol and the title of the open item in NEEDS YOU, says what to do, and has a large button for each answer: `a` accepts, answers or approves, `r` requests changes, comments on an approach or tries failed work again, `x` rejects a proposal or finished work or dismisses a question of the planner, and `c` cancels work that is not finished. `J` [lets the architect decide](#let-the-architect-decide) a proposal or a question. The most likely answer is green, and one that throws something away is dark red. The place stays while you scroll and while you switch the view. If checks failed, or if an answer is not possible now, it says so.
- A question of a worker opens as a list of answers, with what follows from each. Below it, `★` marks what the worker or the planner recommends, and why, each in a color of its own. `☆` marks what one of your [connected agents](docs/mcp.md#recommendations) recommends, with its name. The arrows move, and a number or a click chooses. Only `enter`, or a click on its button, sends. If you can choose several, `space` or a click switches an answer on or off. The last entry is always **Write my own answer**, and `c` adds a comment. Several questions come one after another, `←` goes back, and you see all answers before you send them together. A row above the question shows all of them and which have an answer (`✓`), and a click goes to one. `J` lets the architect decide, and keeps what you have chosen. `esc` leaves the list and keeps it, too, until you leave the TUI. The text of the question can be selected and copied, but the answers are buttons. A question without answers to choose from opens a text box directly below it.

  ![A question with a list of numbered answers, where the worker and the planner each recommend one with a star](docs/question.png)

  *Choose an answer with the arrows and press `enter` to send it.*
- An approach that waits is in NEEDS YOU as `◆ Approach`, and the view **Approach** shows it with its questions. `a` approves it, and the worker starts. If it has questions, you answer them in a list, and its last step approves. `page up/down` also scroll the approach below this list. `r` comments: the worker gets your comment with the answers that you have chosen so far, and writes a new version. While a comment is unsent, you cannot approve. The view stays after your decision, with your answers and your comment, so that you can compare the finished work with it.

  ![An approach with its text and the buttons Approve, Comment and Cancel this work](docs/approach.png)

  *Press `a` to approve the approach, `r` to comment on it, or `c` to cancel this work.*
- The planner asks you in the same way when a decision is yours. Its question is in NEEDS YOU, such as `? Planner: Where do we store orders?`, and in the conversation, where a click opens it as well. It waits until you answer it, also after a restart, and the planner goes on with other things meanwhile. To answer nothing, leave the list with `esc` and press `x`. You can also just write to the planner, which takes a question back once it is settled.
- A confirmation replaces these buttons: `y` means yes, and `n`, `esc` and every other key mean no. A question that is about something else, such as leaving, stopping everything or opening a link, is in a box in the middle of the screen.
- After a decision, the place says what happens now and offers the next item, which `o` or a click opens. Nothing opens by itself. The message goes away when you do something else, but not when you scroll.
- A button that has just appeared ignores clicks for a moment, so that a double click or a click on what was there before decides nothing.
- The last line of a pane has the keys for this pane, and the last line of the screen those that work everywhere. A text box has its own keys. In a low pane, a long title is cut, and the instructions start with all of it.
- In a text box, `enter` sends and `ctrl+j`, `shift+enter` or `alt+enter` starts a new line. The usual keys to move, select and undo work, and so does the mouse. `ctrl+u` clears the box. While you write, the wheel scrolls whatever is under the mouse, and `page up` and `page down` scroll the text beside the box.
- `ctrl+g`, or its button in a text box for longer texts, opens the text in your own editor: `$VISUAL`, or otherwise `$EDITOR`. Save and close it, and the text is in the box, where only `enter` sends it. The agents go on meanwhile. If the editor ends with an error, such as with `:cq` in vim, the box keeps its text. An editor with a window of its own must wait until you close the file, as in `export EDITOR="code --wait"`.
- `esc`, or a click on something else, leaves a text box and keeps the text as a draft. A mark shows where unsent text is, and the key that opened the box, or a click, continues it. Drafts are lost when you leave the TUI, so `q` asks first. If the question, the review or the proposal is gone, its draft is dropped with a notice and never sent to anything else.
- `esc` goes back. A proposal that you leave like this, to decide later, still waits, and `o` shows it again.
- `?` shows a short list of the keys that work where you are now, such as in a review or on the board, in a box above the screen. `?` again, or the button **? All keys**, shows the complete help: the steps, all keys and the states of a task. `esc` closes either one. In both, `b`, `u`, `i`, `P` and `T` go there, and every other key or a click beside the box only closes it.
- The mouse works too: click panes, tasks, views, lines of a review, boxes of the graph and every button. `▸` marks what is open. A tab, which shows something else, has an underlined name, and a button, which does something, has none. Click again to open what is selected. Drag the graph to move it, or a border to resize the panes. What you click reacts when you release the button, so that a drag does nothing by accident. Every key that a hint or a sentence such as “Press o” names is a button, too, except in the help.
- What a click would press gets a little brighter below the pointer. In kitty, Ghostty and other terminals that know OSC 22, the pointer is a hand over buttons and links, a double arrow over the border between two panes, and a text cursor in a text box.
- With a Claude subscription, the first line shows what is left of its limits for five hours and seven days, and when they reset. This is the last report from Claude, which comes while agents work. Your other programs use the same limits, so less can be left by now. An old report shows its age.
- **If Claude reports that a limit is reached, nothing new starts with Claude until it resets.** NOW and the waiting tasks then say, for example, “Claude limit reached, continues at 00:20”, in the time of your computer. This is no error, and you need not do anything: the work goes on by itself in the same session, also after the computer slept or the daemon was restarted. As always, the project has to be open for this. Messages to the planner are kept and answered then.
  - `R`, or the button **R try now**, tries it at once in all projects, because a limit can be lifted earlier. If it is still reached, the work waits again.
  - Work with the other provider, merges and checks go on, and nothing that runs is stopped. If Claude still allows use beyond the limit, nothing waits.
  - If Claude does not say when the limit resets, it is tried again every 15 minutes. A weekly limit for Opus or Sonnet only stops agents with the same model in your settings.
  - Codex only says in the text of an error that its limit is reached, so this work still fails, and `r` tries it again.
- **If Claude Code or Codex is missing, logged out or too old, nothing new starts with it until you have solved that.** NOW and the waiting tasks say what to do, for example “Claude is not logged in, run `claude auth login`”, and the history says more. The work then goes on by itself within 15 minutes, or at once with `R`. The daemon keeps the environment that it was started with, so after you set or correct `ANTHROPIC_API_KEY` or `CODEX_API_KEY`, run `choreographer daemon stop` and start `choreographer` again from there. Codex does not use `OPENAI_API_KEY` here.
- Next to each agent that runs, NOW shows its model, such as `Task 3, Opus 5.6`, if there is room. The output of a task shows the model of its current or last run, and which others earlier runs used. The title of the conversation shows that of the planner. It is the model that the agent reports, which can differ from your settings. Codex does not report one, and runs from before this was recorded have none.
- Without known limits you see the usage instead, such as `$1.20`. It is what the agents report for their runs, and with a subscription not what you pay. `$1.20+` means at least this much, because some runs ended without a report. Codex never reports a cost, so its usage is `unknown`. `choreographer status` always shows the usage of each project, and which reached limit its work waits for.
- `E` shows what [connected agents](docs/mcp.md), your own Claude Code or Codex sessions, may do in this project. `choreographer.toml` can only ask for a permission, see [Settings](#settings). It counts after you confirm it here: `enter` or the button **Confirm**, then `y`. `enter` or **Revoke** takes it back at once, and it stays revoked until you confirm it again. A permission counts for every connected agent of the project, because their names cannot be verified. When the file asks for something new, a quiet line at the top says so until you have opened this window. It holds up no work.
- **What connected agents decided for you** is in the same window, under **Decisions**: `tab` or a click switches between it and **Permissions**. Each entry has the agent, the time, the task or idea, the question, the answer and the reason. When there are new ones, the first line shows a button such as **E 3 new decisions** everywhere, and nothing else: no notification, and no work waits. A click on it opens the list, and so does `E`, unless a new permission is requested.
  - `enter` goes to the task, the idea or the question. `r` marks an entry as read, and `a` all that you have seen. One that has just arrived stays unread, and does not move the list: **G ↑ 1 newer** goes to it. `page up/down` scrolls a long entry. Older ones are loaded when you come near the end, so the whole history stays available.
  - In a terminal with less than 90 columns, `enter` first shows the entry in place of the list, and `esc` goes back.
  - Tasks, conversations and ideas also say when a connected agent has decided, such as “Answered by Codex, a connected agent”. The output of a task says “Approved by” or “Sent back by” for finished work, with the changes and the reason, also after it is merged. The name is what its program calls itself and is not verified.
- `T`, or the button **T themes** in the complete help, opens the list of color themes: Choreographer (the default), Catppuccin Latte, Frappé, Macchiato and Mocha, Gruvbox dark and light, Tokyo Night, Nord, Dracula, Rosé Pine, and Solarized dark and light. The whole screen shows each theme while you move through the list. `enter` or a click uses one, and `esc` or a click beside the list goes back to the one before. This is only for trying out: it is written nowhere and lasts until you leave the TUI or change the theme in the settings. Colors that would be hard to read are a little stronger than in the original palette.

  <table align="center">
    <tr>
      <td align="center" width="33%"><img src="docs/themes/catppuccin-mocha.png" width="270" alt="The review of finished work in the theme Catppuccin Mocha, with its buttons and changed lines"><br>Catppuccin Mocha</td>
      <td align="center" width="33%"><img src="docs/themes/gruvbox-dark.png" width="270" alt="The review of finished work in the theme Gruvbox dark, with its buttons and changed lines"><br>Gruvbox dark</td>
      <td align="center" width="33%"><img src="docs/themes/solarized-light.png" width="270" alt="The review of finished work in the theme Solarized light, with its buttons and changed lines"><br>Solarized light</td>
    </tr>
  </table>

- To keep a theme, add it to your [settings](#settings). The list shows the line for it, and `y`, or the button **y copy**, copies it. Put it into `config.toml` for all projects or into `choreographer.toml` for one, above the first `[table]`, because TOML would otherwise read it as a part of that table. If the file has a `theme` already, replace it.
- `a` in this list, or the button **a Follow light and dark**, uses one light and one dark theme. The list marks them with `light` and `dark`. A light theme that you choose replaces the light one, and a dark theme the dark one. Choreographer asks the terminal for its background at the start and when the window gets the focus. If the terminal does not tell it, such as in tmux, the dark theme is used, and the list says so. The switch is off by default.
- You can define themes of your own, see [Your own themes](#your-own-themes).
- The colors and the themes need a terminal with 24-bit colors, such as kitty or Ghostty (`COLORTERM=truecolor`). Others get the 16 terminal colors on their own background, without colors for code, and `NO_COLOR=1` turns all colors off.
- `p` pauses the project: work that runs is finished, but nothing new starts, and the planner ends its turn and answers no new messages. A pause stays when you leave and come back. `S` stops everything at once and leaves. The work is kept, and goes on when you open the project again.
- While the project is paused or stopped, a line below the first one says so in every view, with what still runs. `p`, or its button **p resume**, lets the project go on. You can still write to the planner and about ideas: the messages are kept and answered then, as a line at the text box says.
- `q` leaves. Work that has started finishes in the background, but nothing new starts until you come back.
- Merged work stays on the branch `choreographer/integration` until you promote it. The first line shows how much waits, such as **P Promote 5 tasks to main**. `P`, or a click there, lists these tasks and the number of commits, and `enter` or a click opens one. `P` again, or the button **Promote**, asks once and then moves your main branch forward by exactly these commits. If that is not possible, for example because of changes that you have not committed, the list says why and what to do, and nothing is changed.
- `choreographer promote` does the same in a shell, with everything that is merged. Nothing else touches your branches, and nothing is ever pushed.
- If the merged files have no `AGENTS.md`, a line at the top says so, because agents then have to explore the code for each task. `A`, or **ask the planner**, sends the planner a message that asks for a task to write a short one. You decide about its proposal as usual. `D`, or **do not show again**, only removes the line. Both end it for good in this project. For Claude, a `CLAUDE.md` or `.claude/CLAUDE.md` is enough. Codex does not read these. The line is not there if the project has fewer than 10 files, if the window is small, or while something below NEEDS YOU has to be read first.

`choreographer graph` prints the open tasks of the plan as the text of a graph, with their states and an arrow from each task to those that wait for it. Each milestone is a box around its tasks. The text is for [D2](https://d2lang.com), or for [Graphviz](https://graphviz.org) with `--format dot`. `--flat` leaves out the boxes, and `--all` adds the finished tasks. It only reads, so no work starts. To make a picture, install one of the two programs:

```sh
choreographer graph | d2 --pad 20 - plan.svg
choreographer graph --format dot | dot -Tsvg -o plan.svg
```

This is an excerpt of the text for D2. `# ...` stands for lines that are left out here, such as the colors of the states:

```
direction: right
# ...
m1: "Checkout" {
  class: milestone
  t4: "4 Store orders in the database\nneeds your review" {class: needs-you}
  t6: "6 Send a receipt by mail\nworking" {class: working}
  t7: "7 Refund an order\nafter 4, 6" {class: waits}
  # ...
}
# ...
m1.t4 -> m1.t7
m1.t6 -> m1.t7
```

And this is the picture that D2 makes of the whole text:

![The open tasks of a small shop, drawn by D2: the milestones Accounts and Checkout as large boxes, in them the tasks with their numbers, titles and states, in blue what is worked on, in yellow what needs a review and in violet what is on hold, and arrows to the tasks that wait for them](docs/plan-graph.svg)

If arrows cross tasks in the picture of D2, `d2 --pad 20 --layout elk - plan.svg` draws them around the tasks, but the picture gets wider.

`choreographer --help` lists the other commands. To plan from another Claude Code or Codex session, see [docs/mcp.md](docs/mcp.md).

You can also ask the planner, the agent of an idea or the architect how Choreographer works or is set up. They look it up in this file and in [docs/mcp.md](docs/mcp.md), in the version that belongs to the daemon that runs, and so can your connected agents. They can also read which [settings](#settings) apply to the project now, and whether each comes from `choreographer.toml`, `config.toml` or the default. So you can ask, for example, for a cheaper model for conflicts: the agent answers with the exact lines and the file, and you change the file yourself.

**Workers are not isolated from your computer.** They run with Claude Code's `auto` permission mode, which is a check and not a container, or in Codex's `workspace-write` sandbox, which still lets them read your files. Use Choreographer only on projects that you trust.

**A repository's own agent settings do not apply**, also if you trust it in Claude Code or Codex, because they could run code without asking you. This is about `.claude/settings.json`, `.codex`, and skills with hooks or embedded commands. The output of a run says what was left out. If you want such a hook, put it into your own settings in `~/.claude` or `~/.codex`, which always apply, or use a [check](#settings). Instructions such as `CLAUDE.md` and `AGENTS.md` still count. If something was left out, agents read some of them and the skills as ordinary files.

### Let the architect decide

If you have an [architect](#settings), you can leave a single decision to it: an open proposal, or a question of a worker, the planner or the agent of an idea. Press `J`, or click **Let the architect decide** beside the other answers, also while the list of answers is open. It works at once and asks nothing.

- Meanwhile, the same place says `The architect decides this` and for how long, or `Waiting for the architect` if the project is paused or has a problem. It does not need you then, so it is not in NEEDS YOU, and a task says `the architect decides`. An idea is left out if the architect has all of its open questions.
- `J`, now **Take it back**, stops the architect. What you had chosen or written before is still there. If the architect has something else in the same conversation, this stops as well, so you are asked first. You can also just decide yourself.
- If it decides, the conversation shows the decision with its reason. If it leaves the decision to you, or if something fails, this is in NEEDS YOU again, with its advice or the reason above the answers, and you can let it decide once more.

On your phone, **Let the architect decide** is above the other buttons of an open proposal or question, and becomes **Take it back** while the architect has it. What it decides is not in the Inbox. You find a proposal at the top of the plan, and a question at its task, in the chat or in its idea. What you hand over in the Inbox stays there until you leave it, so you see what happens, can take it back, or can read the decision.

It never decides by itself. Approaches, finished work and drafts of ideas are always yours, and so is a question that the planner still looks at first.

## On your phone

`choreographer web` serves a page for your phone, through [Tailscale](https://tailscale.com). This web app starts with the Inbox, which has everything that waits for you in all your open projects. Tap the name at the top to see your projects with their states, and to open another one. The button beside the name pauses, resumes or starts the project. This header is the same at all five places.

<table align="center">
  <tr>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/inbox-dark.png">
        <img src="docs/phone/inbox-light.png" width="240" alt="The Inbox: the switch between all projects and the current one, and finished work that waits for a review. Above it is the header with the project, its state and the limits">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/project-dark.png">
        <img src="docs/phone/project-light.png" width="240" alt="The plan as a list: a card for each milestone with its progress, and in it a row for each task with its state, one of them in orange because it needs a review. Running tasks show their current step">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/review-dark.png">
        <img src="docs/phone/review-light.png" width="240" alt="Finished work to review, with its summary, its checks, two images, the first changed file and the buttons Reject, Request changes and Approve">
      </picture>
    </td>
  </tr>
</table>

**Inbox**, the first place in the bar at the bottom, shows what waits for your decision and the problems of your projects, in the same words as NEEDS YOU in the TUI. Each item says what it is, its project, its task and how long it has waited. Tap a question, a new plan, the approach of a worker, finished work or failed work to decide about it, and you are back in the Inbox afterwards. Tap an idea to open its conversation with its question at the end, or its draft to read it and put it into the plan. If the item belongs to another project, the page switches to that project. The switch at the top shows all projects or only the current one, and each device remembers your choice. The Inbox only knows the projects that you have opened on the page since you started `choreographer web`, and never opens one by itself, because that can start work. If none is open, it says so.

**Plan**, the second place, shows the tasks below their milestones with their states, also in the words of the TUI. **NOW** marks those that an agent works on, with its step. Tap "12 finished" to see the finished ones.

With a Claude subscription, the button at the top right, such as `5h 61% · 7d 63%`, shows what is left of its limits for five hours and seven days. Without them, it says "Usage". Tap it to see when they reset and how old the last report is. If a limit is reached, the waiting tasks and the planner say until when, in the time of your computer. **Try now** is only in the TUI.

Below the limits are graphs of what this project used today, in the last 7 days or in all time, in the time zone of your phone. The numbers are the same as in the TUI:

- **Over time**: new context and output. Tap a column for its exact numbers, or slide a finger to the next ones. A `?` means that something was used, but nobody knows how much.
- **By kind**: the shares of work, conflicts, failed checks, requested changes, planning, architect, reviews and other. Kinds that used nothing are left out.
- **Highest usage**: tasks or milestones. Tap a task to open it.

"Dollars" shows list prices, which are not your bill with a subscription. The map, a chart with cached tokens, the single runs of a task and what fills the context of an agent are only in the TUI.

For a question, choose an option and add a comment if you like, or write your own answer. If several questions belong together, answer all of them and send them at once. What you have not sent stays when the browser loads the page again, until you close its tab. You can also dismiss a question of the planner.

For a new plan, you see who proposes it and why, and then each task and milestone that is added, changed or removed. Specifications are closed at first: tap one to read it. For a changed text, you can also open the one until now. "Accept" needs one tap. "Reject" asks for a comment for the planner, which may stay empty. If the plan changes while you read, the page shows the new state, and you can accept it after "Read it again".

Agents that you have connected can recommend an answer. At a question and above an approach, `☆` marks this, with the name of the agent and its reason. What the worker or the planner recommends has a `★`. A recommendation decides nothing and changes nothing that you have chosen or written.

For an approach, answer its questions, if it has any, and tap "Approve". Or tap "Comment" and say what has to be different: the answers that you have chosen are sent, too. You cannot approve while you have an unsent comment. If the worker hands in a newer version while you read, the page says so, and you decide when to go to it.

Connected agents that you have allowed to decide do so without you. The conversation with the planner and the details of a task then say who it was, such as "Answered by Codex, a connected agent" or "Approved by Codex, a connected agent", also after the work is merged. While there are decisions that you have not read, **Plan** has a button such as "3 new decisions". It opens the list of all decisions, the newest first, each with its question and answer, or what was decided about an approach or finished work, and the reason. Tap a task to open it. "Mark as read" is for one decision, and "Mark all as read" for all that you have seen: one that has just arrived stays new, and waits behind "Show 1 newer". What you have read is the same in the TUI. If nothing is new, "Decisions of connected agents" at the end of the list of tasks opens it. You can only confirm the permissions of these agents in the TUI.

For finished work, you see its summary, the checks and then the changes, file by file. Above the summary, `☆` marks what your connected agents recommend about this version, and below that you see what they asked for if they sent the work back before. Nothing is decided by a recommendation. While it is scrolled away, "☆ recommendation at the top" above the buttons leads back to it. One that arrives while you read does not move the text, and keeps your comments. Tap the name of a file to open or close it, and a failed check to read its output. Long files are closed at first. Code has colors, as in the TUI. The background says which lines were added or removed, and is stronger behind the words that changed.

If you have decided about an earlier version of the work, two buttons above the changes choose what you see: **All changes**, or **New since your review**, which is only what the worker has changed since then. What others merged in between is left out. If the merged work changed the same places, the page names these files: there you also see how the work was fitted to it, with the conflict markers of Git. The buttons are not there if there is nothing to compare, such as at your first review.

Tap a line of the changes to comment on it, or the sign beside the name of an open file to comment on the whole file. "Add" keeps the comment, and shows it below its line. Tap it to change or remove it. A closed file says how many comments it has. A long press on a line still selects its code. With a keyboard, the tab key goes to the lines of a file, the arrow keys move between them, and `enter` comments. Then:

- **Approve** merges the whole work, whichever changes you look at. If a check has failed, the page asks once more.
- **Request changes** sends all your comments to the worker at once, and asks for one about the work as a whole, which may stay empty if there are others. You cannot approve while you have an unsent comment.
- **Reject** cancels the work and puts its tasks on hold until you release them in the TUI. The reason may stay empty.

If there is a new version of the work while you read, the page says so, and you decide when to go to it. Your comments on lines do not move to the new version, because the lines can be different there. They are listed above the changes with their old places, and are sent with the others unless you remove them. Comments on lines that only the other button shows are listed there, too.

For failed work, you see why it failed and the last output of its worker, whose lines open in the same way. "Show earlier entries" leads back to the beginning. **Try again** lets the worker go on, without another question. **Cancel the work** asks once more, and keeps the branch of the work.

<table align="center">
  <tr>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/question-dark.png">
        <img src="docs/phone/question-light.png" width="240" alt="A question of a worker about passwords, with its answers to choose from and the recommendations">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/planner-dark.png">
        <img src="docs/phone/planner-light.png" width="240" alt="The conversation with the planner: reports about merged tasks, a message of the user about receipts, the answer with a small table, and the field to write in">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/phone/graph-dark.png">
        <img src="docs/phone/graph-light.png" width="240" alt="The graph as rows: one task in each, with an icon and its state, and lines at the left that lead to the tasks that wait for it">
      </picture>
    </td>
  </tr>
</table>

**Chat**, the third place in the bar at the bottom, is the conversation with the planner. You see its newest 200 messages, what the planner does now, and its text while it writes. A soft light moves through its name and its icon while it works, also while you are elsewhere. Reports about tasks are one line each, and "Answer" below a question opens it.

When the planner asks the [architect](#settings), its question has the title `Planner asks the architect`, and the whole answer comes from `Architect`, in its own color. Until then, the end of the conversation says `The architect is thinking` and for how long, or `Waiting for the architect` if the project is paused or has a problem. **Stop** in that line asks first, and the planner then goes on without the advice. In the conversation about an idea, it is the same, and the list says `asks architect`.

To ask the architect yourself, begin a message with `@architect`, to the planner, about an idea or as the first message of a new one. As soon as the field begins with it, it has the title `Ask the architect` and the color of the architect, so you always see who gets the message. The question has the title `You ask the architect`, and the answer comes from `Architect`. The planner or the agent of the idea stays quiet meanwhile, and gets everything that you and the architect said with your next message to it. Without an architect in the [settings](#settings), or while it still has a question of the conversation, the page says so above the field and sends nothing.

The button with the young plant at the top, **Start fresh**, lets the planner go on in a new session, like `N` in the TUI. First you see how large the session is, and whether this is worth it yet. The planner finishes its turn, writes short notes and goes on with them. The button is not there while a fresh start waits or runs, without a session, and in a paused or stopped project.

Write to the planner in the field at the bottom. Enter makes a new line. The button with the arrow, which appears when you write, sends, and so does Ctrl+Enter, or Cmd+Enter on a Mac. Code in `backticks` and between lines with three backticks gets a background while you write, in all text fields. Below your message you see how far it has come: "Sending", "Sent", and "Read" when the planner has started a turn with it. If it was not sent, or nobody knows whether it has arrived, the page says so and sends nothing again by itself: "Write again" puts the text back into the field. What you have not sent stays when the browser loads the page again. In a paused project, the planner answers when the project goes on.

You can send images with a message, or without a text:

- The button with the picture in the field adds them. On a phone, it offers **Photos**, where you can choose several, and **Camera**. On a computer, it opens the file dialog, and you can also paste an image or drop it onto the conversation.
- They appear above the text until you send the message, up to 10, each with a cross to remove it. Tap one to see it on the whole screen, also without a connection. Closing it leads back to your text. They stay with the text when the browser loads the page again.
- The page makes large images smaller before it uploads them: to 2576 pixels on the longest side. JPEG and formats such as HEIC, if your browser can open them, are always converted, which also removes the place where a photo was taken. A PNG or WebP that is small enough and below 2 MB, and every GIF, stays as it is, with everything that is stored in it.
- If an image cannot be uploaded, the message was not sent. "Write again" brings back the text and the images.

The conversation shows all images, also those that you sent from the terminal. Tap one to see it on the whole screen, where two fingers, a double tap, the wheel, or `+`, `-` and `0` zoom. If there are more images beside it, such as in the same message or in the same review, a line such as "3 of 9" says where you are: swipe to the left or right, or use the arrow keys or the buttons at both sides on a computer. While an image is zoomed in, a finger only moves it. However many you have seen, the back gesture, `esc` or the cross closes the image at once. The button with the arrow beside the cross saves the image on your device. If an image could not be loaded, its place has its name: tap it to try again.

Images that the planner opened, such as screenshots, are small previews between the messages, and those of a worker are in its output below the line of the call, and in its review above the changes, the newest first. They open in the same way, and images opened by Codex are missing. If one is not kept any more, its place says so.

**Ideas**, the fourth place, with the light bulb, lists the ideas of the project with their states, in the order and the words of the TUI. An orange number at its icon says how many wait for you, because their agent answered, asks, has a draft for you or failed. Each device remembers which answers you have seen on it. Tap an idea to read its conversation and to write to its agent, with text and images as for the planner. **New idea** begins one with your first message. If nobody knows whether that has arrived, the page looks for the idea in the list and opens it, and never starts it twice by itself. What you have not sent is kept for each idea, and the list marks it with `✎`. An open question has the button **Answer** there, which opens the same sheet as for a question of the planner, and you can also answer with a message.

The row below the title of an idea says how many **Questions** and **Decisions** it has, and how many tasks are in its **Draft** or **In the plan**. A tap opens all of them, wherever you are in the conversation. Each decision has `(you)`, `(agent)` or the connected agent that made it. In the draft, `1` is a task of the draft and `#12` one of the plan, which a tap opens. `(new)`, `(changed)` and `(removed)` say what is different since you last wrote or answered on this device. **Let the agent decide**, **Put into the plan** and **Close this idea** ask first, and do the same as in the TUI. If the draft changes while you read it, nothing is planned until you have read the new one. You cannot write to an idea that is closed or in the plan, but **Open again** lets it go on.

**Files**, the last place, shows the files of the project as they are on `choreographer/integration`, so with all merged work, but without what you have not committed. Before the first merged work, it is empty. The switch at the top changes between a tree and columns, and what is open stays open. While a file fills the screen, its name is at the top instead. Each device remembers your choice. Until then, a phone starts with the tree and a wide screen with the columns. A tap opens a folder or a file, and folders that contain nothing but one folder share a row with it. In columns, a wide screen shows the folders side by side and the open file beside them. If there is too little room, scroll sideways with a mouse or trackpad. A phone shows one folder at a time, and the arrow beside its name leads to the folder above. A finger that moves sideways always changes the place. On a keyboard, the arrow keys move through the tree or in and between the columns, and Enter opens.

"Find files" at the top finds files in all folders by a part of their path, while you type. Several words can be in any order, and upper and lower case do not matter. Files with a match in their name come first. Going back from a file leads to the results again, and the cross or Escape clears the search. On a keyboard, Enter opens the first result, and the arrow keys choose another. The text inside of files is not searched.

A file has line numbers and colors, and you can copy from it without the numbers. The arrow beside its name, the back gesture or a tap on "Files" lead back to the folders. If a message or a review has led to the file, the arrow and the back gesture lead back there. The file and the open folders stay while you are at another place, and change by themselves when work is merged. Texts above 1 MB, images above 10 MB and files that are neither are only named, with their size. Symbolic links and submodules say where they lead. You can only read the files, not change them.

In the conversations with the planner and about ideas, and in reviews, the path of a file is a link that opens it, such as `src/orders.rs`. `src/orders.rs:12` or `src/orders.rs:12-20` opens it at these lines and marks them, for Markdown in its source. A name alone, such as `orders.rs`, is a link if only one file has it. What is not on `choreographer/integration` stays text. In a review, the sign of a sheet beside the name of a changed file opens it, too. You then see only merged work, without the changes under review. The review stays as you left it, with your comments, until you go back.

**Ask the planner**, beside the name of a file (on a phone, the button with the speech bubble), puts its path at the end of your message to the planner and takes you there, so that you can write your question. For a single line, tap it in the source and then **Ask the planner about line 12**: this puts a text such as `src/orders.rs:12` into the message. A second tap, or a tap elsewhere, takes the mark away. On a keyboard, the arrow keys move between the lines and Enter chooses one. What you have already written stays, and nothing is sent by itself. Going back leads to the file again, at the same place. In formatted Markdown and for images, you can only choose the whole file.

Markdown is formatted, and **Source** above it shows its text. A link to another file of the project opens it, and one to a heading of the same file scrolls there. Images of the project are shown in it. Those from the internet are never loaded: you see their description or their address. HTML stays text. PNG, JPEG, GIF and WebP files are shown with their size, and an SVG shows its source first, with **Picture** above it. Tap an image to see it on the whole screen, where you can zoom as in the conversation.

It works like an app: swipe sideways to move between the Inbox and the plan, the chat, the ideas and the files of the project that you opened last, or tap one in the bar at the bottom. Each place has an icon there, and a line above it shows where you are. It follows your finger and stretches on its way to the next icon, unless your phone is set to reduce movement. Tap the name of the project at the top to switch to another one: you see its state there, and stay at the same place. An orange number at "Inbox" says how much waits in all open projects, and in the list of projects each one says it too: "2 need you". Both pulse a few times when something new arrives. A number turns gray if it may be old, because the connection is lost or takes longer than about 2 seconds. Pull a sheet down to close it, or go back with the gesture of your phone, which closes the sheet first, then leads from the board or the graph to the list, and then to the Inbox. What you opened before is there at once, and you can decide as soon as the page is connected. It turns gray if that takes longer than about 2 seconds, and at once if the connection is lost, until it is up to date again.

The list of the plan has a card for each milestone. Its head says how many tasks are done, also with a bar, and stays in view while you scroll through them. Each task is a row with its state, and has an orange background if it needs you. "NOW" says which step a worker is at, with a bar that has one part for each step. For tasks that one worker does together, this is at the first of them. Finished tasks are folded into one row: tap it to see them. What belongs to no task, such as the planner, is above the first milestone while it runs. A time such as `12m` after a state says since when the task is in it, in the Inbox how long something has been waiting for you, and at a finished task how long it took. Tap a task, also a finished one, to open its details. They say when its work started and ended, and how long it took with and without the time that it waited, as in the TUI. They have tabs, and you change them with a tap or a swipe to the side: Overview has its summary or why it failed, its description and what it waits for, Work has the steps and the newest output of its worker, and Instructions has the complete text. A task that an agent works on opens with Work. If it waits for your decision, the button at the bottom leads there in every tab. The output stays current while you look at it.

Work begins with the newest output. Scroll back to read it from the beginning of the last run. A line with a `›` has more to show: tap it to see the whole command with its output, the changed lines of files, all steps or an error, and tap it again to close it. "Show all of it" does the same for a long message. What you opened stays open while new output arrives. If lines are missing in the middle of a long output, the page says how many.

**List**, **Board** and **Graph**, the switch below the name of the project, show the same tasks in three ways. The switch, the button with two bars that pauses the project (a triangle lets it go on) and the bar at the bottom stay where they are. The back gesture of your phone, `esc` or a tap on "Plan" leads from the board or the graph to the list, and "Inbox" to the Inbox at once. When you come back from the planner, you see what you left. Each view stays as you left it. On the board and in the graph with boxes, a sideways swipe never leads to another place: swipe on the name of the project, or tap a place in the bar. In a wide window, the board and the graph fill its width.

**Board** has all tasks as cards in the columns On hold, Next, Working, Needs you and Done, as in the TUI. It only shows them: you decide in the details of a task, and change the order in the TUI.

- **On a phone**, one column fills the screen. Swipe sideways for the next one, or tap its name in the row at the top, which also has the number of cards in each. It opens with Needs you if something waits there, or else with Working or the next column that has cards.
- **On a wide screen**, all columns are side by side. If they do not fit, they scroll sideways.
- A card has the milestone of its task, the tasks that one worker does together with it, and what its agent does, why it waits or what you have to do. Those in Next have their place in the order. Tap a card for the details. Work that is not in the plan, such as bringing in new commits, has none.
- Done has the 20 newest tasks, and "Show all 212" adds the others.
- When the column of a task changes, its card glides there, or fades if you see only one of the two places.

**Graph** shows which task waits for which. It starts at a task that needs you, or else at one that is being worked on, and has the open tasks only: "Show 12 finished" adds the others. There are two ways to show it, and the button next to that switches between them. A phone begins with rows and a wide screen with boxes, until you use the button: then your device remembers your choice.

**Rows** are like the history in a git client: one task per row, each below everything it needs. The lines at the left lead from each task down to those that wait for it. Scroll up and down, also with the arrow keys. In a large plan, the longest lines are left out if there is no room for them: a ring instead of a dot says so, and you see them when you tap the task.

**Boxes** flow from left to right, as in the graph of the TUI:

- **With a finger**, move the graph. Two fingers zoom, and a double tap zooms in.
- **With a mouse**, drag it. The wheel zooms at the pointer, and moves it sideways with shift.
- **With the keyboard**, the arrow keys move it, `+` and `-` zoom, and `0` shows everything. The tab key goes from task to task, `enter` selects one, and `esc` ends the selection and then leads back to the list.
- The three buttons at the right zoom in, zoom out and show everything.

Zooming in shows more of the title and then the state, not larger letters. Small boxes have the number and the beginning of the title, and the smallest only the color of their state, with the number if there is room. Large boxes also have the name of the task's milestone, in small letters at the bottom. In both, tap a task to see what it is connected to. What it needs is violet, and what waits for it yellow, or similar colors in other themes. The lines and outlines of the next level are thinner and fainter: what the needed tasks need themselves, and what waits for the waiting ones. Everything else steps back. At the bottom are then the whole title of the task, its milestone, its state and how many tasks these are, such as "Needs 2 +4 more" and "3 wait for it": tap them for its details. They count what the graph shows, so finished tasks only after "Show 12 finished", and a connection that already follows from others has no line of its own. In the rows of a large plan, a line of the second level can be missing if there is no room, but its tasks still have their color. A tap beside the tasks ends that, and in the rows also a second tap on the task. The selection stays when you switch. The graph follows the plan while you look at it, and the selected task stays in its place.

Tasks that a proposal would add are already in the plan, dashed and with a plus: tap one to decide about the proposal.

The number of a task is a small label before its title. Each task has an icon, and the words next to it say the same:

- **Wrench**: an agent works on it. **Magnifier**: an agent reviews it. **Two lines that join**: it is being merged.
- **Question mark**, **signpost** and **eye**: it needs your answer, shows you its approach, or needs your review.
- **Pause**: it is on hold or paused. The whole row is quieter, and says why.
- **Arrow**: it comes after other tasks, which are named with their numbers. Tap a number with a border to go to that task.
- **Hourglass**: it waits for its turn. **Lines of text**: it needs instructions.
- **Tick**, **cross** and **dash**: done, failed and cancelled.

The items in the Inbox have the same icons. Those of a new plan, the planner, an idea and its draft are a map, a speech bubble, a light bulb and a sheet of paper, and a problem of the project has an exclamation mark.

The page changes by itself while it is open, and is up to date again after your phone was asleep. After an update of Choreographer, open pages also move to the new version by themselves as soon as you run `choreographer web` again. For a stopped project, it only shows the state, without tasks, conversation and files.

Do this once:

1. Install Tailscale on your computer and on your phone, and log in with the same user on both.
2. Start the page:

   ```sh
   choreographer web --tailscale
   ```

   This finds your login and the name of your computer in Tailscale, and shows both. It also runs `tailscale serve`, which passes on the page to your phone. The first time, Tailscale may ask you to allow HTTPS for your tailnet, and shows a link for it. The page goes on when you have done that.
3. When it says that your phone can connect, scan the QR code that it shows with your phone's camera, or open the address above it, such as `https://mac.tail1234.ts.net`, on your phone. Enter the code from the terminal. It works once, within 10 minutes. `enter` in the terminal shows a new one.

After that, `choreographer web --tailscale` is enough, and your phone needs no code. `ctrl+c` ends the page and `tailscale serve` together.

To open the page like an app, with its own icon and without the address bar, add it to the home screen:

- **Chrome on Android**: open the menu `⋮`, tap "Add to home screen" or "Install app", and confirm. The app needs no new code, because it shares its data with Chrome. To make it, Chrome sends the address of the page to Google, with the name of your computer and your tailnet, and the icon. It sends nothing of your projects. If you do not want that, use the page in the browser.
- **Safari on an iPhone**: tap the share button, then "Add to Home Screen". The app has its own data, so enter a new code once.

If the app cannot reach your computer, it says what to check, and tries again by itself.

### Notifications

The page can notify you on your phone when something needs you, also while the phone is locked and the page is closed. A tap opens exactly that, such as the question, the review, the idea or its draft. Going back then leads to the Inbox. Problems of a project, and several things at once, open the Inbox. You are not notified about progress or replies of the planner.

- **Only projects that you opened on the page** since `choreographer web` was started send notifications. After you start it again, open them once.
- What arrives in a project within 2 seconds becomes one notification.
- There is none while you look at the page on that device. On Apple devices there is, because Safari requires it.
- The switch of each device decides, and not `notifications` in the settings, which is for the terminal. You are also notified while you use the TUI.
- When you open the page, notifications about what is decided already go away.

Tap the name at the top, turn on **Notifications** below the list of projects, and choose "Allow" when your browser asks. A first test follows at once. "Send a test in 10 seconds" leaves you time to lock the phone. Each device has its own switch.

Your computer has to be awake, and `choreographer web --tailscale` has to run. The push service of your browser passes the notifications on, which is Google's for Chrome and Brave on Android. It cannot read them. It sees the internet address of your computer, when a notification is sent and about how long it is. Your browser probably also tells it the address of the page, with the name of your computer and your tailnet.

If nothing arrives:

- **Brave** needs "Use Google services for push messaging", which you find in its settings under "Privacy and security". The name of the place can differ on Android. Close Brave completely afterwards, and open it again.
- **On an iPhone**, it only works in the app on the home screen.
- Look at the settings of your phone: notifications of the browser or the app must be allowed, and "Do not disturb" must be off.
- Open the page once. It repairs a subscription that your browser has changed.
- "The push service accepted the test" only means that your computer has done its part.

`choreographer web --forget-devices` also ends all notifications.

### More about the page

- On the same computer, open `http://localhost:7433`. It needs a code as well.
- **Another port:** if Tailscale already serves something else on port 443, that stays as it is, and you choose another port for your phone, as in `choreographer web --tailscale --tailscale-port 8443`. It is then part of the address, and remembered. `--tailscale-port 443` goes back. `--port` is something else: the port on this computer, 7433 unless you change it.
- **Another login or name:** `--tailscale-user you@example.com` and `--tailscale-host mac.tail1234.ts.net` win over what Tailscale says. You need the first if your computer has a tag in Tailscale instead of a user. Add a port to the name if it is not 443, as in `mac.tail1234.ts.net:8443`. Login and name are remembered in `~/.local/share/choreographer/web.json`.
- **With two terminals:** without `--tailscale`, `choreographer web` uses the login and the name that it remembers, and you run `tailscale serve 7433` yourself in a second terminal. Then end both together: while `choreographer web` does not run, another program could take its port and imitate the page.
- **If `choreographer web` was killed**, for example with `kill -9`, it cannot end `tailscale serve`, which goes on also when you close the terminal. Then another program could imitate the page, too. End it with `pkill -f '[Tt]ailscale serve.* 7433$'`, with your own port if you chose one with `--port`. Tailscale then removes the setting by itself.
- `choreographer web --forget-devices` removes all devices and their notifications at once, for example after you lost your phone.
- Safari may forget a device that has not opened the page for a week. Then enter a new code. This does not apply to the app on the home screen.
- **A project that you open on the page stays open**, so new work starts, also while your phone is locked or the TUI is closed. It goes on until you pause the project or end `choreographer web`, which says in its terminal what it has opened. The list alone opens nothing.
- A stopped project stays stopped until you tap "Start", or start it on your computer.
- The page has the [color theme](#settings) from the settings, also one of your own, and follows a change while it is open. A theme that you only try with `T` in the TUI does not change it.
- If the daemon was stopped, the page says so and connects again when it runs. After an update of Choreographer, end `choreographer web` and start it again.

Only your Tailscale user gets in, and only from a device that has entered a code. Others in your tailnet, devices with a tag and visitors through Funnel are refused. Agents run as your user, though, and are [not isolated](#start) from your computer. See [docs/architecture.md](docs/architecture.md#the-web-page) for what this protects against, and what not.

## Images

- Drag an image into a message to the planner, or paste its path. The box shows it as `[image 1: name.png ✗]`. Several files at once work, too. A text that only mentions a path stays text.
- `ctrl+v` adds the image from the clipboard, for example a screenshot that you copied. The clipboard is read only then, or when the terminal reports an empty paste. On macOS this needs nothing else. On Linux it needs `wl-paste` (Wayland) or `xclip` (X11).
- A click on the name of an image in the message box removes it, and so does `backspace` at the start of the text. If there is enough room, the message box shows a small preview above each name, and a click on it opens the image in your default program. A message can have images without a text, and a draft keeps them.
- PNG, JPEG, GIF and WebP work, up to 10 MB each and 10 for a message.
- The planner opens the images and attaches them to the tasks that need them. The workers and reviewers of a task are told about its images only.
- The conversation and the instructions of a task show a small preview of each image, in terminals that support the [graphics protocol of kitty](https://sw.kovidgoyal.net/kitty/graphics-protocol/) with Unicode placeholders, such as Rex, kitty and Ghostty. Everywhere else, and in tmux, with `NO_COLOR` or for images with more than 50 million pixels, you see only the name.
- A click on a preview or a name opens the image in your default program. With the keys, `I` opens the next image that is visible in the pane with the focus, and marks it. `L` goes to the next image or link without opening it, and `enter` opens it.
- You also see the images that agents open while they work, such as screenshots: below the call in the output of a worker, between the messages in the conversation with the planner, and in a review under **Images**, the newest first. If a review has more than fit side by side, `e`, or the button **e 5 more**, shows all of them. Terminals without previews show names such as `Image 1`. Choreographer keeps these images for a limited time, and later says that an image is not kept any more. Images that Codex opens are not shown.
- The instructions of a task list its images. While you see them, drag a file there or press `ctrl+v` to add one. To remove one, click the `✗` next to its name, or select it with `[` or `]` and press `x`. If a worker already has the task, the change reaches it with its next turn.
- Choreographer copies an image as soon as it arrives, so the original can be deleted. The copies are in `~/.local/share/choreographer/images`, never in your repository, and are deleted when no message and no task needs them any more.

The files have to be on the computer where the TUI runs. Dragging into a session over SSH gives a path of the other computer, which stays text.


## Copying text

- Every block of code has a button **Copy** above it. It copies all of the code exactly as it was written, with its tabs, also what is not visible. `C` copies the newest code of the conversation. There is no line break at the end, so a shell does not run the last command by itself.
- The wheel scrolls what is under the mouse, whichever pane has the focus. If you drag the scrollbar of the conversation or the output, new lines do not move the text until you release it, and at the end they are followed again. In the list of tasks, the scrollbar does not change what is selected.
- Long lines and comments in a review and in **Changes so far** are broken into several. If one is higher than the pane, `↑` or `↓` at the left edge shows that it goes on. The arrows, `page up`, `page down` and the wheel scroll through it to its end before they go on to the next line, and the wheel sideways, or with `shift`, stays in it.
- Drag over text to select it, in the conversation, in the details and in a review. It is copied when you release the button. A double click copies a word, where a path, an address or an option such as `--release` is one word, and a third click copies the whole line. Go beyond the upper or lower edge of the pane to scroll.
- You get the text without bars, line numbers and the signs of a diff, and without line breaks that are only there because the pane is narrow. A table stays as it is shown, and tabs in selected text are spaces.
- In the output, a click on the title of a block opens or closes it, so drag over a command to copy it. What is hidden behind `+ 34 lines` is not copied, so open the block first.
- `esc` or the next click removes the selection. It also ends when the width of the pane changes or when its text changes.
- In a text box, `ctrl+c` copies what is selected. Selecting alone copies nothing there, so that you can replace it with what is in the clipboard. Without a selection, `ctrl+c` leaves the TUI as always.
- More than 100 KB is not copied, and the last line says so.

The terminal puts the text into the clipboard (OSC 52), so this also works over SSH. It does not say whether it did, so the TUI only says that it sent the text. If nothing arrives:

- **kitty**: `clipboard_control` must contain `write-clipboard`, as it does by default.
- **Ghostty**: `clipboard-write` must be `allow`, as it is by default, or `ask`.
- **Rex** documents a permission only for reading the clipboard, which is not needed here.
- **tmux** needs `set -g set-clipboard on` in `~/.tmux.conf`.
- **Other terminals**, such as Terminal on macOS, may not support it. Hold shift, or option or fn in some terminals, to select with the terminal itself. That takes whole lines of the screen, over all panes.

## Notifications

While the TUI is open and you look at something else, the terminal tells you when something starts to wait for you: a new plan, a question, a review, failed work, a problem of the project, or commands that need your consent. Several within two seconds become one, such as "3 things need you". The title of the terminal shows how many things wait, such as "(2) choreographer".

- **Rex** marks the tab until nothing waits any more. It also shows a macOS notification while Rex is in the background. Choose what it does under Settings > Notifications > Program Activity > Blocked.
- **kitty, Ghostty and others that know OSC 9** show a desktop notification. macOS must allow notifications for the terminal.
- **tmux** marks the window with the bell. Add this to `~/.tmux.conf` for notifications, and for silence while you look at the TUI:

  ```
  set -s focus-events on
  set -g allow-passthrough all
  ```

Turn notifications off with `notifications = false` in `~/.config/choreographer/config.toml`. The title stays.

## Settings

`choreographer.toml` in the project. `choreographer init` writes a first one with the settings that fit the project. All settings are optional, and you are asked before new commands run.

```toml
max_workers = 3
main_branch = "main"            # otherwise found out from git
theme = "nord"                  # only for this project, see below

[workspace]
copy = [".env"]                 # ignored files that workers need
clone = ["node_modules"]        # directories to clone without using extra space
env = { NODE_ENV = "test" }
setup = ["npm install"]

[checks]                        # run on finished work, together with all merged work. A failure
                                # goes back to the worker once, before you see it
commands = ["npm test"]

[generated]                     # files in the repository that a command builds from others
paths = ["dist"]                # files or directories
command = "npm run build"       # see below

[review]                        # when an agent must not review instead of you
always_human = false
human_paths = ["migrations/"]

[commits]                       # the messages of the commits that Choreographer makes
message = "title"               # or "short" or "full", see below
task_line = false               # true adds "Choreographer-Task: 84", see below

[limits]
idle_minutes = 60
run_minutes = 120
finish_seconds = 10             # for an agent that is done but does not end
cost_usd = 5.0                  # per run, has no effect with Codex

[roles.architect]               # replaces the same section of config.toml, for this project only, see below
provider = "codex"
effort = "high"

[mcp]                           # what connected agents ask for, see below. Without a line, it is false
answer_worker_questions = true
answer_planner_questions = true
answer_idea_questions = true
approve_approaches = true
message_workers = true
message_ideas = true
retry_and_cancel_work = true
recommend_work_decisions = true
request_work_changes = true
approve_work = true
```

`[generated]` saves agents and time when finished work and merged work conflict in generated files. If only these have conflicts, no agent is needed. Choreographer then combines everything else, runs the command in the worktree and takes the generated files from the result. The checks run afterwards as always. Work that you approved stays approved, and work that waits for your review keeps waiting. The output of the work says that the files were built again. If another file has a conflict too, the worker only resolves that one. It runs no builds and no tests for it, and Choreographer builds the generated files when it hands in, before the checks. The worker also gets the work, with the reason, if the command fails, if it changes files outside of `paths`, or if it does not write a file with a conflict. While the command runs, these files have a line of text instead of their contents, so it must not need them. Both settings are required, and like all commands, this one only runs after you have allowed it.

`message` under `[commits]` decides how long the messages of finished work are:

- `"title"` has only the title of the task:

  ```text
  Keep the order of search results
  ```

- `"short"` adds one to three sentences that the worker writes for the commit. If it writes none, only the title is used:

  ```text
  Keep the order of search results

  Results with the same score changed places at each search. They are now also sorted by name.
  ```

- `"full"` adds the worker's whole summary, which can be long:

  ```text
  Keep the order of search results

  Results with the same score now stay in the same order.

  - `search.rs` sorts by score and then by name.
  - A new test searches twice and compares the results.
  - Not checked: projects with more than 10,000 files.
  ```

The commit of a group names all its tasks, whatever `message` says:

```text
Keep the order of search results, and 1 more

- Keep the order of search results
- Show how many there are
- Search in archives (not done)
```

With `task_line = true`, each message ends with a line such as `Choreographer-Task: 84`, and the commit of a group with one for each task that was done or not necessary.

Merges are always called `Merge "Keep the order of search results"`. The review shows the whole summary with every setting. Commits that exist already are not changed.

`~/.config/choreographer/config.toml` for all projects:

```toml
max_workers = 4
min_free_disk_gb = 5
max_build_output_gb = 10        # above it, a worktree gets a new copy of your own build output, if that saves space
max_heavy_commands = 2          # builds and tests that run at the same time
heavy_commands = ["cargo test", "make", "bin/build"]   # replaces the list for workers
max_idea_messages = 3           # what connected agents may write in an idea in a row, until you write or answer there
max_change_requests = 3         # how often connected agents may send the same finished work back in a row, until you decide about it
notifications = true            # the terminal tells you when something needs you
animations = true               # panes slide, cards of the board glide, new messages appear softly, bars grow, the signs of running agents move, NEEDS YOU pulses
focus_mode = false              # true: the TUI starts with the panes dimmed that do not have the focus
approach_first = "marked"       # which workers show their approach before they change anything: "marked", "always" or "never"
theme = { light = "gruvbox-light", dark = "gruvbox-dark" }   # or one name, as in theme = "nord"
provider = "claude"             # or "codex", for everything that names no other

[claude]
program = "claude"
model = "claude-opus-5-6"       # for roles that have none of their own, otherwise Claude's default

[codex]
program = "codex"
model = "..."                   # the same for Codex, otherwise from your Codex settings

[roles.planner]                 # each role can have its own provider, model and effort
effort = "high"

[roles.worker]
model = "claude-opus-5-6"

[roles.reviewer]
provider = "codex"              # otherwise the general one
effort = "high"

[roles.conflicts]               # resolves conflicts of finished work, without it the agent of the task does
model = "claude-sonnet-5-6"

[roles.architect]               # gives advice on plans, without it there is no architect
provider = "codex"
effort = "high"

[[models]]                      # can be chosen for single tasks, as many as you like
name = "small"
provider = "claude"             # otherwise the general one
model = "claude-haiku-5-5"
effort = "low"                  # if it needs one
good_for = "cheap, for small and clear tasks"

[[models]]
name = "blender"
provider = "codex"
model = "..."
good_for = "3D modelling and animation with Blender"
```

Changes in both files apply within a few seconds, without a restart. A deleted file means the defaults.

- **The color theme** is the one in `choreographer.toml`, otherwise the one in `config.toml`, otherwise `choreographer`. With `light` and `dark`, the background of the terminal decides, and both are needed. The names are the IDs of the [built-in themes and your own](#your-own-themes). If a file names a theme that does not exist, the TUI says so once and the next place counts. `T` in the TUI tries themes out and gives you the line. Earlier versions kept the choice in `~/.local/share/choreographer/theme.json`. If you had chosen one, the TUI shows once which line keeps it.
- **Each run gets its provider from the model of its task, otherwise from its role, otherwise from the general `provider`.** The agent that compares adapted work with what you approved uses the setting for reviewers.
- **A role without a model uses the one in the section of its provider**, `[claude]` or `[codex]`. Without one there, and without an effort, the agent gets no option for it and uses its own default.
- **The effort is `low`, `medium`, `high`, `xhigh` or `max`.** Codex also knows `ultra` and `persistent`, but not each of its models supports all of them. If one does not, the work fails with Codex's message.
- **Each provider keeps its own protection.** Reviewers and planners cannot change files with either of them.
- **The limits at the top are those of the general provider**, also if some agents run with the other one.
- **With an approach first, a worker reads the code and says what it will do, and waits for you.** `"marked"` means tasks that are marked for it, `"always"` all tasks and `"never"` none. What you choose for a single task is stronger than this setting. It is decided when a worker gets the task, so a later change does not apply to it. In the TUI, `F` chooses it for a task.
- **The planner can choose one of `[[models]]` for a task**, and gives a reason. It is told to choose one if the task is what the model is good for, as `good_for` says, and one that is only cheaper just for small, clear tasks with little risk. All other tasks use the setting for workers. What you choose yourself with `M` stays, also if the planner writes new instructions. Reviewers always use their own setting.
- **An entry replaces both settings for workers.** Without an `effort` in it, none is passed.
- **All tasks of a group need the same model**, because one worker does them. If they differ, the group uses the default, and the log says so.
- **A task keeps the choice in all its runs**, also after comments and conflicts, unless `[roles.conflicts]` chooses another agent for those. The name is looked up for each run, so a change of its entry applies to the next one. If the name is gone, the task uses the default, and the log says so.
- **`[roles.conflicts]` chooses who resolves the conflicts of finished work with merged work**, for example a cheaper model. It also counts for tasks with a model of their own. Without the section, the agent of the task does it. The section needs at least one of `provider`, `model` and `effort`, and what is missing is found as for the other roles.
  - The agent starts a new session, which is told about the finished work. It keeps the conflict until it is resolved, also after a question, a pause or a limit, and if you change the section meanwhile. Only if its run failed, a changed section counts at once.
  - Everything else goes back to the agent of the task, in a new session that knows the finished work: changes that a review requests, also if there are conflicts as well, and checks that fail.
- **`[roles.architect]` gives the planner and the agents of ideas an architect that they can ask for advice**, for example one of the other provider. Without the section, there is none. It needs at least one of `provider`, `model` and `effort`, and what is missing is found as for the other roles. A change applies to the next question.
  - They ask when you want it, such as "ask the architect about this plan", or by themselves before large or risky work. The question and the whole answer are in the conversation, and the agent then says what it takes over. The advice decides nothing: what needs your approval still does.
  - The architect reads the code, the documentation and the plan, and in an idea also its decisions and draft. It cannot change files, and the plan only by accepting a proposal that you left to it. A question that you left to it, it can answer in your place, see [Let the architect decide](#let-the-architect-decide). It remembers its earlier answers in the same conversation, also after a restart.
  - You can ask it yourself with a message that begins with `@architect`, as often as you like. The agent of the conversation does not react, and gets the whole exchange with your next message to it.
  - It answers one question at a time in each conversation, and at most three of an agent in a row until you write or answer something. It takes no place of a worker.
  - If it fails, is stopped or has reached its limit, the conversation says why in one sentence. If an agent asked, it goes on without the advice.
- **`choreographer.toml` can have the same `[roles.…]` sections, for this project only**: `planner`, `worker`, `reviewer`, `conflicts` and `architect`. For example, `[roles.architect]` only there gives only this project an architect.
  - A section there replaces the whole section of the same role in `config.toml`, and nothing is mixed from both. What is missing in it is found as usual, from the general `provider`, `[claude]` and `[codex]` of `config.toml`. Without a section, the one in `config.toml` counts. The model that was chosen for a task still goes before both.
  - The file is in git, so the choice counts for everybody who works on the project with Choreographer.
  - `[claude]`, `[codex]` and `[[models]]` are only possible in `config.toml`, because a repository must not choose which program runs.
- **If a model or a program does not exist**, the work fails with a message that names the provider, and does not start again by itself. Correct the setting and press `r`. If it was a review, the decision is yours.
- **Work that runs goes on with the settings that it started with**, such as its provider, model, checks and limits. New runs use the new ones. With fewer workers, nothing is stopped, but nothing starts until there is room.
- **If the provider of a task or role changed**, running agents finish with the old one. After that, open work continues in a new session that is told everything about the task.
- **With fewer turns for heavy commands**, those that run keep theirs. New ones start when there is room. A command that already waits gets its turn under the new number.
- **A change of `heavy_commands` also applies to agents that run, with one exception:** a script with a path, such as `bin/build`, is only noticed by workers that start later, because their shell gets the names of such scripts at the start.
- **If a file has a mistake**, the TUI says which one and what is wrong, and the last valid settings stay in use. Without valid settings since the start of the daemon, a mistake in `choreographer.toml` keeps new work from starting, and one in `config.toml` keeps the daemon from starting. Only `choreographer promote` in a shell stops at a mistake in `choreographer.toml`, because it works without the daemon. `P` in the TUI goes on.
- **A permission in `[mcp]` counts only after you have confirmed it** with `E` in the TUI. If you remove its line, its confirmation is deleted, and restoring the line needs a new one. Other changes of the file keep it, except for `approve_work`: if you loosen `[review]`, or remove or change a command in `[checks]`, you have to confirm that one again. While the file has a mistake, no permission counts, and the confirmations are kept. With them, connected agents can [answer questions and decide about approaches](docs/mcp.md#answering-questions-and-deciding-about-approaches) in your place, [write to workers](docs/mcp.md#messages-to-workers), [give feedback on ideas](docs/mcp.md#feedback-on-ideas) and [retry or cancel work](docs/mcp.md#retrying-and-cancelling-work).
- **New commands still need your consent**, also if there is a mistake in the file after you added them.

### Your own themes

`~/.config/choreographer/themes.toml` has one table for each theme, usually a built-in one with a few other colors:

```toml
[my-gruvbox]
name = "My Gruvbox"        # optional, otherwise the ID
based_on = "gruvbox-dark"  # the ID of a built-in theme
blue = "#83a598"
pane = "#1d2021"
```

- **The colors** are `back` (between the panes), `card`, `pane`, `raised` (what stands out of a pane), `line`, `text`, `secondary`, `quiet`, `red`, `orange`, `yellow`, `green`, `teal`, `sky`, `blue` (the focus, the selection and buttons), `purple` and `pink`. All others are mixed from them, and weak texts get stronger until they are readable.
- **The built-in themes** are `choreographer`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `gruvbox-dark`, `gruvbox-light`, `tokyo-night`, `nord`, `dracula`, `rose-pine`, `solarized-dark` and `solarized-light`. `based_on` can be left out if all 17 colors are there.
- **`is_light = true` or `false`** says for which background the theme is. Without it, it is as in the theme that yours is based on. Set it if you turn a dark theme into a light one.
- **Your themes are at the end of the list** that `T` opens, marked with `yours`. A saved change shows within about two seconds, without a restart.
- **If the file has a mistake**, the TUI names it once. The theme stays as it was, and all others still work. If the theme that your settings name is gone, the TUI says so, and the next place in the settings or the default counts until it is back.
- **To use one**, name its ID in the settings, as in `theme = "my-gruvbox"`.

Builds and tests take turns, in all projects together, so that they do not use up your computer. They also run with a lower priority. The default is two at a time: one build can use every processor, but with a single turn, a long one would hold up all others.

- Checks and setup commands always need a turn. Checks of finished work go before the commands of workers.
- A command of a worker needs one if it is in `heavy_commands`, or if it is one of the project's `[checks]`. An entry is a program and the arguments that must be there, so `cargo test` also means `cargo +nightly test -p app`. The default has common builds and tests of many languages (`HEAVY` in `crates/choreographer-daemon/src/config.rs`), but no commands that start servers, because a server would keep its turn. `heavy_commands = []` leaves only the project's checks.
- A command that waits says so: in the output of the work and in its own output. Waiting does not count towards `idle_minutes` and `run_minutes`. After 30 minutes a command runs without a turn, and says that too.
- Workers measure with `take-turn --alone COMMAND`. Such a benchmark starts when all running builds, tests and checks have ended, in all projects. Until it ends, no others start, but for at most 10 minutes after its start. Then they go on beside it. Nothing interrupts the agents, and the benchmark has the normal priority. Only one runs at a time, and what waited for it goes before the next one.
- The output of the work says that a benchmark runs, and what waits for it. The benchmark itself prints the load of the computer before and after, and whether it ran alone the whole time. Other programs on your computer can still disturb it.

With Codex, workers have no network access, so they cannot download dependencies. You can allow it with `network_access = true` under `[sandbox_workspace_write]` in your Codex settings. Your MCP servers, plugins and apps for Codex are off in Choreographer.

## Development

`bin/check` runs the checks that your changes since `choreographer/integration` can affect: a few if only the web page changed, all except the integration tests if only the TUI, the texts, documents or the page changed, otherwise all. `bin/check --all` always runs all, as CI does. The tests use a scripted agent and cost nothing. It needs Node.js for the web page, which `cargo install` does not.

`bin/build-web` builds the web page after a change of `crates/choreographer-web/page` or of the types that it uses. Commit the result, and after a conflict in it run this again. Run it once in your own checkout as well: worktrees of workers then clone its `node_modules`.

To change a text that the TUI or the web page shows, change it in `crates/choreographer-texts/texts.json` and run `bin/build-web`. Both show it after the next build. New texts go there as well. "The texts of both apps" in [docs/architecture.md](docs/architecture.md) says how to add one and what belongs in the file.

`bin/try-tui` starts the TUI with the same agent and a sample project in many different states. It uses a temporary directory, which it removes when you leave, and never your own installation.

`bin/try-web` shows the built web page with the same sample. Without anything else, it prints an address and a code for your own browser, until you press `ctrl+c`. With a file of steps, it follows them in headless Chrome, on a screen like the one of a phone, and says where the pictures are. This opens a task, changes the tab and writes to the planner, in light and dark:

```sh
cat > steps.txt <<'END'
open #project=1
picture plan
tap "Search for products"
tap tab "Instructions"
picture task
measure button "Close" width
open #project=1&planner
tap textbox
size 412 520
type "How do refunds work?"
tap "Send"
wait "How do refunds work?"
picture sent
END
bin/try-web --scheme both steps.txt
```

`bin/try-web --help` lists all steps. They are only data, so none of them can run code or open another address. It needs Node.js and Chrome, and leaves nothing behind except the pictures, also if you interrupt it.

`bin/screenshots` makes the pictures in this file again: `bin/screenshots tui` those of the TUI, `docs/*.png` and `docs/themes/*.png`, and the picture of `choreographer graph`, `docs/plan-graph.svg`, and `bin/screenshots web` those of the web page on a phone in light and dark, `docs/phone/*.png`. You see no window while it draws them from a small project of its own (`bin/sample/calm`), in which only the decision waits that a picture is about, and your own settings do not matter, also not those of Kitty. The TUI needs macOS with a display, [termgrab](https://github.com/aalin/termgrab), [Kitty](https://sw.kovidgoyal.net/kitty/) 0.49 or newer, [D2](https://d2lang.com) and the font **Iosevka Term Curly Slab**, and the web page needs Node.js. Both need Google Chrome, which also draws the images in the sample project. On a Retina display, the pictures of the TUI have twice as many pixels as on others. The script says how to install what is missing. If a picture fails, the old one stays, and the others are still made. Look at the new pictures before you commit them. `bin/check` and CI never run it.
