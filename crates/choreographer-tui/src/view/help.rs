//! How to use this: everything that there is to know, and the steps to start with.

pub mod current;

use super::state::{Colored, State};
use super::{
    MORE, draw_background, draw_keys, draw_rows, draw_scrollbar, draw_usage, from_top, sentence,
    style, wrap,
};
use crate::app::App;
use crate::app::scrollbars::Scrolled;
use crate::mouse::Area;
use crate::theme;
use choreographer_core::assignment::Pause;
use choreographer_core::graph::{Author, TaskId};
use choreographer_core::protocol::Speaker;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

const STEPS: [&str; 5] = [
    "Press m and tell the planner what you want to build.",
    "The planner proposes tasks. Press o to read the proposal and to decide.",
    "Workers do the tasks by themselves, each in its own copy of the project.",
    "Press o when something needs you: a question, an approach, a draft, or work to review.",
    "Press P to see what is merged, and to bring it into your main branch.",
];

/// Shown before the keys, because it explains what is always visible.
const SCREEN: (&str, &[(&str, &str)]) = (
    "The top of the screen",
    &[
        (
            "NEEDS YOU",
            "every decision that waits for you. Click one, or press o for the first",
        ),
        (
            "NOW",
            "what every agent does at this moment. Click one to see its task",
        ),
        (
            "3/6 Write tests",
            "a worker is at step 3 of 6. It lists the steps itself, and they take different times",
        ),
        (
            "1 worker free",
            "why no other work starts, although tasks are left",
        ),
        (
            "Promote 5 tasks",
            "merged work that your main branch does not have yet. Click it, or press P",
        ),
        (
            "No AGENTS.md",
            "agents have no description of the project. The planner can propose a task that writes one",
        ),
        (
            "+2 more",
            "click to see the others. The list of tasks has them, too",
        ),
    ],
);

const DECISIONS: (&str, &[(&str, &str)]) = (
    "What needs you: the colored place at the top of the details",
    &[
        (
            "\u{25b8}\u{25c6} Review: ...",
            "the open item of NEEDS YOU. The details start with the same title and color. Below it is \
             what to do, and a button for each answer",
        ),
        (
            "green",
            "the most likely answer. A dark red one throws something away",
        ),
        (
            "a",
            "accept a proposal, answer a question, approve an approach, or approve and merge",
        ),
        (
            "r",
            "request changes with all your comments, comment on an approach, or try failed work again",
        ),
        (
            "x",
            "reject a proposal, or finished work, whose task is then on hold until you release it with \
             H. Or dismiss a question of the planner without an answer",
        ),
        (
            "c",
            "cancel work that asks, shows its approach or has failed. In a review, c comments on the line",
        ),
        (
            "y, n",
            "answer a question that replaces the buttons, or that is in the middle of the screen. \
             esc and all other keys mean no",
        ),
        (
            "o",
            "after a decision, go to the next one. The message goes away when you do something else",
        ),
    ],
);

const ANSWERS: (&str, &[(&str, &str)]) = (
    "The list of answers to a question",
    &[
        (
            "\u{2191} \u{2193}, 1-9",
            "move to an answer, or choose it by its number. A click chooses, too. Nothing is sent \
             before you press enter",
        ),
        (
            "space",
            "switch an answer on or off, if you can choose several",
        ),
        (
            "enter",
            "send your answer. With several questions, go to the next one, and send all of them at \
             the end",
        ),
        (
            "\u{2190} \u{2192}",
            "go back to an earlier question, or on to the next one",
        ),
        ("c", "add a comment to your answer"),
        ("page up/down", "scroll a long question"),
        (
            "\u{2605}",
            "what the worker or the planner recommends, and why",
        ),
        (
            "\u{2606}",
            "what a connected agent recommends, and why. It is no answer: you decide",
        ),
        ("esc", "leave the list. What you have chosen stays"),
    ],
);

const USAGE: (&str, &[(&str, &str)]) = (
    "Usage",
    &[
        (
            "$1.20",
            "what the agents report, not what you pay by subscription",
        ),
        (
            "$1.20+",
            "at least this, because some runs reported nothing",
        ),
    ],
);

