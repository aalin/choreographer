<img src="crates/choreographer-web/page/icons/icon-512.png" alt="" width="128">

# Choreographer

Choreographer lets several coding agents work on one project at the same time. You tell a planner what you want, and it splits the work into tasks. Workers, which are Claude Code or Codex, do the tasks in parallel, each in its own copy of the files. You review what they did, and nothing reaches your main branch until you say so.

It is an early version for macOS, and runs in your terminal. Your phone can show it, too.

![The board with the tasks as cards in the columns On hold, Next, Working, Needs you and Done](docs/board.png)

*The board: every task is a card, and its column says how far it is.*

The planner also knows which task needs which. Tasks that do not depend on each other can run at the same time.

![The graph of all tasks in the whole window: boxes in the colors of their states, with arrows from each task to those that need it, and below them the description and the links of the chosen task](docs/graph.png)

*The graph: an arrow leads from a task to those that need it.*

## Start

You need:

- git 2.38 or newer, and Rust
- a login for Claude Code or Codex. Claude Code is the default, and the [settings](docs/settings.md#providers-models-and-effort) change that.
- a project that is a git repository with at least one commit

Run the first command in your copy of this repository, and the others in your project:

```sh
cargo install --path crates/choreographer
cd your-project
choreographer
```

### From the first message to finished work

1. **Say what you want.** Press `m` and write to the planner. It proposes a plan. `o` shows it, and `a` accepts it.
2. **Allow commands.** If the project has commands of its own, such as its tests, you see them first, and `t` allows them.
3. **Let the workers work.** Tasks start by themselves. At the top, **NOW** says what each agent does, and **NEEDS YOU** shows what waits for you. `o` or a click takes you there.
4. **Answer questions.** Choose an answer with the arrows, and press `enter` to send it. Some workers first show their approach, which is how they want to do the task. `a` approves it.
5. **Review the result.** `a` approves finished work, `r` requests changes, and `x` rejects it. Approved work is collected on a branch of its own, `choreographer/integration`.
6. **Promote it.** `P` moves your main branch forward to the approved work, after you confirm it. Nothing is ever pushed.

`1`, `2` and `3` move between the tasks, the details and the conversation, and the mouse works, too. `?` shows the keys that work where you are. `p` pauses the project, and `q` leaves: work that has started finishes in the background, and nothing new starts until you come back.

![A new plan: the user describes a small shop in the conversation on the right, and in the middle are the milestones and tasks that the planner proposes, below the buttons Accept and Reject](docs/plan.png)

*Step 1: a new plan, which waits for your answer.*

<table align="center">
  <tr>
    <td align="center" width="50%"><a href="docs/question.png"><img src="docs/question.png" width="400" alt="A question with a list of numbered answers, where the worker and the planner each recommend one with a star"></a><br>Step 4: a question of a worker, with recommendations</td>
    <td align="center" width="50%"><a href="docs/approach.png"><img src="docs/approach.png" width="400" alt="An approach with its text and the buttons Approve, Comment and Cancel this work"></a><br>Step 4: an approach, before anything is changed</td>
  </tr>
</table>

![Finished work with the title Review, its summary, its changed files and the buttons Approve, Request changes and Reject](docs/review.png)

*Step 5: finished work, with its summary and its changes.*

### Safety

> [!WARNING]
> **Workers are not isolated from your computer.** They run with Claude Code's `auto` permission mode, which is a check and not a container, or in Codex's `workspace-write` sandbox, which still lets them read your files. Use Choreographer only on projects that you trust.

> [!IMPORTANT]
> **A repository's own agent settings do not apply**, also if you trust it in Claude Code or Codex, because they could run code without asking you. This is about `.claude/settings.json`, `.codex`, and skills with hooks or embedded commands. Instructions such as `CLAUDE.md` and `AGENTS.md` still count. [What to do if you need such a hook](docs/settings.md#agent-settings-of-a-repository)

## Ideas, usage, themes and a picture of the plan

You can discuss an idea before it becomes tasks, and see what the tokens were used for:

<table align="center">
  <tr>
    <td align="center" width="50%"><a href="docs/ideas.png"><img src="docs/ideas.png" width="400" alt="The ideas: a list on the left, the conversation about a discount in the middle, and its open question, decisions and draft with three tasks on the right"></a><br>An idea with its open question, decisions and draft</td>
    <td align="center" width="50%"><a href="docs/usage.png"><img src="docs/usage.png" width="400" alt="The usage of the last 7 days in tokens: a column for each day, a bar with the kinds of work, and the tasks with the largest first"></a><br>The usage of the last 7 days</td>
  </tr>
</table>

There are 13 color themes, and you can define your own. `T` shows them:

<table align="center">
  <tr>
    <td align="center" width="33%"><img src="docs/themes/catppuccin-mocha.png" width="270" alt="The review of finished work in the theme Catppuccin Mocha, with its buttons and changed lines"><br>Catppuccin Mocha</td>
    <td align="center" width="33%"><img src="docs/themes/gruvbox-dark.png" width="270" alt="The review of finished work in the theme Gruvbox dark, with its buttons and changed lines"><br>Gruvbox dark</td>
    <td align="center" width="33%"><img src="docs/themes/solarized-light.png" width="270" alt="The review of finished work in the theme Solarized light, with its buttons and changed lines"><br>Solarized light</td>
  </tr>
</table>

`choreographer graph` prints the plan as text, from which D2 or Graphviz [makes a picture](docs/tui.md#print-the-graph-with-choreographer-graph):

<p align="center"><a href="docs/plan-graph.svg"><img src="docs/plan-graph.svg" width="600" alt="The open tasks of a small shop, drawn by D2: the milestones Accounts and Checkout as large boxes, in them the tasks with their numbers, titles and states, in blue what is worked on, in yellow what needs a review and in violet what is on hold, and arrows to the tasks that wait for them"></a></p>

## On your phone

When you are not at your computer, a page on your phone shows what waits for you. You can answer, review and write to the planner there, and it can notify you.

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

Do this once:

1. Install [Tailscale](https://tailscale.com), which connects your devices privately, on your computer and on your phone. Log in with the same user on both.
2. Run `choreographer web --tailscale`. The first time, Tailscale may show a link to allow HTTPS.
3. Scan the QR code with your phone's camera, and enter the code from the terminal.

After that, the same command is enough, and your phone needs no code.

## Read more

- [The terminal](docs/tui.md): every view and key, ideas, search, images, copying text and notifications.
- [The phone](docs/web.md): every place of the page, notifications, the home screen and who can open it.
- [Settings](docs/settings.md): models, checks, limits, themes and permissions. All of them are optional, and `choreographer init` writes a first file that fits your project.
- [Your own agents](docs/mcp.md): plan and supervise from another Claude Code or Codex session.
- [Architecture](docs/architecture.md): how it works, and what is not built yet.
- [Development](docs/development.md): how to check and try changes of Choreographer itself.
