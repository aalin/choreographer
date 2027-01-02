# The TUI: Choreographer in your terminal

`choreographer` in a project starts the TUI, the program in your terminal with the plan, the conversation with the planner and everything that waits for you. This document describes its screen, its keys and what you can do with it. The [README](../README.md) has the installation and the first steps.

- **The screen:** [panes, mouse, keys and links](#the-screen-and-its-panes), [NEEDS YOU and NOW](#needs-you-and-now-what-waits-and-what-runs), [text boxes](#text-boxes-and-drafts), [search](#search-find-tasks-messages-and-other-texts), [color themes](#color-themes), [copying text](#copying-text), [notifications](#notifications)
- **Planning:** [conversation with the planner](#the-conversation-with-the-planner), [new plans](#write-to-the-planner-and-accept-a-plan), [ideas](#ideas-discuss-before-there-are-tasks), [the architect](#the-architect), [images](#images)
- **Tasks:** [list, order and details](#tasks-list-order-and-details), [hold or pause a task](#put-a-task-on-hold-or-pause-it), [board](#board-tasks-as-cards), [graph](#graph-of-the-tasks), [output and progress of workers](#output-and-progress-of-a-worker)
- **Decisions:** [buttons and keys](#decide-accept-approve-answer-or-reject), [questions](#questions-with-answers-to-choose-from), [approaches](#approaches), [reviews](#review-finished-work), [failed work](#failed-work), [connected agents](#connected-agents-permissions-and-decisions)
- **The project:** [usage](#usage-tokens-and-costs), [limits and logins](#limits-and-logins-of-claude-and-codex), [pausing and leaving](#pause-stop-and-leave), [promoting merged work](#promote-merged-work-to-your-main-branch), [`choreographer graph`](#print-the-graph-with-choreographer-graph), [asking how Choreographer works](#ask-agents-how-choreographer-works)

## The screen and its panes

- The tasks are on the left, the details of the selected task in the middle, and the conversation with the planner on the right. `1`, `2`, `3` or `tab` moves the focus, and the arrows act on the pane that is brighter and has a blue title.
- `<` and `>` hide or show the panes at the sides, and so do the buttons `‹` and `›` in the titles.
- A bar at the right edge of a pane shows that it can be scrolled. Drag its handle, or click on the bar beside it to move the handle there.
- A narrower terminal shows the tasks and one other pane, and `3` or `m` shows the conversation in place of the details. Below 60 columns you see one pane.

### If the project cannot be opened

A project must be a git repository with at least one commit, because each worker starts from a commit. If the directory cannot be opened, the screen says why and shows the commands that help. Run them in another terminal, then press `r` to try again.

### Resize the panes

- To resize the panes, drag the border between two of them, which has a handle `┃` in its middle. A double click on it brings back the normal width.
- `+` and `-` make the pane with the focus wider or narrower, where the middle takes from both sides, and `=` brings back all normal widths. While the picture of the graph has the focus, these keys zoom it instead.
- In a smaller terminal the panes shrink, and your widths come back with its size. Two panes next to each other have a width of their own.
- The widths and the hidden panes are kept for each project in `~/.local/share/choreographer/layouts`. Without the file, you get the normal layout. If the TUI is open twice, the last change wins.

### Focus mode: dim the other panes

- `Z`, or the button **Z Focus** in the title of the details, switches the focus mode on and off. The pane with the focus keeps its colors, and the other panes are dimmed, the one under the mouse only a little. Text in them stays readable, and pictures stay bright. It lasts until you leave the TUI, and `focus_mode = true` in the [settings](settings.md#settings-of-all-projects-in-configtoml) turns it on at the start. If only one pane is visible, nothing is dimmed, and the mode needs a terminal with 24-bit colors.

### Keys and help

- `?` shows a short list of the keys that work where you are now, such as in a review or on the board, in a box above the screen. `?` again, or the button **? All keys**, shows the complete help: the steps, all keys and the states of a task. `esc` closes either one. In both, `b`, `u`, `i`, `P` and `T` go there, and every other key or a click beside the box only closes it.
- The last line of a pane has the keys for this pane, and the last line of the screen those that work everywhere. A text box has its own keys. In a low pane, a long title is cut, and the instructions start with all of it.
- `esc` goes back.

### Mouse, buttons and scrolling

- The mouse works too: click panes, tasks, views, lines of a review, boxes of the graph and every button. Click again to open what is selected. Drag the graph to move it, or a border to resize the panes. What you click reacts when you release the button, so that a drag does nothing by accident.
- `▸` marks what is open. A tab, which shows something else, has an underlined name, and a button, which does something, has none.
- Every key that a hint or a sentence such as “Press o” names is a button, too, except in the help.
- What a click would press gets a little brighter below the pointer. In kitty, Ghostty and other terminals that know OSC 22, the pointer is a hand over buttons and links, a double arrow over the border between two panes, and a text cursor in a text box.
- A button that has just appeared ignores clicks for a moment, so that a double click or a click on what was there before decides nothing.
- The wheel scrolls what is under the mouse, whichever pane has the focus. If you drag the scrollbar of the conversation or the output, new lines do not move the text until you release it, and at the end they are followed again. In the list of tasks, the scrollbar does not change what is selected.

### Markdown and colors of code

- Everything that you or the agents wrote is shown as Markdown, with headings, lists, tables, code and links: the conversation, descriptions and instructions, proposals, questions, the output, notes and summaries. Results of tools, logs and errors stay plain.
- Code has colors in reviews, in the diffs of the output, and in code blocks that name their language: Rust, TOML, JSON, Markdown, shell, Ruby, JavaScript, TypeScript, Python, HTML, CSS and YAML. In reviews and in the diffs of the output, the background and the sign at the start say what was added or removed. If a line only changed a little, the words that changed have a stronger background. Very long parts have no colors for the code.

### Links and numbers of tasks in texts

- Click a link to open it in your browser. If its text is not the address itself, or if a part of the address is not visible, a box in the middle of the screen shows where it leads and asks first.
- The links are also hyperlinks of the terminal, in those that support them, such as kitty and Ghostty: they show where a link leads when the mouse is over it, and open it with their own key and click. As the TUI uses the mouse, you may have to hold shift as well.
- Click the number of a task in a text, such as #85, task 85 or tasks 84 and 56, to open the task. What you are writing stays.
- `L` goes to the next link that is visible in the pane with the focus: an address, the number of a task, an image, or a button that copies code. `enter` opens it, or copies the code, and `esc` leaves the links.

## NEEDS YOU and NOW: what waits and what runs

The top of the screen says what goes on. Click an item to go there. If not all fit, `+2 more` shows the others.

- **NEEDS YOU** has a button for every decision that waits for you. It pulses softly while something waits, flashes when something new arrives, and stays still while you have one of the decisions open or write a text. It only does so with 24-bit colors.
- **NOW** says what each running agent does, or why nothing runs. For a worker that reports its progress this is its current step, such as `Task 3: 3/6 Write the tests`. If a worker is free although there are tasks to start, it also says why.
- `o` shows a proposal that waits. It also takes you to a question of a worker, or to finished work that needs a review.
- Next to each agent that runs, NOW shows its model, such as `Task 3, Opus 5.6`, if there is room. The output of a task shows the model of its current or last run, and which others earlier runs used. The title of the conversation shows that of the planner. It is the model that the agent reports, which can differ from your settings. Codex does not report one, and runs from before this was recorded have none.

### Symbols and states of tasks

- The symbol of a task says whether it needs you: `?` a question, `◆` an approach or a review and `✗` a failure do. `●` goes on by itself, `○` waits, `■` is on hold or paused and `✓` is done. The words next to it say what for.
- While an agent works, its sign turns: `◐`. It stands still as `●` while the agent waits, for example for its turn to run a heavy command, and while another window has the focus.

### Times of tasks

- A time such as `12m` after the state of a task, in the list, on the board, and in NOW, says since when it is in that state. In NEEDS YOU it says how long a decision has been waiting for you, and a finished task says how long it took from start to end, such as `took 3h 5m`.
- The details of a task say when the work started and ended, and have two sums, such as `3h 5m in total, agents worked 24m`: the first is the whole time from the start, also while the work waited, and the second only what its agents needed in all runs together.
- If there is little room, the times are left out first. They are also missing if they are not known, such as for old work.

### Allow the commands of a project

- If a project wants to run commands, they are listed below NEEDS YOU. `t` allows them, but only after you have seen all of them. The button **t allow these commands** does the same, but asks once more, because a click can be an accident.

### The line about a missing AGENTS.md

- If the merged files have no `AGENTS.md`, a line at the top says so, because agents then have to explore the code for each task. `A`, or **ask the planner**, sends the planner a message that asks for a task to write a short one. You decide about its proposal as usual. `D`, or **do not show again**, only removes the line. Both end it for good in this project. For Claude, a `CLAUDE.md` or `.claude/CLAUDE.md` is enough. Codex does not read these. The line is not there if the project has fewer than 10 files, if the window is small, or while something below NEEDS YOU has to be read first.

## Write to the planner and accept a plan

- `m` writes to the planner. It proposes a plan. `o` shows the proposal, and `a` accepts it.

  ![A new plan: the user describes a small shop in the conversation on the right, and in the middle are the milestones and tasks that the planner proposes, below the buttons Accept and Reject](plan.png)

- A proposal that you leave with `esc`, to decide later, still waits, and `o` shows it again.

## The conversation with the planner

- The conversation looks like a chat: your messages are on the right, those of the planner, the [architect](settings.md#the-architect) and connected agents on the left, each in its own color. The name and the time are above the first of several messages in a row, and a line shows where a day begins. What happened to a task is a short line in between, such as `✓ Task 3 (Search for products) is merged.`, and the task has the full report.
- A message that you send is there at once. Below it you see how far it is: `○ Sending`, `✓ Sent`, and `✓✓ Read` once the planner works with it. If it could not be sent, it says why, and `m` or a click opens the text again.
- While you read further up, nothing moves. A button such as `↓ 2 new messages` at the end of the conversation, or `G`, goes to the first new one, and without a new one to the end.
- With Claude, the answers of the planner appear while it writes them. Until then, the last line of the conversation says what it does and for how long, such as `Reading view.rs, 12s`. The view follows the text only while you are at its end, and stays still while you select something. Codex reports only whole messages.
- If the planner is interrupted, what it wrote stays and is marked with `○ Not finished`.

### Start fresh: a new session of the planner

- `N`, or the button **N start fresh** below the conversation, lets the planner go on in a new session, for example before a long break. Every step of a long session costs more, most of all after a break. First you see how large the session is, and whether this is worth it yet. The planner finishes its turn, writes short notes and goes on with them, and a line says when it is done. The conversation stays visible. Above 120,000 tokens, the planner does this by itself.
- When the session of the planner has become long, the last line of the conversation says `Tidying its notes` after an answer. It then writes down what still matters, and goes on in a new session, which costs less. The conversation stays as it is, and a message that you write meanwhile is answered afterwards.

## Text boxes and drafts

- In a text box, `enter` sends and `ctrl+j`, `shift+enter` or `alt+enter` starts a new line. The usual keys to move, select and undo work, and so does the mouse. `ctrl+u` clears the box.
- While you write, the wheel scrolls whatever is under the mouse, and `page up` and `page down` scroll the text beside the box.
- `ctrl+g`, or its button in a text box for longer texts, opens the text in your own editor: `$VISUAL`, or otherwise `$EDITOR`. Save and close it, and the text is in the box, where only `enter` sends it. The agents go on meanwhile. If the editor ends with an error, such as with `:cq` in vim, the box keeps its text. An editor with a window of its own must wait until you close the file, as in `export EDITOR="code --wait"`.
- `esc`, or a click on something else, leaves a text box and keeps the text as a draft. A mark shows where unsent text is, and the key that opened the box, or a click, continues it. Drafts are lost when you leave the TUI, so `q` asks first. If the question, the review or the proposal is gone, its draft is dropped with a notice and never sent to anything else.

## Tasks: list, order and details

- The list of tasks shows what is still open. The finished tasks of each milestone are behind a line such as `▸ 12 finished`. Click it to show or hide them, or go to it with the arrows and press `enter` or `space`. Work that waits for a review stays visible.
- The lines of the finished tasks are closed when you start the TUI, and one opens by itself when you go to a finished task from elsewhere, such as the search or a link. If the task that you look at becomes finished, it stays visible until you select something else.
- `v` switches the details between the worker's output, its changes so far, its progress, its approach, its instructions and the review. If not all tabs fit, `+2 more` shows the others, and the open one stays visible wherever there is room for both.

### The order in which tasks start

- Tasks start by themselves, in the order of the plan. A task that has to wait, for another task or because a worker changes the same files, lets the next one go first. New tasks are at the end.
- A number such as `1st` or `2nd` shows the place of a task in the expected order, and the words next to it say what it waits for.
- To change the order of the tasks, tell the planner.
- To change which task starts first, drag its card up or down in **Next** or **On hold**, or select it and press `shift+↑` or `shift+↓`. A line shows where the card will be, and the column scrolls while you hold the card at its upper or lower edge. `esc` cancels. Work that has begun goes first, and a task still waits for the tasks that it needs, so some places cannot be reached. Then the line is at the closest possible place, and the last line of the screen says why, such as “#85 still waits for #63”. A task on hold stays on hold.

### Tasks that a task needs or waits for

- The instructions of a task list the tasks that it **Needs**, **Waits for** and is **Needed by**, each with its state. Click one to open it, or select it with `]` and `[` and press `enter`. While you look at a proposal, the states are still those of the current plan.
- `backspace`, or a button such as **Back to 73**, leads back to the task and the place in its text that you came from, also over several steps. Selecting a task in the list, on the board or in the graph starts again, without a way back.
- A list of more than six such tasks shows five, those that are not done first, and a line such as `+4 more, 3 done` shows the rest.

### Put a task on hold or pause it

- `H`, or the button in the details, puts the selected task on hold, so that it does not start. You can say why, or leave that empty. `H` again releases it at once.
- If the work of a task has begun, `H` pauses it instead, also for a whole group and for work that you added with `n`. The worker stops, and keeps its files and its conversation. The task then says `paused by you` or `paused by the planner`, with the reason, and `H` again lets it go on as soon as a worker is free. Paused work takes no place of a worker and holds back no other task that changes the same code.
- A question or an approach of paused work is not in NEEDS YOU. You can still answer it in the details, but the worker goes on only after `H`.
- A pause of more than about an hour costs more tokens, because the context of the worker has to be loaded again. Work that waits for your review, is being merged or has failed cannot be paused. `p` still pauses the whole project.

### Write to a worker

- `w`, or the button **w write to worker**, sends a message to the worker of the selected task, for example “also make the tabs look like buttons”. A running worker stops what it is doing, reads the message and goes on with its files and its conversation. If its work waits for its next turn, is paused or has failed, it reads the message when it goes on. The box says which of these applies.
- The output shows each message to a worker with who wrote it, when, and whether the worker has read it, also those of the planner and of connected agents. The review shows the messages that the worker has read below its summary.
- If a message to a worker cannot be sent, because the worker has asked something or handed in its work, the text stays and you see what to do instead.

### Choose the model of a task

- If your settings offer models for tasks, the instructions of a task say which one it uses, who chose it and why, such as `Model: small (Claude, Haiku 5.5), chosen by the planner: only a text changes`.
- `M`, or the button **M model**, opens the list to choose another model for the task or the default, until a worker has the task.

### Groups: several tasks for one worker

- The planner can give several small, related tasks to one worker as a group. You then review and approve them once, and they become one commit. The details of each task link to the others under **Done together with**, and its card on the board says “with 5 and 6”. All tasks of a group have the same state, and they move together when you change the order.
- The summary of a group begins with the result of each task. One that was not done opens again when the rest is merged. If you cancel the work, all of them open again.
- `U` dissolves a group that has not started, and each task then starts on its own.

## Board: tasks as cards

- `b`, or the button **b Board** above the tasks, shows all tasks as cards in five columns: **On hold**, **Next**, **Working**, **Needs you** and **Done**. The top card of Next starts first. On hold shows first the paused work, then the tasks that you or the planner put on hold, and below them the tasks that wait for one of these. The arrows move between the cards, and `enter` or a second click shows a card in the panes, where you can decide about it. `b` or `esc` closes the board. A narrower terminal shows some columns only as a title or a button, which opens them.

![The board with the tasks as cards in the columns On hold, Next, Working, Needs you and Done](board.png)

*Every task is a card. Move between the cards with the arrows, and press `enter` to open one in the panes.*

## Graph of the tasks

- `g` shows the graph of the open tasks. While it has the focus, `d`, or a button such as **d Show 42 finished** above it, adds the finished tasks and hides them again.
- In terminals that can show pictures, such as Rex, kitty and Ghostty, the graph is a picture of all these tasks. Zooming in shows more of the title and of the state, not larger letters. Each box also has the name of the task's milestone, except for small ones in the picture and where a long state leaves no room. Small boxes have the number, the beginning of the title and the color of the state, and the smallest only the number and the color.
- `s`, or the button **s Show as text**, switches from the picture of the graph to text and back until you close the TUI. The text keeps its size: there the wheel and dragging move it.
- `f`, or the button **f Fill window**, gives the graph the whole window. `f` again, **f Show panes** or `esc` brings back the panes, and so does opening a task or showing another pane. The zoom and its place stay until you close the TUI, and the graph fills the window again the next time, unless you left that with `f` or `esc`.
- The graph of a proposal always shows every task that it adds or changes.

  ![The graph of all tasks in the whole window: boxes in the colors of their states, with arrows from each task to those that need it, and below them the description and the links of the chosen task](graph.png)

  *The graph as text, after `f` for the whole window and `d` for the finished tasks.*

### Zoom and move the graph

- The wheel zooms the picture of the graph towards the pointer, dragging moves it, and shift with the wheel or a sideways swipe moves it sideways.
- `+` and `-` zoom the picture of the graph around the selected task, or around the middle if it is not visible, and `=` shows everything again. The buttons **+ Zoom in**, **- Zoom out** and **= Show all** do the same, and show only their keys if there is little room.

## Output and progress of a worker

- The output shows what a worker or reviewer did, one block after the other: messages, commands with their results, changed files as a diff, and lists of steps. The mark says how it went: green for finished, red with the error for failed, blue while it runs, and an open circle if the run ended first. What a subagent did has a bar `┊` at its left.
- Long results in the output are closed: click `+ 34 lines` or the title to open one, and press `e` to open or close all.
- While the agent works, the last line of the output says what it does now, or that it waits for its turn, and for how long. The output follows what is new only while you are at its end.
- A finished step shows at its right how long it took, such as `2m 14s`. Steps of less than 2 seconds show no time, so that the long ones stand out, and a very narrow pane shows none.
- If a command of the agent had to wait for its turn, its time includes the wait. The line `Waits for its turn to run ...` shows how long the wait alone was.
- Very long results show their beginning and end. Everything is in `~/.local/share/choreographer/runs`.
- Each command shows what it changed in the files, also if it was a script, and for Claude and Codex alike. A closed block names all changed files with the number of added and removed lines. The files are compared after a command has ended, so if several run at the same time, or one goes on in the background, the block says that another command may have made some of the changes. Files that git ignores are left out, and binary files, links and files above 1 MB are only named.

### Progress: steps and notes

- Workers list the steps of their task and leave short notes: what they did, what they found out and what comes next. While a worker runs, the current step and the newest note are above its output.
- The view **Progress** has all steps and notes, also after the work has ended. The bar counts finished steps and says nothing about the time that is left. A worker that reports nothing has no such view.

### Changes so far

- **Changes so far**, next to the output, shows everything that a worker has changed since it started, while it still works. It looks like a review and has the same keys to move, but you cannot comment or approve there. It follows the files at most once a second, also while a command still runs, and stays at the line that you read. `▌` marks what is new since you last looked, until you leave the view and come back. While a worker waits for an answer, you see its last state. Very long files are named with their number of lines, and the review has all of them.
- When the work is finished, the review takes the place of **Changes so far**, and for two seconds the keys that decide only say so.

## Decide: accept, approve, answer or reject

- What needs you is decided in one place, at the top of the details. It has the color, the symbol and the title of the open item in NEEDS YOU, says what to do, and has a large button for each answer: `a` accepts, answers or approves, `r` requests changes, comments on an approach or tries failed work again, `x` rejects a proposal or finished work or dismisses a question of the planner, and `c` cancels work that is not finished.
- `J` [lets the architect decide](#let-the-architect-decide) a proposal or a question.
- The most likely answer is green, and one that throws something away is dark red. The place with the answers stays while you scroll and while you switch the view. If checks failed, or if an answer is not possible now, it says so.
- A confirmation replaces the buttons for the answers: `y` means yes, and `n`, `esc` and every other key mean no. A question that is about something else, such as leaving, stopping everything or opening a link, is in a box in the middle of the screen.
- After a decision, the place with the buttons says what happens now and offers the next item, which `o` or a click opens. Nothing opens by itself. The message goes away when you do something else, but not when you scroll.

## Questions with answers to choose from

- A question of a worker opens as a list of answers, with what follows from each. Below it, `★` marks what the worker or the planner recommends, and why, each in a color of its own. `☆` marks what one of your [connected agents](mcp.md#recommendations) recommends, with its name.
- In the list of answers, the arrows move, and a number or a click chooses. Only `enter`, or a click on its button, sends. If you can choose several, `space` or a click switches an answer on or off. The last entry is always **Write my own answer**, and `c` adds a comment.
- Several questions come one after another, `←` goes back, and you see all answers before you send them together. A row above the question shows all of them and which have an answer (`✓`), and a click goes to one.
- `J` [lets the architect decide](#let-the-architect-decide) a question, and keeps what you have chosen.
- `esc` leaves the list of answers and keeps what you have chosen, too, until you leave the TUI.
- The text of the question can be selected and copied, but the answers are buttons. A question without answers to choose from opens a text box directly below it.

  ![A question with a list of numbered answers, where the worker and the planner each recommend one with a star](question.png)

  *Choose an answer with the arrows and press `enter` to send it.*

### Questions of the planner

- The planner asks you in the same way as a worker when a decision is yours. Its question is in NEEDS YOU, such as `? Planner: Where do we store orders?`, and in the conversation, where a click opens it as well. It waits until you answer it, also after a restart, and the planner goes on with other things meanwhile.
- To give no answer to a question of the planner, leave the list with `esc` and press `x`. You can also just write to the planner, which takes a question back once it is settled.

## Approaches

- A worker can show its **approach** before it changes anything: what it will do, and what it has to know first. The instructions of a task say whether its worker does, and who decided it: you, the planner, or the setting `approach_first`. While the worker reads, its state is `prepares its approach, changes nothing yet`.
- `F`, or the button **F approach first**, switches whether the worker shows its approach first, until a worker has the task. In a group, one task that needs it is enough for all of them.
- An approach that waits is in NEEDS YOU as `◆ Approach`, and the view **Approach** shows it with its questions.
- `a` approves the approach, and the worker starts. If it has questions, you answer them in a list, and its last step approves. `page up/down` also scroll the approach below this list.
- `r` comments on the approach: the worker gets your comment with the answers that you have chosen so far, and writes a new version. While a comment is unsent, you cannot approve.
- The view **Approach** stays after your decision, with your answers and your comment, so that you can compare the finished work with it.

  ![An approach with its text and the buttons Approve, Comment and Cancel this work](approach.png)

  *Press `a` to approve the approach, `r` to comment on it, or `c` to cancel this work.*

## Review finished work

- A review that you open gets the whole width: the tasks and the conversation slide away, and come back as they were when you leave it. While you only move through the list with the arrows, a review appears beside it. In a terminal with less than 60 columns, nothing changes.
- `z`, or the button **z show panes**, brings the tasks and the conversation back during the review, and **z whole width** hides them again. `<`, `>`, `1`, `3` and `tab` bring back one side only, and so does `m` with the conversation.
- Long lines and comments in a review and in **Changes so far** are broken into several. If one is higher than the pane, `↑` or `↓` at the left edge shows that it goes on. The arrows, `page up`, `page down` and the wheel scroll through it to its end before they go on to the next line, and the wheel sideways, or with `shift`, stays in it.
- At the top of a review, `☆` marks what your [connected agents](mcp.md#reviewing-finished-work) recommend about this version: to approve it or to request changes, with the name of the agent and its reason. Nothing is decided by that. It scrolls away with the summary, and a `☆` above the changes reminds you of it. One that arrives while you read moves neither the cursor nor your comments. If a connected agent sent the work back before, the review says below it what the agent asked for.
- `x`, or the button **x Reject**, rejects finished work, from the review and from the other views of the task. A box asks why, and you can leave it empty. Your comments are not sent, and the branch of the work is kept. The task is then on hold with your reason, so that nothing starts until you release it with `H`. If one worker did several tasks together, all of them are on hold.

  ![Finished work with the title Review, its summary, its changed files and the buttons Approve, Request changes and Reject](review.png)

  *Press `a` to approve the finished work, `r` to request changes, or `x` to reject it.*

### Files and functions that changed

- `f`, or the button **f files** above the changes of a review, lists the changed files with the number of added and removed lines, and of your comments. Below each file are the functions, methods and types with changed lines: `+` was added, `~` changed and `-` removed. The arrows, the wheel and `page up/down` move, `enter` or a click jumps to the first changed line, and `esc` goes back to where you were. **Changes so far** has the same list, with files only.
- The languages in which the list of changed files finds functions, methods and types are Rust, Ruby, Python, JavaScript and TypeScript, also with JSX. Something that was moved or renamed is listed as removed and added, because nothing is guessed. Changes outside of functions and types, such as imports, only count for the file.
- The line above the changes of a review names the file and the function of the cursor.

### Other work that was merged meanwhile

- What you review already fits everything that was merged before. If other work was merged while a worker was busy, both are combined and checked first, and the worker solves conflicts before you see anything, except in [generated files](settings.md#generated-files), which are built again without an agent.
- If something is merged while finished work waits for you, it is compared again. You only notice this if it does not fit any more: then it goes back to its worker, the last line and the history say why, and your comments move to its next version. Until this is known, the review says "Other work was merged since". You can still approve it, because the merge checks it again. If the work does not fit three times in a row, you decide.
- You approve work once: if it has to be adapted after that only because other work was merged, an agent compares it with what you approved. You are asked again if something else changed, a check fails, `[review]` wants you to see the files that differ, or the agent is not sure, and the review then says why.

## Failed work

- Failed work has the symbol `✗` and is in NEEDS YOU. `r` tries it again, and `c` cancels it. `w` [writes to its worker](#write-to-a-worker), which reads the message when it goes on.
- A reached limit of Claude is no failure, and the work goes on by itself. See [Limits and logins](#limits-and-logins-of-claude-and-codex).

## Ideas: discuss before there are tasks

- `/plan` in a message to the planner starts an **idea**, such as `/plan Regular customers get a discount`. You discuss it before any task exists, with an agent of its own that reads the code and the plan but changes nothing.
- `i`, or the button **i ideas** at the bottom, shows all ideas next to the conversation of the chosen one. The arrows or a click choose, `enter` writes, `n` starts a new one, and `esc` or `i` goes back. Each idea keeps its messages, its position and your unsent text. The button says how many ideas wait, because their agent answered, asks, has a draft for you or failed. Below 100 columns you see either the list or the conversation. The search does not find messages of ideas.
- `x` closes an idea without tasks, after a question, and `r` opens it again.

  ![The ideas: a list on the left, the conversation about a discount in the middle, and its open question, decisions and draft with three tasks on the right](ideas.png)

  *Press `a` to answer the question, `enter` to write to the agent, or `A` to put the draft into the plan.*

### Open questions and decisions of an idea

- The **open questions** of an idea and the **decisions** so far are next to its conversation, each decision with `(you)` or `(agent)` for who made it. `[` and `]` or the wheel scroll. In a window with less than 110 columns, `v` or a click above the conversation switches to them.
- `a`, a click on the question or its button **Answer** opens the same list as for a question of the planner, and you can also answer with a message. `tab` goes to the next question, `X` dismisses one without an answer, and `J` [lets the architect decide](#let-the-architect-decide).
- An idea with open questions is in NEEDS YOU, such as `? Idea: Coupons for regular customers`.
- `d`, or the button **d let the agent decide**, ends the discussion after a question: the agent withdraws its questions, decides what is open and drafts the tasks. Nothing is in the plan yet.

### Draft of an idea: put it into the plan

- The **draft** of an idea is below its decisions: the milestones and tasks that the agent would add, each task with its number in the draft, its description and what it comes after. `1` is a task of the draft, and `#12` is one of the plan.
- When the agent changes the draft, `(new)`, `(changed)` and `(removed)` say what is different since you last wrote or answered.
- When the agent has finished a draft and has no open question, the draft is in NEEDS YOU, such as `◆ Draft: Coupons for regular customers`, until it is in the plan or gone, or the idea is closed. A click there, or `o`, only shows it.
- `A`, or the button **A Put into the plan**, adds the tasks after a question. This ends the discussion, closes questions that are still open, and the planner prepares the tasks. If the draft does not fit the plan any more, you see why, and can ask the agent for a new one. Afterwards the tasks of the idea are listed in place of the draft. A click opens one, or `L` selects it and `enter` opens it.

## The architect

### Ask the architect

- To ask the architect yourself, begin a message with `@architect`, in the conversation with the planner or about an idea, also in the first message of a new one. The box then has the title `Ask the architect` in its color. The question has the title `You ask the architect`, and the answer comes from `Architect`. The planner or the agent of the idea stays quiet meanwhile. With your next message or answer to it, it gets everything that you and the architect said. Without an architect in the [settings](settings.md#the-architect), or while it still has a question of the conversation, nothing is sent and your text stays in the box.
- When the planner asks the architect, its question has the title `Planner asks the architect`, and the whole answer comes from `Architect`. Until then, the end of the conversation says `The architect is thinking` and for how long, also while the planner works. In a paused or stopped project it says `Waiting for the architect`, because the question may still wait to start. `K`, or the button **K Stop** there, stops it after a question, and if the planner asked, it goes on without the advice. In the conversation about an idea, it is the same.

### Let the architect decide

If you have an [architect](settings.md#the-architect), you can leave a single decision to it: an open proposal, or a question of a worker, the planner or the agent of an idea. Press `J`, or click **Let the architect decide** beside the other answers, also while the list of answers is open. It works at once and asks nothing.

- Meanwhile, the same place says `The architect decides this` and for how long, or `Waiting for the architect` if the project is paused or has a problem. It does not need you then, so it is not in NEEDS YOU, and a task says `the architect decides`. An idea is left out if the architect has all of its open questions.
- `J`, now **Take it back**, stops the architect. What you had chosen or written before is still there. If the architect has something else in the same conversation, this stops as well, so you are asked first. You can also just decide yourself.
- If it decides, the conversation shows the decision with its reason. If it leaves the decision to you, or if something fails, this is in NEEDS YOU again, with its advice or the reason above the answers, and you can let it decide once more.

On your phone, **Let the architect decide** is above the other buttons of an open proposal or question, and becomes **Take it back** while the architect has it. What it decides is not in the Inbox. You find a proposal at the top of the plan, and a question at its task, in the chat or in its idea. What you hand over in the Inbox stays there until you leave it, so you see what happens, can take it back, or can read the decision.

The architect never decides by itself. Approaches, finished work and drafts of ideas are always yours, and so is a question that the planner still looks at first.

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

## Search: find tasks, messages and other texts

- `/`, or the button **/ find** in the first line, finds a task while you type: by its number, by parts of words in its title or description in any order, and also with a small typing mistake. The best match is at the top. The arrows and the wheel move, and `enter` or a click goes to the task: on the board and in the graph if it is visible there, otherwise in the list and the details. `esc` or a click beside it closes the search, and nothing has changed. Without a text, it offers the tasks that you looked at last, and then what runs and comes next.
- A word such as `running`, `next`, `on hold`, `paused`, `needs you`, `review`, `conflicts`, `fixing`, `failed`, `merged` or `cancelled` limits the list of the search to tasks in this state, followed by those with the word in their title, and works together with other words, as in `running colors`.
- The same field of the search, `/`, finds everything else that was written in the project: messages of the conversation, instructions, questions of workers with their answers, comments of reviews, summaries of finished work, and the log. The results are below the tasks, grouped by kind, each with its passage, its task and its age.
- All words that you search for have to be in the same text, in any order and without regard to case and accents, and the beginning of a word is enough. Words for states limit only the tasks.
- `enter` or a click opens the text that was found, at the passage, and marks it for a moment, also in an old part of the conversation. A log entry opens the task that it names. Of the instructions, only the newest version is found, and what belongs to a cancelled attempt is not found any more once a new one has started.

## Usage: tokens and costs

- `u`, or the button **u Usage** in the title of the details, shows what tokens were used for: today (`d`), in the last 7 days (`w`) or in all time (`a`). A chart shows when, and `[` and `]` or a click on a column show its exact numbers.
- A bar in the usage shows on what kind of work: **Work** is the first work on a task, **Conflicts** resolves conflicts with other merged work, **Failed checks** repairs work whose checks failed, and **Requested changes** makes the changes that you or a reviewing agent asked for. **Planning**, **Architect**, **Reviews** and **Other** are the rest. A run that goes on after a question or an interruption keeps its kind, runs from before this was recorded count as **Work**, and kinds that used nothing are left out.
- Below the charts of the usage are all tasks and the planner, the largest first, and `s` shows milestones instead. `g` switches to a map, in which each task is as large as its share. `enter` or a click shows the tasks of a milestone, or the runs of a task with their models, times, steps and tokens, and from there `enter` opens the task. `esc` goes back.
- Charts and order of the usage are about **new context** and **output**. **Cached** tokens, which an agent reads again at every step, cost much less but are many more, so they are only a number, until `c` includes them.
- `$` shows dollars instead of tokens, everywhere in this view. They are the list prices that Claude reports, and with a subscription not what you pay. Codex reports no cost, so its runs are `unknown` there.
- `≥` in the usage means at least this much, because some runs were cut off, still go on or reported nothing. Merges without an agent are not counted. Steps are not known for Codex.

  ![The usage of the last 7 days in tokens: a column for each day, a bar with the kinds of work, and the tasks with the largest first](usage.png)

  *Press `d`, `w` or `a` for another period, `$` for dollars, or `enter` for the runs of a task.*

### What fills the context of an agent

- `f` in the runs of a task or of the planner shows **what fills the context** of the agent at the end of a session: instructions, files, output of commands, results of other tools and its own text, and below that the largest single items, such as a file that was read three times. A session goes on over several runs, for example when you send work back. `[` and `]` show the sessions of the reviewers, or earlier ones.
- The size of the whole context and of the instructions is measured, and `~` marks what is estimated from the length of the text. **Not visible** is what is left, such as thoughts. If the context was compacted, you see what is there since then. Codex does not report the size, so there you see only the estimated parts.

## Limits and logins of Claude and Codex

- With a Claude subscription, the first line shows what is left of its limits for five hours and seven days, and when they reset. This is the last report from Claude, which comes while agents work. Your other programs use the same limits, so less can be left by now. An old report shows its age.
- Without known limits the first line shows the usage instead, such as `$1.20`. It is what the agents report for their runs, and with a subscription not what you pay. `$1.20+` means at least this much, because some runs ended without a report. Codex never reports a cost, so its usage is `unknown`.
- `choreographer status` always shows the usage of each project, and which reached limit its work waits for.
- **If Claude reports that a limit is reached, nothing new starts with Claude until it resets.** NOW and the waiting tasks then say, for example, “Claude limit reached, continues at 00:20”, in the time of your computer. This is no error, and you need not do anything: the work goes on by itself in the same session, also after the computer slept or the daemon was restarted. As always, the project has to be open for this. Messages to the planner are kept and answered then.
  - `R`, or the button **R try now**, tries it at once in all projects, because a limit can be lifted earlier. If it is still reached, the work waits again.
  - Work with the other provider, merges and checks go on, and nothing that runs is stopped. If Claude still allows use beyond the limit, nothing waits.
  - If Claude does not say when the limit resets, it is tried again every 15 minutes. A weekly limit for Opus or Sonnet only stops agents with the same model in your settings.
  - Codex only says in the text of an error that its limit is reached, so this work still fails, and `r` tries it again.
- **If Claude Code or Codex is missing, logged out or too old, nothing new starts with it until you have solved that.** NOW and the waiting tasks say what to do, for example “Claude is not logged in, run `claude auth login`”, and the history says more. The work then goes on by itself within 15 minutes, or at once with `R`.
- The daemon keeps the environment that it was started with, so after you set or correct `ANTHROPIC_API_KEY` or `CODEX_API_KEY`, run `choreographer daemon stop` and start `choreographer` again from there. Codex does not use `OPENAI_API_KEY` here.

## Connected agents: permissions and decisions

- `E` shows what [connected agents](mcp.md), your own Claude Code or Codex sessions, may do in this project.
- `choreographer.toml` can only ask for a permission, see [Settings](settings.md#permissions-of-connected-agents). It counts after you confirm it in the window that `E` opens: `enter` or the button **Confirm**, then `y`. `enter` or **Revoke** takes it back at once, and it stays revoked until you confirm it again. A permission counts for every connected agent of the project, because their names cannot be verified.
- When `choreographer.toml` asks for something new, a quiet line at the top says so until you have opened the window with `E`. It holds up no work.
- **What connected agents decided for you** is in the same window, under **Decisions**: `tab` or a click switches between it and **Permissions**. Each entry has the agent, the time, the task or idea, the question, the answer and the reason. When there are new ones, the first line shows a button such as **E 3 new decisions** everywhere, and nothing else: no notification, and no work waits. A click on it opens the list, and so does `E`, unless a new permission is requested.
  - `enter` goes to the task, the idea or the question. `r` marks an entry as read, and `a` all that you have seen. One that has just arrived stays unread, and does not move the list: **G ↑ 1 newer** goes to it. `page up/down` scrolls a long entry. Older ones are loaded when you come near the end, so the whole history stays available.
  - In a terminal with less than 90 columns, `enter` first shows the entry in place of the list, and `esc` goes back.
  - Tasks, conversations and ideas also say when a connected agent has decided, such as “Answered by Codex, a connected agent”. The output of a task says “Approved by” or “Sent back by” for finished work, with the changes and the reason, also after it is merged. The name is what its program calls itself and is not verified.

## Color themes

- `T`, or the button **T themes** in the complete help, opens the list of color themes: Choreographer (the default), Catppuccin Latte, Frappé, Macchiato and Mocha, Gruvbox dark and light, Tokyo Night, Nord, Dracula, Rosé Pine, and Solarized dark and light. The whole screen shows each theme while you move through the list. `enter` or a click uses one, and `esc` or a click beside the list goes back to the one before. This is only for trying out: it is written nowhere and lasts until you leave the TUI or change the theme in the settings. Colors that would be hard to read are a little stronger than in the original palette.

  <table align="center">
    <tr>
      <td align="center" width="33%"><img src="themes/catppuccin-mocha.png" width="270" alt="The review of finished work in the theme Catppuccin Mocha, with its buttons and changed lines"><br>Catppuccin Mocha</td>
      <td align="center" width="33%"><img src="themes/gruvbox-dark.png" width="270" alt="The review of finished work in the theme Gruvbox dark, with its buttons and changed lines"><br>Gruvbox dark</td>
      <td align="center" width="33%"><img src="themes/solarized-light.png" width="270" alt="The review of finished work in the theme Solarized light, with its buttons and changed lines"><br>Solarized light</td>
    </tr>
  </table>

- To keep a theme that you chose with `T`, add it to your [settings](settings.md#color-theme). The list shows the line for it, and `y`, or the button **y copy**, copies it. Put it into `config.toml` for all projects or into `choreographer.toml` for one, above the first `[table]`, because TOML would otherwise read it as a part of that table. If the file has a `theme` already, replace it.
- `a` in the list of themes, or the button **a Follow light and dark**, uses one light and one dark theme. The list marks them with `light` and `dark`. A light theme that you choose replaces the light one, and a dark theme the dark one. Choreographer asks the terminal for its background at the start and when the window gets the focus. If the terminal does not tell it, such as in tmux, the dark theme is used, and the list says so. The switch is off by default.
- You can define themes of your own, see [Your own themes](settings.md#your-own-themes).
- The colors and the themes need a terminal with 24-bit colors, such as kitty or Ghostty (`COLORTERM=truecolor`). Others get the 16 terminal colors on their own background, without colors for code, and `NO_COLOR=1` turns all colors off.

## Pause, stop and leave

- `p` pauses the project: work that runs is finished, but nothing new starts, and the planner ends its turn and answers no new messages. A pause stays when you leave and come back.
- `S` stops everything at once and leaves. The work is kept, and goes on when you open the project again.
- While the project is paused or stopped, a line below the first one says so in every view, with what still runs. `p`, or its button **p resume**, lets the project go on. You can still write to the planner and about ideas: the messages are kept and answered then, as a line at the text box says.
- `q` leaves. Work that has started finishes in the background, but nothing new starts until you come back.

## Promote merged work to your main branch

- Merged work stays on the branch `choreographer/integration` until you promote it. The first line shows how much waits, such as **P Promote 5 tasks to main**. `P`, or a click there, lists these tasks and the number of commits, and `enter` or a click opens one. `P` again, or the button **Promote**, asks once and then moves your main branch forward by exactly these commits. If that is not possible, for example because of changes that you have not committed, the list says why and what to do, and nothing is changed.
- `choreographer promote` does the same as `P`, but in a shell, with everything that is merged. Nothing else touches your branches, and nothing is ever pushed.

## Print the graph with `choreographer graph`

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

![The open tasks of a small shop, drawn by D2: the milestones Accounts and Checkout as large boxes, in them the tasks with their numbers, titles and states, in blue what is worked on, in yellow what needs a review and in violet what is on hold, and arrows to the tasks that wait for them](plan-graph.svg)

If arrows cross tasks in the picture of D2, `d2 --pad 20 --layout elk - plan.svg` draws them around the tasks, but the picture gets wider.

## Ask agents how Choreographer works

You can ask the planner, the agent of an idea or the architect how Choreographer works or is set up. They look it up in this document, [docs/web.md](web.md), [docs/settings.md](settings.md), [docs/mcp.md](mcp.md) and the [README](../README.md), in the version that belongs to the daemon that runs, and so can your connected agents. They can also read which [settings](settings.md) apply to the project now, and whether each comes from `choreographer.toml`, `config.toml` or the default. So you can ask, for example, for a cheaper model for conflicts: the agent answers with the exact lines and the file, and you change the file yourself.

### Other commands

`choreographer --help` lists the other commands. To plan from another Claude Code or Codex session, see [docs/mcp.md](mcp.md).

## Copying text

- Drag over text to select it, in the conversation, in the details and in a review. It is copied when you release the button. A double click copies a word, where a path, an address or an option such as `--release` is one word, and a third click copies the whole line. Go beyond the upper or lower edge of the pane to scroll.
- Every block of code has a button **Copy** above it. It copies all of the code exactly as it was written, with its tabs, also what is not visible. `C` copies the newest code of the conversation. There is no line break at the end, so a shell does not run the last command by itself.
- You get the text without bars, line numbers and the signs of a diff, and without line breaks that are only there because the pane is narrow. A table stays as it is shown, and tabs in selected text are spaces.
- In the output, a click on the title of a block opens or closes it, so drag over a command to copy it. What is hidden behind `+ 34 lines` is not copied, so open the block first.
- `esc` or the next click removes the selection. It also ends when the width of the pane changes or when its text changes.
- In a text box, `ctrl+c` copies what is selected. Selecting alone copies nothing there, so that you can replace it with what is in the clipboard. Without a selection, `ctrl+c` leaves the TUI as always.
- More than 100 KB is not copied, and the last line says so.

### If copied text does not arrive in the clipboard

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
