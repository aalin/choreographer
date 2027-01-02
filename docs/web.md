# The web page for your phone

The web page of Choreographer is an app for your phone, which also works in the browser of a computer. It is made by `choreographer web`. This document says how to set it up, how its notifications work, and what each of its places does.

## Open the web app on your phone

**The web app:** `choreographer web` serves a page for your phone, through [Tailscale](https://tailscale.com). Do this once:

1. Install Tailscale on your computer and on your phone, and log in with the same user on both.
2. Start the page:

   ```sh
   choreographer web --tailscale
   ```

   This finds your login and the name of your computer in Tailscale, and shows both. It also runs `tailscale serve`, which passes on the page to your phone. The first time, Tailscale may ask you to allow HTTPS for your tailnet, and shows a link for it. The page goes on when you have done that.
3. When it says that your phone can connect, scan the QR code that it shows with your phone's camera, or open the address above it, such as `https://mac.tail1234.ts.net`, on your phone. Enter the code from the terminal. It works once, within 10 minutes. `enter` in the terminal shows a new one.

After that, `choreographer web --tailscale` is enough, and your phone needs no code. `ctrl+c` ends the page and `tailscale serve` together.

### Add the web app to the home screen

To open the page like an app, with its own icon and without the address bar, add it to the home screen:

- **Chrome on Android**: open the menu `⋮`, tap "Add to home screen" or "Install app", and confirm. The app needs no new code, because it shares its data with Chrome. To make it, Chrome sends the address of the page to Google, with the name of your computer and your tailnet, and the icon. It sends nothing of your projects. If you do not want that, use the page in the browser.
- **Safari on an iPhone**: tap the share button, then "Add to Home Screen". The app has its own data, so enter a new code once.

If the app cannot reach your computer, it says what to check, and tries again by itself.

### Who can open the page

Only your Tailscale user gets in, and only from a device that has entered a code. Others in your tailnet, devices with a tag and visitors through Funnel are refused. Agents run as your user, though, and are [not isolated](../README.md#start) from your computer. See [docs/architecture.md](architecture.md#the-web-page) for what this protects against, and what not.

- `choreographer web --forget-devices` removes all devices and their notifications at once, for example after you lost your phone.
- Safari may forget a device that has not opened the page for a week. Then enter a new code. This does not apply to the app on the home screen.

### Ports, logins and `tailscale serve`

- On the same computer, open `http://localhost:7433`. It needs a code as well.
- **Another port:** if Tailscale already serves something else on port 443, that stays as it is, and you choose another port for your phone, as in `choreographer web --tailscale --tailscale-port 8443`. It is then part of the address, and remembered. `--tailscale-port 443` goes back. `--port` is something else: the port on this computer, 7433 unless you change it.
- **Another login or name:** `--tailscale-user you@example.com` and `--tailscale-host mac.tail1234.ts.net` win over what Tailscale says. You need the first if your computer has a tag in Tailscale instead of a user. Add a port to the name if it is not 443, as in `mac.tail1234.ts.net:8443`. Login and name are remembered in `~/.local/share/choreographer/web.json`.
- **With two terminals:** without `--tailscale`, `choreographer web` uses the login and the name that it remembers, and you run `tailscale serve 7433` yourself in a second terminal. Then end both together: while `choreographer web` does not run, another program could take its port and imitate the page.
- **If `choreographer web` was killed**, for example with `kill -9`, it cannot end `tailscale serve`, which goes on also when you close the terminal. Then another program could imitate the page, too. End it with `pkill -f '[Tt]ailscale serve.* 7433$'`, with your own port if you chose one with `--port`. Tailscale then removes the setting by itself.

### Open and stopped projects, updates and a lost connection

- **A project that you open on the page stays open**, so new work starts, also while your phone is locked or the TUI is closed. It goes on until you pause the project or end `choreographer web`, which says in its terminal what it has opened. The list alone opens nothing.
- A stopped project stays stopped until you tap "Start", or start it on your computer. For a stopped project, the page only shows the state, without tasks, conversation and files.
- The page changes by itself while it is open, and is up to date again after your phone was asleep.
- **After an update of Choreographer**, end `choreographer web` and start it again. Open pages also move to the new version by themselves as soon as you run `choreographer web` again.
- If the daemon was stopped, the page says so and connects again when it runs.
- What you opened before is there at once when you open the page again, and you can decide as soon as the page is connected. What you see turns gray if that takes longer than about 2 seconds, and at once if the connection is lost, until it is up to date again.

### Color theme of the page

The page has the [color theme](settings.md#color-theme) from the settings, also one of your own, and follows a change while it is open. A theme that you only try with `T` in the TUI does not change it.

## Notifications on your phone

The page can notify you on your phone when something needs you, also while the phone is locked and the page is closed. A tap opens exactly that, such as the question, the review, the idea or its draft. Going back then leads to the Inbox. Problems of a project, and several things at once, open the Inbox. You are not notified about progress or replies of the planner.

To get them, tap the name at the top, turn on **Notifications** below the list of projects, and choose "Allow" when your browser asks. A first test follows at once. "Send a test in 10 seconds" leaves you time to lock the phone. Each device has its own switch.

- **Only projects that you opened on the page** since `choreographer web` was started send notifications. After you start it again, open them once.
- What arrives in a project within 2 seconds becomes one notification.
- There is no notification while you look at the page on that device. On Apple devices there is one, because Safari requires it.
- The switch of each device decides, and not `notifications` in the settings, which is for the terminal. You are also notified while you use the TUI.
- When you open the page, notifications about what is decided already go away.

Your computer has to be awake, and `choreographer web --tailscale` has to run. The push service of your browser passes the notifications on, which is Google's for Chrome and Brave on Android. It cannot read them. It sees the internet address of your computer, when a notification is sent and about how long it is. Your browser probably also tells it the address of the page, with the name of your computer and your tailnet.

`choreographer web --forget-devices` also ends all notifications.

### If no notification arrives on your phone

- **Brave** needs "Use Google services for push messaging", which you find in its settings under "Privacy and security". The name of the place can differ on Android. Close Brave completely afterwards, and open it again.
- **On an iPhone**, it only works in the app on the home screen.
- Look at the settings of your phone: notifications of the browser or the app must be allowed, and "Do not disturb" must be off.
- Open the page once. It repairs a subscription that your browser has changed.
- "The push service accepted the test" only means that your computer has done its part.

## Move between the places

The web app starts with the Inbox, which has everything that waits for you in all your open projects. The five places are Inbox, Plan, Chat, Ideas and Files.

It works like an app: swipe sideways to move between the Inbox and the plan, the chat, the ideas and the files of the project that you opened last, or tap one in the bar at the bottom. Each place has an icon there, and a line above it shows where you are. It follows your finger and stretches on its way to the next icon, unless your phone is set to reduce movement.

### The header: switch to another project, pause or resume

Tap the name at the top to see your projects with their states, and to open another one. The button beside the name pauses, resumes or starts the project. This header is the same at all five places.

Tap the name of the project at the top to switch to another one: you see its state there, and stay at the same place.

### Numbers, sheets and going back

- An orange number at "Inbox" says how much waits in all open projects, and in the list of projects each one says it too: "2 need you". Both pulse a few times when something new arrives. A number turns gray if it may be old, because the connection is lost or takes longer than about 2 seconds.
- Pull a sheet down to close it, or go back with the gesture of your phone, which closes the sheet first, then leads from the board or the graph to the list, and then to the Inbox.

## Inbox

**Inbox**, the first place in the bar at the bottom, shows what waits for your decision and the problems of your projects, in the same words as NEEDS YOU in the TUI. Each item says what it is, its project, its task and how long it has waited.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/inbox-dark.png">
  <img src="phone/inbox-light.png" width="240" alt="The Inbox: the switch between all projects and the current one, and finished work that waits for a review. Above it is the header with the project, its state and the limits">
</picture>

- Tap a question, a new plan, the approach of a worker, finished work or failed work to decide about it, and you are back in the Inbox afterwards. Tap an idea to open its conversation with its question at the end, or its draft to read it and put it into the plan. If the item belongs to another project, the page switches to that project.
- The switch at the top shows all projects or only the current one, and each device remembers your choice.
- The Inbox only knows the projects that you have opened on the page since you started `choreographer web`, and never opens one by itself, because that can start work. If none is open, it says so.

## Plan: the list of tasks

**Plan**, the second place, shows the tasks below their milestones with their states, also in the words of the TUI. **NOW** marks those that an agent works on, with its step. Tap "12 finished" to see the finished ones.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/project-dark.png">
  <img src="phone/project-light.png" width="240" alt="The plan as a list: a card for each milestone with its progress, and in it a row for each task with its state, one of them in orange because it needs a review. Running tasks show their current step">
</picture>

- The list of the plan has a card for each milestone. Its head says how many tasks are done, also with a bar, and stays in view while you scroll through them.
- Each task is a row with its state, and has an orange background if it needs you. "NOW" says which step a worker is at, with a bar that has one part for each step. For tasks that one worker does together, this is at the first of them.
- Finished tasks are folded into one row: tap it to see them.
- What belongs to no task, such as the planner, is above the first milestone while it runs.
- A time such as `12m` after a state says since when the task is in it, in the Inbox how long something has been waiting for you, and at a finished task how long it took.
- Tasks that a proposal would add are already in the plan, dashed and with a plus: tap one to decide about the proposal.

### Details of a task

Tap a task, also a finished one, to open its details. They say when its work started and ended, and how long it took with and without the time that it waited, as in the TUI. The details have tabs, and you change them with a tap or a swipe to the side:

- **Overview** has its summary or why it failed, its description and what it waits for.
- **Work** has the steps and the newest output of its worker.
- **Instructions** has the complete text.

A task that an agent works on opens with Work. If it waits for your decision, the button at the bottom leads there in every tab. The output stays current while you look at it.

### Output of a worker

Work begins with the newest output. Scroll back to read it from the beginning of the last run. A line with a `›` has more to show: tap it to see the whole command with its output, the changed lines of files, all steps or an error, and tap it again to close it. "Show all of it" does the same for a long message. What you opened stays open while new output arrives. If lines are missing in the middle of a long output, the page says how many.

At the right edge, a line says how long its step took, or counts how long it has been running or waiting for its turn. Steps of less than 2 seconds have no time, and the time of an agent's own command includes its wait for a turn.

### List, board and graph

**List**, **Board** and **Graph**, the switch below the name of the project, show the same tasks in three ways. The switch, the button with two bars that pauses the project (a triangle lets it go on) and the bar at the bottom stay where they are. The back gesture of your phone, `esc` or a tap on "Plan" leads from the board or the graph to the list, and "Inbox" to the Inbox at once. When you come back from the planner, you see what you left. Each view stays as you left it. On the board and in the graph with boxes, a sideways swipe never leads to another place: swipe on the name of the project, or tap a place in the bar. In a wide window, the board and the graph fill its width.

### Board

**Board** has all tasks as cards in the columns On hold, Next, Working, Needs you and Done, as in the TUI. It only shows them: you decide in the details of a task, and change the order in the TUI.

- **On a phone**, one column fills the screen. Swipe sideways for the next one, or tap its name in the row at the top, which also has the number of cards in each. It opens with Needs you if something waits there, or else with Working or the next column that has cards.
- **On a wide screen**, all columns are side by side. If they do not fit, they scroll sideways.
- A card has the milestone of its task, the tasks that one worker does together with it, and what its agent does, why it waits or what you have to do. Those in Next have their place in the order. Tap a card for the details. Work that is not in the plan, such as bringing in new commits, has none.
- Done has the 20 newest tasks, and "Show all 212" adds the others.
- When the column of a task changes, its card glides there, or fades if you see only one of the two places.

### Graph

**Graph** shows which task waits for which. It starts at a task that needs you, or else at one that is being worked on, and has the open tasks only: "Show 12 finished" adds the others. There are two ways to show it, and the button next to that switches between them. A phone begins with rows and a wide screen with boxes, until you use the button: then your device remembers your choice.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/graph-dark.png">
  <img src="phone/graph-light.png" width="240" alt="The graph as rows: one task in each, with an icon and its state, and lines at the left that lead to the tasks that wait for it">
</picture>

**Rows** are like the history in a git client: one task per row, each below everything it needs. The lines at the left lead from each task down to those that wait for it. Scroll up and down, also with the arrow keys. In a large plan, the longest lines are left out if there is no room for them: a ring instead of a dot says so, and you see them when you tap the task.

**Boxes** flow from left to right, as in the graph of the TUI:

- **With a finger**, move the graph. Two fingers zoom, and a double tap zooms in.
- **With a mouse**, drag it. The wheel zooms at the pointer, and moves it sideways with shift.
- **With the keyboard**, the arrow keys move it, `+` and `-` zoom, and `0` shows everything. The tab key goes from task to task, `enter` selects one, and `esc` ends the selection and then leads back to the list.
- The three buttons at the right zoom in, zoom out and show everything.

Zooming in to the boxes shows more of the title and then the state, not larger letters. Small boxes have the number and the beginning of the title, and the smallest only the color of their state, with the number if there is room. Large boxes also have the name of the task's milestone, in small letters at the bottom.

### Connections of a task in the graph

In rows and in boxes, tap a task to see what it is connected to. What it needs is violet, and what waits for it yellow, or similar colors in other themes. The lines and outlines of the next level are thinner and fainter: what the needed tasks need themselves, and what waits for the waiting ones. Everything else steps back.

- At the bottom are then the whole title of the task, its milestone, its state and how many tasks these are, such as "Needs 2 +4 more" and "3 wait for it": tap them for its details. They count what the graph shows, so finished tasks only after "Show 12 finished", and a connection that already follows from others has no line of its own.
- In the rows of a large plan, a line of the second level can be missing if there is no room, but its tasks still have their color.
- A tap beside the tasks ends the selection, and in the rows also a second tap on the task.
- The selection stays when you switch between rows and boxes. The graph follows the plan while you look at it, and the selected task stays in its place.

### Icons of tasks

The number of a task is a small label before its title. Each task has an icon, and the words next to it say the same:

- **Wrench**: an agent works on it. **Magnifier**: an agent reviews it. **Two lines that join**: it is being merged.
- **Question mark**, **signpost** and **eye**: it needs your answer, shows you its approach, or needs your review.
- **Pause**: it is on hold or paused. The whole row is quieter, and says why.
- **Arrow**: it comes after other tasks, which are named with their numbers. Tap a number with a border to go to that task.
- **Hourglass**: it waits for its turn. **Lines of text**: it needs instructions.
- **Tick**, **cross** and **dash**: done, failed and cancelled.

The items in the Inbox have the same icons. Those of a new plan, the planner, an idea and its draft are a map, a speech bubble, a light bulb and a sheet of paper, and a problem of the project has an exclamation mark.

## Usage and limits

With a Claude subscription, the button at the top right, such as `5h 61% · 7d 63%`, shows what is left of its limits for five hours and seven days. Without them, it says "Usage". Tap it to see when they reset and how old the last report is. If a limit is reached, the waiting tasks and the planner say until when, in the time of your computer. **Try now** is only in the TUI.

### Graphs of the usage

Below the limits are graphs of what this project used today, in the last 7 days or in all time, in the time zone of your phone. The numbers are the same as in the TUI:

- **Over time**: new context and output. Tap a column for its exact numbers, or slide a finger to the next ones. A `?` means that something was used, but nobody knows how much.
- **By kind**: the shares of work, conflicts, failed checks, requested changes, planning, architect, reviews and other. Kinds that used nothing are left out.
- **Highest usage**: tasks or milestones. Tap a task to open it.

"Dollars" shows list prices, which are not your bill with a subscription. The map, a chart with cached tokens, the single runs of a task and what fills the context of an agent are only in the TUI.

## Answer a question

For a question, choose an option and add a comment if you like, or write your own answer. If several questions belong together, answer all of them and send them at once. What you have not sent stays when the browser loads the page again, until you close its tab. You can also dismiss a question of the planner.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/question-dark.png">
  <img src="phone/question-light.png" width="240" alt="A question of a worker about passwords, with its answers to choose from and the recommendations">
</picture>

## Accept or reject a new plan

For a new plan, you see who proposes it and why, and then each task and milestone that is added, changed or removed. Instructions are closed at first: tap them to read them. For a changed text, you can also open the one until now. "Accept" needs one tap. "Reject" asks for a comment for the planner, which may stay empty. If the plan changes while you read, the page shows the new state, and you can accept it after "Read it again".

## Approve an approach

For an approach, answer its questions, if it has any, and tap "Approve". Or tap "Comment" and say what has to be different: the answers that you have chosen are sent, too. You cannot approve while you have an unsent comment. If the worker hands in a newer version while you read, the page says so, and you decide when to go to it.

## Review finished work

For finished work, you see its summary, the checks and then the changes, file by file. Tap the name of a file to open or close it, and a failed check to read its output. Long files are closed at first. Code has colors, as in the TUI. The background says which lines were added or removed, and is stronger behind the words that changed.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/review-dark.png">
  <img src="phone/review-light.png" width="240" alt="Finished work to review, with its summary, its checks, two images, the first changed file and the buttons Reject, Request changes and Approve">
</picture>

### New since your review

If you have decided about an earlier version of the work, two buttons above the changes choose what you see: **All changes**, or **New since your review**, which is only what the worker has changed since then. What others merged in between is left out. If the merged work changed the same places, the page names these files: there you also see how the work was fitted to it, with the conflict markers of Git. The buttons are not there if there is nothing to compare, such as at your first review.

### Comment on lines and files

Tap a line of the changes to comment on it, or the sign beside the name of an open file to comment on the whole file. "Add" keeps the comment, and shows it below its line. Tap it to change or remove it. A closed file says how many comments it has. A long press on a line still selects its code. With a keyboard, the tab key goes to the lines of a file, the arrow keys move between them, and `enter` comments.

### Approve, request changes or reject

- **Approve** merges the whole work, whichever changes you look at. If a check has failed, the page asks once more.
- **Request changes** sends all your comments to the worker at once, and asks for one about the work as a whole, which may stay empty if there are others. You cannot approve while you have an unsent comment.
- **Reject** cancels the work and puts its tasks on hold until you release them in the TUI. The reason may stay empty.

### A new version while you read

If there is a new version of the work while you read, the page says so, and you decide when to go to it. Your comments on lines do not move to the new version, because the lines can be different there. They are listed above the changes with their old places, and are sent with the others unless you remove them. Comments on lines that only the other button shows are listed there, too.

## Failed work

For failed work, you see why it failed and the last output of its worker, whose lines open in the same way. "Show earlier entries" leads back to the beginning. **Try again** lets the worker go on, without another question. **Cancel the work** asks once more, and keeps the branch of the work.

## Connected agents

### Recommendations of connected agents

Agents that you have connected can recommend an answer. At a question and above an approach, `☆` marks this, with the name of the agent and its reason. What the worker or the planner recommends has a `★`. A recommendation decides nothing and changes nothing that you have chosen or written.

Above the summary of finished work, `☆` marks what your connected agents recommend about this version, and below that you see what they asked for if they sent the work back before. Nothing is decided by a recommendation. While it is scrolled away, "☆ recommendation at the top" above the buttons leads back to it. One that arrives while you read does not move the text, and keeps your comments.

### Decisions of connected agents

Connected agents that you have allowed to decide do so without you. The conversation with the planner and the details of a task then say who it was, such as "Answered by Codex, a connected agent" or "Approved by Codex, a connected agent", also after the work is merged.

- While there are decisions that you have not read, **Plan** has a button such as "3 new decisions". It opens the list of all decisions, the newest first, each with its question and answer, or what was decided about an approach or finished work, and the reason. Tap a task to open it.
- "Mark as read" is for one decision, and "Mark all as read" for all that you have seen: one that has just arrived stays new, and waits behind "Show 1 newer". What you have read is the same in the TUI.
- If nothing is new, "Decisions of connected agents" at the end of the list of tasks opens the list of all decisions.
- You can only confirm the permissions of these agents in the TUI.

## Chat with the planner

**Chat**, the third place in the bar at the bottom, is the conversation with the planner. You see its newest 200 messages, what the planner does now, and its text while it writes. A soft light moves through its name and its icon while it works, also while you are elsewhere. Reports about tasks are one line each, and "Answer" below a question opens it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="phone/planner-dark.png">
  <img src="phone/planner-light.png" width="240" alt="The conversation with the planner: reports about merged tasks, a message of the user about receipts, the answer with a small table, and the field to write in">
</picture>

### Write a message

Write to the planner in the field at the bottom. Enter makes a new line. The button with the arrow, which appears when you write, sends, and so does Ctrl+Enter, or Cmd+Enter on a Mac. Code in `backticks` and between lines with three backticks gets a background while you write, in all text fields.

- Below your message you see how far it has come: "Sending", "Sent", and "Read" when the planner has started a turn with it. If it was not sent, or nobody knows whether it has arrived, the page says so and sends nothing again by itself: "Write again" puts the text back into the field.
- What you have not sent stays when the browser loads the page again.
- In a paused project, the planner answers when the project goes on.

### Ask the architect

When the planner asks the [architect](settings.md#the-architect), its question has the title `Planner asks the architect`, and the whole answer comes from `Architect`, in its own color. Until then, the end of the conversation says `The architect is thinking` and for how long, or `Waiting for the architect` if the project is paused or has a problem. **Stop** in that line asks first, and the planner then goes on without the advice. In the conversation about an idea, it is the same, and the list says `asks architect`.

To ask the architect yourself, begin a message with `@architect`, to the planner, about an idea or as the first message of a new one. As soon as the field begins with it, it has the title `Ask the architect` and the color of the architect, so you always see who gets the message. The question has the title `You ask the architect`, and the answer comes from `Architect`. The planner or the agent of the idea stays quiet meanwhile, and gets everything that you and the architect said with your next message to it. Without an architect in the [settings](settings.md#the-architect), or while it still has a question of the conversation, the page says so above the field and sends nothing.

### Start fresh: a new session of the planner

The button with the young plant at the top, **Start fresh**, lets the planner go on in a new session, like `N` in the TUI. First you see how large the session is, and whether this is worth it yet. The planner finishes its turn, writes short notes and goes on with them. The button is not there while a fresh start waits or runs, without a session, and in a paused or stopped project.

## Images

### Send images

You can send images with a message, or without a text:

- The button with the picture in the field adds them. On a phone, it offers **Photos**, where you can choose several, and **Camera**. On a computer, it opens the file dialog, and you can also paste an image or drop it onto the conversation.
- They appear above the text until you send the message, up to 10, each with a cross to remove it. Tap one to see it on the whole screen, also without a connection. Closing it leads back to your text. They stay with the text when the browser loads the page again.
- The page makes large images smaller before it uploads them: to 2576 pixels on the longest side. JPEG and formats such as HEIC, if your browser can open them, are always converted, which also removes the place where a photo was taken. A PNG or WebP that is small enough and below 2 MB, and every GIF, stays as it is, with everything that is stored in it.
- If an image cannot be uploaded, the message was not sent. "Write again" brings back the text and the images.

### Look at images

The conversation shows all images, also those that you sent from the terminal. Tap one to see it on the whole screen, where two fingers, a double tap, the wheel, or `+`, `-` and `0` zoom.

- If there are more images beside it, such as in the same message or in the same review, a line such as "3 of 9" says where you are: swipe to the left or right, or use the arrow keys or the buttons at both sides on a computer. While an image is zoomed in, a finger only moves it.
- However many you have seen, the back gesture, `esc` or the cross closes the image at once.
- The button with the arrow beside the cross saves the image on your device.
- If an image could not be loaded, its place has its name: tap it to try again.

### Images that agents opened

Images that the planner opened, such as screenshots, are small previews between the messages, and those of a worker are in its output below the line of the call, and in its review above the changes, the newest first. They open in the same way, and images opened by Codex are missing. If one is not kept any more, its place says so.

## Ideas

**Ideas**, the fourth place, with the light bulb, lists the ideas of the project with their states, in the order and the words of the TUI. An orange number at its icon says how many wait for you, because their agent answered, asks, has a draft for you or failed. Each device remembers which answers you have seen on it.

- Tap an idea to read its conversation and to write to its agent, with text and images as for the planner.
- **New idea** begins one with your first message. If nobody knows whether that has arrived, the page looks for the idea in the list and opens it, and never starts it twice by itself.
- What you have not sent is kept for each idea, and the list marks it with `✎`.
- An open question of an idea has the button **Answer** in its conversation, which opens the same sheet as for a question of the planner, and you can also answer with a message.

### Questions, decisions and the draft of an idea

The row below the title of an idea says how many **Questions** and **Decisions** it has, and how many tasks are in its **Draft** or **In the plan**. A tap opens all of them, wherever you are in the conversation.

- Each decision has `(you)`, `(agent)` or the connected agent that made it.
- In the draft, `1` is a task of the draft and `#12` one of the plan, which a tap opens. `(new)`, `(changed)` and `(removed)` say what is different since you last wrote or answered on this device.
- **Let the agent decide**, **Put into the plan** and **Close this idea** ask first, and do the same as in the TUI. If the draft changes while you read it, nothing is planned until you have read the new one.
- You cannot write to an idea that is closed or in the plan, but **Open again** lets it go on.

## Files of the project

**Files**, the last place, shows the files of the project as they are on `choreographer/integration`, so with all merged work, but without what you have not committed. Before the first merged work, it is empty.

- **Tree or columns:** the switch at the top changes between a tree and columns, and what is open stays open. While a file fills the screen, its name is at the top instead. Each device remembers your choice. Until then, a phone starts with the tree and a wide screen with the columns.
- A tap opens a folder or a file, and folders that contain nothing but one folder share a row with it.
- In columns, a wide screen shows the folders side by side and the open file beside them. If there is too little room, scroll sideways with a mouse or trackpad. A phone shows one folder at a time, and the arrow beside its name leads to the folder above. A finger that moves sideways always changes the place.
- On a keyboard, the arrow keys move through the tree or in and between the columns, and Enter opens.

### Find files

"Find files" at the top finds files in all folders by a part of their path, while you type. Several words can be in any order, and upper and lower case do not matter. Files with a match in their name come first. Going back from a file leads to the results again, and the cross or Escape clears the search. On a keyboard, Enter opens the first result, and the arrow keys choose another. The text inside of files is not searched.

### Read a file

A file has line numbers and colors, and you can copy from it without the numbers.

- The arrow beside its name, the back gesture or a tap on "Files" lead back to the folders. If a message or a review has led to the file, the arrow and the back gesture lead back there.
- The file and the open folders stay while you are at another place, and change by themselves when work is merged.
- Texts above 1 MB, images above 10 MB and files that are neither are only named, with their size. Symbolic links and submodules say where they lead.
- You can only read the files, not change them.

### Markdown and pictures in files

Markdown is formatted, and **Source** above it shows its text. A link to another file of the project opens it, and one to a heading of the same file scrolls there. Images of the project are shown in it. Those from the internet are never loaded: you see their description or their address. HTML stays text.

PNG, JPEG, GIF and WebP files are shown with their size, and an SVG shows its source first, with **Picture** above it. Tap an image to see it on the whole screen, where you can zoom as in the conversation.

### Links to files in messages and reviews

In the conversations with the planner and about ideas, and in reviews, the path of a file is a link that opens it, such as `src/orders.rs`. `src/orders.rs:12` or `src/orders.rs:12-20` opens it at these lines and marks them, for Markdown in its source. A name alone, such as `orders.rs`, is a link if only one file has it. What is not on `choreographer/integration` stays text.

In a review, the sign of a sheet beside the name of a changed file opens it, too. You then see only merged work, without the changes under review. The review stays as you left it, with your comments, until you go back.

### Ask the planner about a file or a line

**Ask the planner**, beside the name of a file (on a phone, the button with the speech bubble), puts its path at the end of your message to the planner and takes you there, so that you can write your question.

- For a single line, tap it in the source and then **Ask the planner about line 12**: this puts a text such as `src/orders.rs:12` into the message. A second tap, or a tap elsewhere, takes the mark away. On a keyboard, the arrow keys move between the lines and Enter chooses one.
- What you have already written stays, and nothing is sent by itself. Going back leads to the file again, at the same place.
- In formatted Markdown and for images, you can only choose the whole file.
