<img src="crates/choreographer-web/page/icons/icon-512.png" alt="" width="128">

# Choreographer

Choreographer runs coding agents in parallel on one project. You describe what you want to a planner, which maintains a graph of tasks. Workers (Claude Code or Codex) do the tasks in separate git worktrees. You review the results, and approved work is merged into the branch `choreographer/integration`.

It is an early version for macOS. See [docs/architecture.md](docs/architecture.md) for how it works and what is not built yet.

![The board with the tasks as cards in the columns On hold, Next, Working, Needs you and Done](docs/board.png)

*Every task is a card. Move between the cards with the arrows, and press `enter` to open one in the panes.*

## Start

You need git 2.38 or newer, Rust and a login for Claude Code or Codex. Claude Code is the default, see [Settings](docs/settings.md#providers-models-and-effort). Your project must be a git repository with at least one commit, because each worker starts from a commit.

```sh
cargo install --path crates/choreographer
cd your-project
choreographer
```

If the directory cannot be opened, the screen says why and shows the commands that help. Run them in another terminal, then press `r` to try again.

`choreographer init` in the project writes a first `choreographer.toml`, with the settings that fit its files. It is optional.

The way from your first message to merged work:

- `m` writes to the planner. Say what you want, and it proposes a plan. `o` shows the proposal, and `a` accepts it.

  ![A new plan: the user describes a small shop in the conversation on the right, and in the middle are the milestones and tasks that the planner proposes, below the buttons Accept and Reject](docs/plan.png)

- **NEEDS YOU** at the top has a button for every decision that waits for you, and **NOW** says what each agent does. `o` takes you to a proposal, a question or finished work, and a click on an item does the same.
- If the project wants to run commands, `t` allows them after you have seen all of them.
- Tasks then start by themselves, in the order of the plan. `1`, `2`, `3` or `tab` moves between the tasks, the details and the conversation, and the arrows move in them.
- A worker can ask you something. Choose an answer with the arrows and press `enter` to send it.
- Finished work waits for your review. `a` approves it, `r` requests changes, and `x` rejects it. Approved work is merged into `choreographer/integration`.
- `w` writes to the worker of a task, and `H` puts a task on hold or pauses it.
- `P` promotes the merged work: it moves your main branch forward, after a question. Nothing is ever pushed.
- `p` pauses the project, and `q` leaves. Work that has started finishes in the background.
- `?` shows the keys that work where you are, and `?` again the complete help. The mouse works too.

[docs/tui.md](docs/tui.md) describes all of this in detail, and also the board, ideas, search, usage, images, copying text and notifications.

**Workers are not isolated from your computer.** They run with Claude Code's `auto` permission mode, which is a check and not a container, or in Codex's `workspace-write` sandbox, which still lets them read your files. Use Choreographer only on projects that you trust.

**A repository's own agent settings do not apply**, also if you trust it in Claude Code or Codex, because they could run code without asking you. This is about `.claude/settings.json`, `.codex`, and skills with hooks or embedded commands. The output of a run says what was left out. If you want such a hook, put it into your own settings in `~/.claude` or `~/.codex`, which always apply, or use a [check](docs/settings.md#settings-of-one-project-in-choreographertoml). Instructions such as `CLAUDE.md` and `AGENTS.md` still count. If something was left out, agents read some of them and the skills as ordinary files.

### More pictures

![Finished work with the title Review, its summary, its changed files and the buttons Approve, Request changes and Reject](docs/review.png)

*Press `a` to approve the finished work, `r` to request changes, or `x` to reject it.*

![A question with a list of numbered answers, where the worker and the planner each recommend one with a star](docs/question.png)

*Choose an answer with the arrows and press `enter` to send it.*

![An approach with its text and the buttons Approve, Comment and Cancel this work](docs/approach.png)

*Press `a` to approve the approach, `r` to comment on it, or `c` to cancel this work.*

![The graph of all tasks in the whole window: boxes in the colors of their states, with arrows from each task to those that need it, and below them the description and the links of the chosen task](docs/graph.png)

*The graph as text, after `f` for the whole window and `d` for the finished tasks.*

![The ideas: a list on the left, the conversation about a discount in the middle, and its open question, decisions and draft with three tasks on the right](docs/ideas.png)

*Press `a` to answer the question, `enter` to write to the agent, or `A` to put the draft into the plan.*

![The usage of the last 7 days in tokens: a column for each day, a bar with the kinds of work, and the tasks with the largest first](docs/usage.png)

*Press `d`, `w` or `a` for another period, `$` for dollars, or `enter` for the runs of a task.*

`T` opens the list of [color themes](docs/tui.md#color-themes), here with the same review:

<table align="center">
  <tr>
    <td align="center" width="33%"><img src="docs/themes/catppuccin-mocha.png" width="270" alt="The review of finished work in the theme Catppuccin Mocha, with its buttons and changed lines"><br>Catppuccin Mocha</td>
    <td align="center" width="33%"><img src="docs/themes/gruvbox-dark.png" width="270" alt="The review of finished work in the theme Gruvbox dark, with its buttons and changed lines"><br>Gruvbox dark</td>
    <td align="center" width="33%"><img src="docs/themes/solarized-light.png" width="270" alt="The review of finished work in the theme Solarized light, with its buttons and changed lines"><br>Solarized light</td>
  </tr>
</table>

`choreographer graph` prints the plan as text, from which D2 or Graphviz [makes a picture](docs/tui.md#print-the-graph-with-choreographer-graph):

![The open tasks of a small shop, drawn by D2: the milestones Accounts and Checkout as large boxes, in them the tasks with their numbers, titles and states, in blue what is worked on, in yellow what needs a review and in violet what is on hold, and arrows to the tasks that wait for them](docs/plan-graph.svg)

## On your phone

Your phone can show a page with everything that waits for you, and with the plan, the conversations, the ideas and the files of your projects. `choreographer web` serves it, and can also notify you when something needs you. [docs/web.md](docs/web.md) describes the page, its [notifications](docs/web.md#notifications-on-your-phone) and [who can open it](docs/web.md#who-can-open-the-page).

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

1. Install [Tailscale](https://tailscale.com) on your computer and on your phone, and log in with the same user on both.
2. Run `choreographer web --tailscale`. The first time, Tailscale may show a link to allow HTTPS for your tailnet.
3. Scan the QR code with your phone's camera, and enter the code from the terminal.

After that, the same command is enough, and your phone needs no code. You can also [add the page to the home screen](docs/web.md#add-the-web-app-to-the-home-screen), like an app.

## Settings

`choreographer.toml` in your project and `~/.config/choreographer/config.toml` for all projects are both optional. [docs/settings.md](docs/settings.md) shows every line that they can have, and explains for example [models and providers](docs/settings.md#providers-models-and-effort), [the color theme](docs/settings.md#color-theme) and [turns for builds and tests](docs/settings.md#turns-for-heavy-commands-such-as-builds-and-tests).

## Development

`bin/check` runs the checks that your changes can affect. [docs/development.md](docs/development.md) describes it and the other scripts, which build the web page, show both apps with sample data and make the pictures.