const LIMITS: (&str, &[(&str, &str)]) = (
    "Limits of your subscription",
    &[
        ("5h: 61% left", "what is left of the limit for five hours"),
        ("7d: 63% left", "the same for seven days"),
        (
            "was reset",
            "the limit is new, and no agent has reported it yet",
        ),
        (
            "2 h ago",
            "the last report from Claude. Your other programs use the same limits, so less can be \
             left by now",
        ),
    ],
);

/// All states of a task or other work, with what they mean.
fn states() -> Vec<(State, &'static str)> {
    let task = TaskId;
    vec![
        (State::NeedsAnswer, "an agent asked you something"),
        (
            State::NeedsApproval,
            "the worker says what it will do, and waits for you",
        ),
        (State::NeedsReview, "finished, and you decide about it"),
        (State::Failed, "it goes on when you press r, or ends with c"),
        (State::Working, "a worker is on it"),
        (
            State::PreparesApproach,
            "the worker reads, and then shows you what it will do",
        ),
        (
            State::ResolvesConflicts,
            "other merged work changed the same places, so its worker adapts it",
        ),
        (
            State::FixesChecksAfterMerge,
            "a check fails together with other merged work",
        ),
        (
            State::FixesCheck,
            "a check fails on the finished work itself",
        ),
        (
            State::AsksPlanner,
            "the planner looks at a question first, but you can answer too",
        ),
        (
            State::ArchitectDecides,
            "you left a question to the architect. J takes it back, and you can answer, too",
        ),
        (State::AgentReviews, "another agent reads the changes"),
        (
            State::Merging,
            "it becomes part of choreographer/integration",
        ),
        (
            State::OnHold("later".into()),
            "it starts only after somebody releases it with H",
        ),
        (
            State::WorkPaused(Box::new(Pause {
                by: Author::User,
                reason: None,
                since: None,
            })),
            "the worker goes on only after you press H",
        ),
        (State::WorkPausing, "the worker stops in a moment"),
        (
            State::BehindHold(vec![task(2)]),
            "it cannot start before that one is released and done",
        ),
        (
            State::Blocked(vec![task(2), task(3)]),
            "it needs their results",
        ),
        (State::HeldBack(task(4)), "both would change the same files"),
        (
            State::NeedsInstructions,
            "the planner writes them shortly before the task starts",
        ),
        (
            State::PlannerPrepares,
            "the planner writes the instructions now",
        ),
        (State::WaitsForWorker, "it starts when a worker is free"),
        (
            State::WaitsForReviewer,
            "an agent reviews it when one is free",
        ),
        (
            State::WaitsForMerge,
            "approved. Work is merged one after the other",
        ),
        (State::Paused, "nothing new starts until you press p"),
        (
            State::CannotStart,
            "a problem or commands of the project need you first",
        ),
        (
            State::LimitReached("Claude limit reached, continues at 00:20".into()),
            "it goes on by itself then. R tries it now",
        ),
        (State::Done, "merged, or finished without changes"),
        (State::Cancelled, "you or the planner stopped it"),
    ]
}

const KEYS: [(&str, &[(&str, &str)]); 14] = [
    (
        "Everywhere",
        &[
            (
                "?",
                "show the keys that work where you are now. ? again shows this help, and esc closes \
                 either one",
            ),
            ("o", "go to what needs a decision"),
            ("b", "show all tasks as a board, or go back to the panes"),
            (
                "u",
                "show what tokens were used for, or go back to the panes",
            ),
            ("i", "discuss ideas, or go back to the panes"),
            (
                "/",
                "find a task by its number, words of its title or description, or a state such as \
                 running, next, on hold, paused, review, failed or merged. Below the tasks are all other \
                 texts with these words: the conversation, instructions, questions, reviews, \
                 summaries and the log. \u{2191} \u{2193} and the wheel move, enter or a click \
                 goes there, and esc closes it",
            ),
            (
                "P",
                "list the merged work that is not in your main branch yet. P again promotes it, \
                 after a question. Nothing is pushed. `choreographer promote` does the same in a \
                 shell",
            ),
            (
                "A, D",
                "while the top says that there is no AGENTS.md: A asks the planner to propose a task \
                 that writes one, and D never shows this again for the project",
            ),
            (
                "L",
                "go to the next link that is visible in the pane with the focus: an address, a \
                 task such as #85, an image, or a button that copies code. enter opens it, and esc \
                 leaves",
            ),
            (
                "I",
                "open the next image that is visible in the pane with the focus, in your default \
                 program. Agents open some while they work: the output, the conversation and the \
                 review show them, and a click opens one, too",
            ),
            ("m", "write to the planner"),
            ("n", "add a task yourself, without the planner"),
            (
                "H",
                "put the selected task on hold, or release it. If its work has begun, pause it, \
                 or let it go on. It asks for a reason, which may stay empty. A pause of more \
                 than about an hour costs more tokens",
            ),
            (
                "w",
                "write to the worker of the selected task. A running worker stops what it is doing, \
                 reads the message and goes on. If its work waits, is paused or has failed, it \
                 reads the message when it goes on. The output and the review show all messages",
            ),
            (
                "M",
                "choose the model for a task that has not started, if your settings offer several",
            ),
            (
                "F",
                "choose whether the worker of a task that has not started shows its approach first. \
                 The instructions of the task say what applies and why",
            ),
            (
                "U",
                "dissolve the group of the selected task. One worker does all tasks of a group \
                 together; without it, each starts on its own",
            ),
            (
                "T",
                "choose the colors of the screen. It shows each theme while you move through the \
                 list. enter or a click uses one until you quit, and esc goes back. With a, one \
                 light and one dark theme follow the background of the terminal. y copies the \
                 line that keeps the choice, for config.toml or choreographer.toml. Your own \
                 themes are in themes.toml, next to config.toml",
            ),
            (
                "E",
                "see what connected agents, your own Claude Code or Codex sessions, may do in this \
                 project. choreographer.toml can only ask for a permission. It counts after you \
                 confirm it with enter and y, and until you revoke it with enter. It counts for \
                 every connected agent of the project. tab switches to what these agents have \
                 decided and why, where r marks one as read and a all of them",
            ),
            (
                "p",
                "pause or resume the project. While it is paused, running work is finished, nothing new \
                 starts, and the planner and the agents of ideas answer no new messages. A line at \
                 the top says so, and its button resumes, too",
            ),
            (
                "q",
                "leave: running work finishes in the background. It asks first if text is unsent",
            ),
            (
                "R",
                "while a usage limit is reached and work waits for it: try now, because the limit can \
                 be lifted earlier. If it is still reached, the work waits again",
            ),
            (
                "S",
                "stop all work at once and leave. The work is kept, and goes on when you open the \
                 project again",
            ),
            (
                "r",
                "while the screen says that the directory cannot be opened: try again, after you did \
                 in another terminal what it says. If the daemon was stopped, start it again",
            ),
            (
                "t",
                "allow the commands of the project, after you have seen all of them. The button \
                 does the same, but asks once more",
            ),
        ],
    ),
    (
        "Text boxes",
        &[
            ("enter", "send"),
            (
                "ctrl+j",
                "new line. shift+enter and alt+enter do the same, if the terminal reports them",
            ),
            (
                "ctrl+g",
                "write the text in your own editor, from VISUAL or EDITOR in your shell. Save and \
                 close it, and the text is in the box. Only enter sends it",
            ),
            (
                "esc",
                "leave the box and keep the text. A click on something else does the same",
            ),
            (
                "\u{270e} unsent",
                "the key that opened the box, or a click, continues the text",
            ),
            ("ctrl+u", "empty the box, which also discards the draft"),
            ("ctrl+z, ctrl+y", "undo and redo. ctrl+shift+z is redo, too"),
            (
                "arrows",
                "move. With alt or ctrl by word, and with shift they select",
            ),
            (
                "home, end",
                "start and end of the line. With ctrl, of the text",
            ),
            ("ctrl+w", "remove a word"),
            (
                "drag a file",
                "add an image to a message, as PNG, JPEG, GIF or WebP, up to 10 MB each and 10 for a \
                 message",
            ),
            (
                "ctrl+v",
                "add the image from the clipboard. Text is pasted with the key of the terminal",
            ),
            (
                "[image 1: \u{2026} \u{2717}]",
                "an image of the message. A click removes it, and so does backspace at the start \
                 of the text, the last one first",
            ),
            ("page up/down", "scroll the text beside the box"),
            ("mouse", "click to set the cursor, drag to select"),
        ],
    ),
    (
        "Ideas: discuss something before it becomes tasks",
        &[
            (
                "/plan",
                "at the start of a message to the planner, begins an idea with the rest of the \
                 text. It has an agent and a conversation of its own, and changes nothing in the plan",
            ),
            ("\u{2191} \u{2193}", "choose an idea"),
            (
                "enter, m",
                "write to it. In a small window, enter first opens its conversation",
            ),
            ("n", "begin a new idea"),
            (
                "x, r",
                "close the idea without tasks, after a question, and open it again",
            ),
            (
                "a, tab, X",
                "answer its open question with the same list as for the planner, go to the next \
                 question, or dismiss one without an answer",
            ),
            (
                "J",
                "let the architect decide the open question, or take it back. It works as for a \
                 proposal",
            ),
            (
                "d",
                "let the agent decide the rest, after a question: it decides what is open and drafts \
                 the tasks. Nothing is in the plan yet",
            ),
            (
                "\u{2713} ... (you)",
                "a decision, and who made it: you or the agent. [ and ] scroll the questions, the \
                 decisions and the draft",
            ),
            (
                "A",
                "put the draft of the idea into the plan, after a question. In a draft, 1 is one of \
                 its own tasks and #12 one of the plan. (new), (changed) and (removed) say what is \
                 different since you wrote last",
            ),
            (
                "K",
                "stop the architect while it is asked, after a question",
            ),
            (
                "@architect",
                "begins a message to the architect, and the agent waits. It also works in the first \
                 message of a new idea",
            ),
            (
                "L, enter",
                "select one of the tasks that came from the idea, and open it",
            ),
            (
                "v",
                "in a small window, switch between the conversation and the questions, decisions \
                 and draft",
            ),
            (
                "page up/down",
                "scroll the conversation. G goes to its newest messages",
            ),
            (
                "ideas: 1 waits",
                "at the bottom of the screen: the agent of an idea answered, asks something, has \
                 a draft for you or failed",
            ),
            (
                "esc, i",
                "go back. A text that you have not sent stays with its idea",
            ),
        ],
    ),
    (
        "Board: every task as a card in the column of its stage",
        &[
            (
                "On hold",
                "does not start until it is released with H. Below are the tasks that wait for it",
            ),
            (
                "Next",
                "all coming tasks in the order in which they will probably start, and what each \
                 one waits for. Work that was interrupted comes first",
            ),
            (
                "1st, 2nd",
                "the place of a task in this order. The number after it is that of the task",
            ),
            ("Working", "agents work on it, review it or merge it"),
            (
                "Needs you",
                "a question, an approach, a review or a failure",
            ),
            ("Done", "the highest number is at the top"),
            (
                "arrows",
                "move between cards and columns. h j k l do the same",
            ),
            (
                "enter",
                "show the card in the panes, where you can decide about it",
            ),
            (
                "drag a card",
                "in Next or On hold, change when its task starts. A line shows where it will be, \
                 and below the board is why it cannot go further. esc cancels",
            ),
            (
                "shift+\u{2191} \u{2193}",
                "the same with the selected card, by one place",
            ),
            ("g", "close the board and show the graph"),
            ("1 2 3", "close the board and go to that pane"),
            ("b, esc", "close the board"),
        ],
    ),
    (
        "What tokens and dollars were used for",
        &[
            (
                "new context",
                "what the agents read for the first time. Together with the output, it decides \
                 about the bars and the order",
            ),
            ("output", "what the agents wrote, including their thoughts"),
            (
                "cached",
                "what they read again, which costs much less but is much more. c adds it to the \
                 charts",
            ),
            (
                "steps",
                "how often the agent called its model. It reads everything again each time, so \
                 many steps mean many cached tokens. Codex does not report them",
            ),
            (
                "\u{2265}",
                "at least this, because some runs were cut off, go on or reported nothing",
            ),
            ("arrows", "move in the list or in the map"),
            ("d, w, a", "today, the last 7 days, or everything"),
            (
                "$",
                "switch between tokens and dollars. These are list prices reported by Claude, and \
                 with a subscription not your bill. The cost of Codex is unknown",
            ),
            ("s", "switch between tasks and milestones"),
            (
                "g",
                "switch between the list and the map, in which each task is as large as its share",
            ),
            (
                "[ or ]",
                "choose a column of the chart to see its exact numbers. In the list, \u{2190} \
                 \u{2192} do the same. A click does, too",
            ),
            (
                "enter",
                "show the tasks of a milestone, the runs of a task or of the planner, and from \
                 there the task itself. A click does the same",
            ),
            (
                "f",
                "in the runs of a task or of the planner: show what fills the context of the \
                 agent, and the largest files and results in it",
            ),
            (
                "[ or ]",
                "there: the session before, or the next one. A session goes on over several runs",
            ),
            (
                "~",
                "estimated from the length of the text. The size of the whole context is measured, \
                 but Codex does not report it",
            ),
            ("esc", "back, and at last close the view"),
            ("u", "close the view"),
        ],
    ),
    (
        "Panes",
        &[
            ("1 2 3, tab", "focus the tasks, the details or the planner"),
            (
                "\u{2191} \u{2193}",
                "select a task, or scroll the other panes",
            ),
            (
                "\u{25b8} 12 finished",
                "the finished tasks of a milestone. A click shows and hides them",
            ),
            (
                "enter, space",
                "in the tasks, open the selected one. On a line of finished tasks, both keys show \
                 and hide them",
            ),
            ("page up/down", "scroll the details, or the conversation"),
            ("< >", "hide or show the tasks, or the conversation"),
            (
                "Z",
                "switch the focus mode on or off: the pane with the focus keeps its colors, and the \
                 others are dimmed, the one under the mouse less. It needs 24-bit colors and lasts \
                 until you quit. `focus_mode = true` in config.toml turns it on at the start",
            ),
            (
                "+ -",
                "make the pane with the focus wider or narrower. The middle takes from both sides. \
                 In the picture of the graph, they zoom",
            ),
            (
                "=",
                "back to the normal widths. Widths and hidden panes are kept for the next start",
            ),
        ],
    ),
    (
        "The conversation with the planner",
        &[
            ("enter", "write to the planner, like m"),
            (
                "\u{258e}",
                "a message. Yours are on the right. The planner, the architect and connected \
                 agents are on the left. The name and the time are above the first of several in a row",
            ),
            (
                "@architect",
                "begins a message that the architect answers instead of the planner, if \
                 config.toml or choreographer.toml has [roles.architect]. The planner stays quiet until you write to it, \
                 and then gets everything that you and the architect said",
            ),
            ("\u{25cb} Sending", "your message is on its way"),
            (
                "\u{2713} Sent",
                "it is stored, and the planner reads it next",
            ),
            ("\u{2713}\u{2713} Read", "the planner works with it"),
            (
                "\u{2717} Not sent",
                "it did not arrive. m, or a click, opens the text again",
            ),
            (
                "\u{2713} \u{2717} ? \u{2013} \u{b7}",
                "something happened: merged, failed, it needs you, cancelled, or something else. \
                 Click the number of a task to open it",
            ),
            (
                "G",
                "go to the first new message, or to the end. The button below the messages does \
                 the same, and is there while you read further up",
            ),
            (
                "K",
                "while the architect is asked: stop it, after a question. Its answer is lost, and \
                 if the planner asked, it goes on without the advice. In an idea, it does the same",
            ),
            (
                "N",
                "start fresh, after a question: the planner writes short notes and goes on with \
                 them, which costs less than a long session. Good before a long break. The \
                 conversation stays visible",
            ),
        ],
    ),
    (
        "Details: the selected task, in the middle",
        &[
            (
                "v",
                "next view: output, changes so far, progress, approach, instructions, review, graph",
            ),
            (
                "e",
                "in the output, open all long results and diffs, or close them",
            ),
            ("g", "graph of the open tasks, or back to the details"),
            (
                "d",
                "in the graph, show the finished tasks, too, or hide them",
            ),
            (
                "s",
                "in the graph, switch between the picture and the text, if the terminal can show \
                 pictures",
            ),
            (
                "f",
                "in the graph, give it the whole window, or bring back the panes. esc does that, too",
            ),
            (
                "+ - =",
                "in the picture of the graph, zoom in, zoom out, or show everything again. The \
                 wheel zooms to the pointer, dragging moves the picture, and shift with the wheel \
                 moves it sideways",
            ),
            ("arrows", "in the graph, select a task"),
            (
                "enter",
                "answer the question, or review finished work. In the graph, show the task",
            ),
            (
                "[ or ]",
                "move through the tasks under Needs, Waits for and Needed by. enter opens the \
                 selected one, and esc leaves the list",
            ),
            (
                "backspace",
                "back to the task from which you opened this one, also over several steps",
            ),
            (
                "Images",
                "what a task shows its worker and reviewers. While you see the instructions of a \
                 task, a dragged file or ctrl+v adds an image. A click opens one, and so do [ or ] \
                 and enter. Its \u{2717}, or x after [ or ], removes it, after a question. Without a selected \
                 image, x rejects finished work",
            ),
            ("c", "cancel the work as long as it is not finished"),
            (
                "x",
                "reject finished work, from every view. With a selected image, remove that image",
            ),
            (
                "long title",
                "in a low pane, the instructions start with the whole title",
            ),
            ("esc", "back, and at last to the activity of the project"),
        ],
    ),
    (
        "Proposal to change the plan",
        &[
            ("a, x", "accept or reject it"),
            (
                "J",
                "let the architect decide, if there is one. It works at once, and also for a question. \
                 J again takes it back. If the architect leaves it to you, its advice is above the \
                 answers",
            ),
            ("esc", "put it aside. o shows it again"),
        ],
    ),
    (
        "Approach: what a worker will do, before it changes anything",
        &[
            (
                "a",
                "approve it, and the worker starts. If it has questions, you answer them first in a \
                 list, whose last step approves",
            ),
            (
                "r",
                "comment on it. The worker gets the comment with the answers that you have chosen so \
                 far, and writes a new version. You cannot approve while a comment is unsent",
            ),
            (
                "page up/down",
                "scroll it, also below the list of its questions",
            ),
            ("c", "cancel the work"),
        ],
    ),
    (
        "Changes so far: everything that unfinished work has changed",
        &[
            (
                "\u{2191} \u{2193}, [ or ]",
                "move by line or by file, like in a review. You can comment when it is finished",
            ),
            ("f", "list the changed files, to jump to one"),
            (
                "\u{258c}",
                "new since you last looked. It goes away when you leave the view and come back",
            ),
        ],
    ),
    (
        "Review of finished work",
        &[
            (
                "z",
                "show the tasks and the conversation beside the review, or give it the whole width \
                 again. It has the whole width when you open it, and the panes come back when you \
                 leave it",
            ),
            (
                "\u{2191} \u{2193}",
                "move by line, when the details have the focus. page up/down moves faster",
            ),
            (
                "\u{2190} \u{2192}",
                "previous or next file, when the details have the focus",
            ),
            ("[ or ]", "the same, from every pane"),
            (
                "f",
                "list the changed files, with the functions and types that were added (+), \
                 changed (~) or removed (-) in Rust, Ruby, Python, JavaScript and TypeScript. \
                 enter or a click jumps there, and esc goes back",
            ),
            (
                "Images",
                "what the workers and reviewers of this work opened, such as screenshots, the \
                 newest first. e shows all of them, or only the first row again, and I opens one",
            ),
            (
                "\u{2606}",
                "what a connected agent recommends, at the top of the review. It is no decision: \
                 you decide",
            ),
            ("c", "comment on the line"),
            (
                "r",
                "send your comments and request changes, from every view",
            ),
            (
                "a",
                "approve and merge. This is not possible while there are comments",
            ),
            (
                "x",
                "reject the work, from every view. You can say why. Its branch is kept, comments are \
                 not sent, and the task is on hold until you release it with H",
            ),
            (
                "esc",
                "leave. Comments are only kept if you do something else",
            ),
        ],
    ),
    (
        "Copy text",
        &[
            (
                "Copy",
                "the button above a block of code copies all of it, exactly as it was written",
            ),
            (
                "C",
                "copy the newest code of the conversation. For other code, go to its button with L",
            ),
            (
                "drag",
                "select text in the conversation, the details or a review. It is copied when you \
                 release the button. Go beyond the edge of the pane to scroll",
            ),
            (
                "double click",
                "copy a word, a path or an option. A third click copies the whole line",
            ),
            ("esc, click", "remove the selection"),
            (
                "ctrl+c",
                "copy what is selected in a text box. Without a selection, it leaves",
            ),
            (
                "nothing arrives",
                "the terminal must allow programs to write to the clipboard, see the README. \
                 Otherwise select with the terminal, see below",
            ),
        ],
    ),
    (
        "Mouse",
        &[
            (
                "move",
                "what a click would press is a little brighter, and the pointer changes its shape \
                 if the terminal can do that",
            ),
            (
                "click",
                "panes, tasks, cards, lines of a review, boxes of the graph, and every button. \u{25b8} marks what \
                 is open",
            ),
            (
                "click again",
                "open what is selected. In a review, wait a moment, because a double click selects \
                 a word",
            ),
            (
                "click + 34 lines",
                "in the output, open this result. A click on its title or on show less closes it",
            ),
            (
                "click a row \u{2192}",
                "in the details, open a task that this one needs or that needs it. The button \
                 Back to leads back, until you select another task elsewhere",
            ),
            (
                "click a link",
                "open it in the browser. If its text is not the address, you see the address first \
                 and are asked",
            ),
            (
                "with the terminal",
                "its own key and click open a link, too. You may have to hold shift as well",
            ),
            (
                "wheel",
                "scroll what is under the mouse, or move in a list, also while you write",
            ),
            (
                "drag \u{2590}",
                "scroll with the bar at the right edge. A click on the bar beside the handle moves \
                 it there. At the end, the conversation and the output follow new lines again",
            ),
            (
                "\u{2191} \u{2193}",
                "at the left edge of a review, a long line goes on there. The arrows, page \
                 up/down and the wheel show the rest. Shift and the wheel stay in this line",
            ),
            (
                "drag",
                "move the graph. Shift and the wheel move it sideways",
            ),
            (
                "drag \u{2503}",
                "move the border between two panes. A double click brings back the normal width",
            ),
            (
                "\u{2039} \u{203a}",
                "in the title of a pane, hide it. At the edge of the screen, show it again",
            ),
            (
                "with the terminal",
                "hold shift, or option or fn in some terminals, to select whole lines of the screen",
            ),
        ],
    ),
];

pub fn draw_help(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inner = draw_background(frame, area, true);
    let title = Rect::new(area.x + 1, area.y, area.width, area.height.min(1));
    frame.render_widget(
        Line::from(style::focused_title("Help")),
        title.intersection(area),
    );
    app.hits.borrow_mut().add_area(area, Area::Help);
    let width = inner.width as usize;
    let mut lines: Vec<Line<'_>> = vec![style::section("How it works")];
    for (index, step) in STEPS.iter().enumerate() {
        let text = wrap(&format!("{} {step}", index + 1), width.saturating_sub(2));
        lines.extend(text.into_iter().map(|line| Line::from(format!("  {line}"))));
    }
    let mut add = |heading: &str, keys: &[(&str, &str)]| {
        lines.push(Line::default());
        lines.push(style::section(heading));
        let longest = keys.iter().map(|(key, _)| key.chars().count()).max();
        let column = longest.unwrap_or_default().max(12) + 2;
        // A narrow screen needs its columns for the text.
        let column = if width < 80 { 14 } else { column };
        for (key, text) in keys {
            let mut name = key.to_string();
            if name.chars().count() >= column {
                lines.push(format!("  {name}").fg(theme::KEY).into());
                name.clear();
            }
            let mut key = format!("  {name:<column$}");
            let text = wrap(text, width.saturating_sub(key.chars().count()));
            for line in text {
                let empty = " ".repeat(key.chars().count());
                let key = std::mem::replace(&mut key, empty);
                lines.push(Line::from(vec![key.fg(theme::KEY), line.into()]));
            }
        }
    };
    add(SCREEN.0, SCREEN.1);
    add(DECISIONS.0, DECISIONS.1);
    add(ANSWERS.0, ANSWERS.1);
    // An amount would look like a bill to somebody with a subscription.
    let numbers = if app.limits.are_known() {
        LIMITS
    } else {
        USAGE
    };
    add(numbers.0, numbers.1);
    for (heading, keys) in KEYS {
        add(heading, keys);
    }
    lines.push(Line::default());
    lines.push(style::section("States of a task"));
    let symbols = "? \u{25c6} \u{2717} need you, \u{25cf} goes on by itself, \u{25cb} waits, \
                   \u{25a0} is on hold or paused";
    let symbols = wrap(symbols, width.saturating_sub(2)).into_iter();
    lines.extend(symbols.map(|line| Line::from(format!("  {line}"))));
    for (state, text) in states() {
        const COLUMN: usize = 32;
        let name = format!("  {:<COLUMN$}", state.text());
        let room = width.saturating_sub(COLUMN + 2);
        if room >= 20 {
            let mut name = name;
            for line in wrap(text, room) {
                let empty = " ".repeat(COLUMN + 2);
                let name = std::mem::replace(&mut name, empty);
                lines.push(Line::from(vec![name.fg(state.color()), line.into()]));
            }
        } else {
            lines.push(name.trim_end().to_owned().fg(state.color()).into());
            let text = wrap(text, width.saturating_sub(4)).into_iter();
            lines.extend(text.map(|line| Line::from(format!("    {line}"))));
        }
    }
    let first = from_top(lines.len(), &app.help_scroll, inner);
    let (count, visible) = (lines.len(), usize::from(inner.height));
    draw_rows(frame, lines.split_off(first), inner);
    let part = [first, visible, count];
    draw_scrollbar(frame, &app.hits, Scrolled::Help, inner, part);
    let hint = (count > visible).then_some(MORE.0);
    let mut hints = vec![
        ("esc", "close the help"),
        ("T", "themes"),
        ("\u{2191}\u{2193}", "scroll"),
    ];
    hints.extend(hint.map(|_| MORE));
    let room = area.width.saturating_sub(draw_usage(frame, app, area));
    draw_keys(frame, app, area, room, &hints);
}

/// Shows the first steps until there is work, and returns the area that is left.
pub fn draw_start(frame: &mut Frame<'_>, app: &App, area: Rect) -> Rect {
    if !app.assignments.is_empty() {
        return area;
    }
    let has_asked = app.chat.messages.iter().any(|m| m.speaker == Speaker::User);
    let has_plan = !app.plan.graph.tasks.is_empty();
    let step = match () {
        () if has_plan => 2,
        () if has_asked || !app.plan.proposals.is_empty() => 1,
        () => 0,
    };
    let mut lines = vec![style::section("How to start")];
    for (index, text) in STEPS.iter().enumerate() {
        let (mark, color) = match index.cmp(&step) {
            std::cmp::Ordering::Less => ("\u{2713}", Style::new().fg(theme::DONE)),
            std::cmp::Ordering::Equal => ("\u{25b8}", Style::new().bold()),
            std::cmp::Ordering::Greater => (" ", Style::new().fg(theme::SECONDARY)),
        };
        let mut start = format!("{mark} {} ", index + 1);
        let text = wrap(text, (area.width as usize).saturating_sub(4));
        for mut line in sentence::lines(app, &text, color) {
            let start = std::mem::replace(&mut start, "    ".into());
            line.spans.insert(0, Span::styled(start, color));
            lines.push(line);
        }
    }
    lines.push(Line::default());
    let height = lines.len() as u16;
    // The newest activity must stay visible.
    if area.height < height + 2 {
        return area;
    }
    let [top, rest] =
        Layout::vertical([Constraint::Length(height), Constraint::Fill(1)]).areas(area);
    sentence::add_buttons(app, &lines, top);
    draw_rows(frame, lines, top);
    rest
}
