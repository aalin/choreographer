//! Tells the user through the terminal that something waits for them, also when they look at
//! something else. This decides what to write. Only `lib.rs` writes it.
//!
//! What each terminal understands is in `docs/quirks.md`.

use crate::app::{App, Kind};
use crate::mouse::Target;
use std::path::Path;
use std::time::{Duration, Instant};

/// What starts to wait within this time becomes one notification.
const TOGETHER: Duration = Duration::from_secs(2);
/// How many characters of a title are shown.
const LENGTH: usize = 80;

/// How a terminal is told. No other program is needed, so this also works over SSH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Terminal {
    /// Keeps a status, which marks the tab until it is cleared.
    Rex,
    Kitty,
    /// Drops what it does not know, unless the user lets it through.
    Tmux,
    Other,
}

impl Terminal {
    fn detect(variable: impl Fn(&str) -> Option<String>) -> Self {
        let term = variable("TERM").unwrap_or_default();
        let program = variable("TERM_PROGRAM").unwrap_or_default();
        // A terminal can inherit the variables of the one that it was started from. The first
        // ones here are always set by the terminal itself.
        if term == "xterm-kitty" {
            Self::Kitty
        } else if program == "rex" || term == "xterm-rex" {
            Self::Rex
        } else if variable("TMUX").is_some() || term.starts_with("tmux") {
            Self::Tmux
        } else {
            Self::Other
        }
    }

    /// The text must not contain control characters.
    fn notification(self, text: &str) -> String {
        match self {
            Self::Rex => {
                let message = base64(text.as_bytes());
                format!("\x1b]7501;state=blocked:app=choreographer:msg={message}\x1b\\")
            }
            // A kitty that has the focus shows nothing, even if it has not reported the focus.
            Self::Kitty => format!("\x1b]99;o=unfocused;{text}\x1b\\"),
            // The bell marks the window of tmux, also when the notification is not let through.
            Self::Tmux => format!("\x1bPtmux;\x1b\x1b]9;{text}\x1b\x1b\\\x1b\\\x07"),
            Self::Other => format!("\x1b]9;{text}\x1b\\"),
        }
    }
}

const CLEAR_STATUS: &str = "\x1b]7501;state=clear\x1b\\";
const SAVE_TITLE: &str = "\x1b[22;2t";
const RESTORE_TITLE: &str = "\x1b[23;2t";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// The same work can wait first for an answer and later for a review.
    Decision(Kind, Target),
    Problem,
    Mistake,
    Commands,
}

/// Something that waits for the user.
#[derive(Debug)]
struct Waiting {
    subject: Subject,
    text: String,
}

fn waiting(app: &App) -> Vec<Waiting> {
    let decisions = app.decisions().into_iter().map(|decision| {
        let kind = match decision.kind {
            Kind::Proposal => "New plan",
            Kind::Question if has_approach(app, &decision.target) => "Approach",
            Kind::Question => "Question",
            Kind::PlannerQuestion => "Planner asks",
            Kind::Review => "Review",
            Kind::Failure => "Failed",
        };
        Waiting {
            subject: Subject::Decision(decision.kind, decision.target),
            text: format!("{kind}: {}", printable(&decision.title)),
        }
    });
    let mut all: Vec<_> = decisions.collect();
    if let Some(problem) = app.project.as_ref().and_then(|p| p.problem.as_ref()) {
        all.push(Waiting {
            subject: Subject::Problem,
            text: format!("Problem: {}", printable(problem)),
        });
    }
    if let Some(mistake) = app.project.as_ref().and_then(|p| p.mistakes.first()) {
        all.push(Waiting {
            subject: Subject::Mistake,
            text: format!("Settings: {}", printable(mistake)),
        });
    }
    if !app.untrusted().is_empty() {
        all.push(Waiting {
            subject: Subject::Commands,
            text: "Commands: choreographer.toml needs your consent".into(),
        });
    }
    all
}

/// Whether the work waits with an approach, and not with a question.
fn has_approach(app: &App, target: &Target) -> bool {
    let mut works = app.assignments.iter();
    works.any(|work| *target == Target::Decide(work.id) && work.waiting_approach().is_some())
}

/// Titles come from agents. They must neither control the terminal nor fill the screen.
fn printable(text: &str) -> String {
    // These change the direction of the text around them.
    let turns = |c: char| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let is_removed = |c: char| c.is_control() || turns(c);
    let text = text.replace(is_removed, " ");
    let words: Vec<_> = text.split_whitespace().collect();
    let text = words.join(" ");
    match text.char_indices().nth(LENGTH) {
        None => text,
        Some(_) => text.chars().take(LENGTH - 1).chain(['\u{2026}']).collect(),
    }
}

/// One text for everything in the list, which must not be empty.
fn summary(items: &[&Waiting]) -> String {
    match items {
        [only] => only.text.clone(),
        _ => format!("{} things need you", items.len()),
    }
}

pub struct Notifier {
    terminal: Terminal,
    enabled: bool,
    project: String,
    /// Whether the user looks at the TUI. Some terminals never report it.
    is_focused: Option<bool>,
    known: Vec<Subject>,
    /// What the next notification is about, and when it is shown.
    unsaid: Vec<Subject>,
    due: Option<Instant>,
    /// The terminal shows a status that has to be cleared.
    has_status: bool,
    title: String,
}

impl Notifier {
    pub fn new(path: &Path, enabled: bool, variable: impl Fn(&str) -> Option<String>) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        Self {
            terminal: Terminal::detect(variable),
            enabled,
            project: printable(&name.to_string_lossy()),
            is_focused: None,
            known: Vec::new(),
            unsaid: Vec::new(),
            due: None,
            has_status: false,
            title: String::new(),
        }
    }

    /// What the terminal gets before anything else.
    pub fn start(&self) -> &'static str {
        SAVE_TITLE
    }

    /// What the terminal gets at the end. One that cannot restore its title keeps the project's
    /// name, without a number that would soon be wrong.
    pub fn end(&self) -> String {
        let is_used = self.enabled || self.has_status;
        let clear = if is_used && self.terminal == Terminal::Rex {
            CLEAR_STATUS
        } else {
            ""
        };
        format!("{}{RESTORE_TITLE}{clear}", title(&self.project))
    }

    /// The terminal has got [`Self::end`] and starts again.
    pub fn restart(&mut self) {
        self.title.clear();
        self.has_status = false;
    }

    /// The user can turn notifications on and off at any time. What waits already is not news.
    pub fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.unsaid.clear();
            self.due = None;
        }
    }

    /// The user begins or stops to look at the TUI.
    pub fn focus(&mut self, is_focused: bool) {
        self.is_focused = Some(is_focused);
        if is_focused {
            self.unsaid.clear();
            self.due = None;
        }
    }

    /// The daemon has sent everything, at the start or after a new connection. Nothing in it is
    /// news.
    pub fn opened(&mut self, app: &App) {
        self.known = subjects(app);
    }

    /// How long nothing has to be written, if nothing happens.
    pub fn idle(&self, now: Instant) -> Option<Duration> {
        self.due.map(|due| due.saturating_duration_since(now))
    }

    /// What to write now. Call it after every change and when the time of [`Self::idle`] is over.
    pub fn update(&mut self, app: &App, now: Instant) -> String {
        let waiting = waiting(app);
        let before = std::mem::replace(&mut self.known, subjects_of(&waiting));
        if self.enabled && self.is_focused != Some(true) {
            let new = self.known.iter().filter(|now| !before.contains(now));
            self.unsaid.extend(new);
        }
        if !self.unsaid.is_empty() && self.due.is_none() {
            self.due = Some(now + TOGETHER);
        }

        let mut output = String::new();
        let count = waiting.len();
        let text = match count {
            0 => self.project.clone(),
            _ => format!("({count}) {}", self.project),
        };
        if text != self.title {
            output += &title(&text);
            self.title = text;
        }
        if self.due.is_some_and(|due| due <= now) {
            self.due = None;
            let unsaid = std::mem::take(&mut self.unsaid);
            // Some of it may be over already.
            let items = waiting.iter().filter(|w| unsaid.contains(&w.subject));
            let items: Vec<_> = items.collect();
            if !items.is_empty() {
                output += &self.notify(&summary(&items));
            }
        } else if self.has_status && (before != self.known || !self.enabled) {
            if waiting.is_empty() || !self.enabled {
                output += CLEAR_STATUS;
                self.has_status = false;
            } else if self.is_focused == Some(true) {
                // The text would soon be wrong. While the user looks, this does not notify.
                let items: Vec<_> = waiting.iter().collect();
                output += &self.terminal.notification(&summary(&items));
            }
        }
        output
    }

    fn notify(&mut self, text: &str) -> String {
        let notification = self.terminal.notification(text);
        if self.terminal != Terminal::Rex {
            return notification;
        }
        // Otherwise the status would only change its text.
        let clear = if self.has_status { CLEAR_STATUS } else { "" };
        self.has_status = true;
        format!("{clear}{notification}")
    }
}

/// Everything that waits for the user.
pub fn subjects(app: &App) -> Vec<Subject> {
    subjects_of(&waiting(app))
}

fn subjects_of(waiting: &[Waiting]) -> Vec<Subject> {
    waiting.iter().map(|waiting| waiting.subject).collect()
}

fn title(text: &str) -> String {
    format!("\x1b]2;{text}\x1b\\")
}

pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let byte = |index| u32::from(chunk.get(index).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for digit in 0..4 {
            if digit > chunk.len() {
                text.push('=');
            } else {
                let value = bits >> (18 - 6 * digit) & 63;
                text.push(char::from(DIGITS[value as usize]));
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{STILL, assignment, event, opened, project, respond, working};
    use choreographer_core::assignment::AssignmentState::{
        Done, Failed, InReview, NeedsInput, Running,
    };
    use choreographer_core::assignment::{Assignment, AssignmentState, Question, Respondent};
    use choreographer_core::graph::{Author, Graph, Proposal, ProposalId};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::{Event, Opened, Plan, Reply};
    use choreographer_core::question::{Part, QuestionId};

    /// A TUI in a terminal, with a clock that only the test moves.
    struct Tui {
        app: App,
        notifier: Notifier,
        now: Instant,
    }

    impl Tui {
        fn new(app: App, enabled: bool, variables: &[(&str, &str)]) -> Self {
            let mut notifier = Notifier::new(Path::new("/work/demo"), enabled, |name| {
                let mut variables = variables.iter();
                let found = variables.find(|(known, _)| *known == name);
                found.map(|(_, value)| (*value).to_owned())
            });
            let now = Instant::now();
            notifier.opened(&app);
            notifier.update(&app, now);
            Self { app, notifier, now }
        }

        fn update(&mut self) -> String {
            self.notifier.update(&self.app, self.now)
        }

        /// What is written until nothing is left to do, without the title.
        fn settle(&mut self) -> String {
            let mut output = self.update();
            while let Some(idle) = self.notifier.idle(self.now) {
                self.now += idle;
                output += &self.update();
            }
            without_titles(&output)
        }

        fn change(&mut self, assignment: Assignment) {
            event(&mut self.app, Event::AssignmentChanged { assignment });
        }

        fn set(&mut self, id: i64, state: AssignmentState) -> String {
            self.change(assignment(id, state));
            self.settle()
        }
    }

    fn without_titles(output: &str) -> String {
        let mut rest = output;
        let mut result = String::new();
        while let Some((before, after)) = rest.split_once("\x1b]2;") {
            result += before;
            rest = after.split_once("\x1b\\").unwrap().1;
        }
        result + rest
    }

    fn quiet() -> Tui {
        Tui::new(working(vec![assignment(1, Running)]), true, &[])
    }

    fn osc9(text: &str) -> String {
        format!("\x1b]9;{text}\x1b\\")
    }

    #[test]
    fn everything_that_starts_to_wait_notifies_once() {
        let mut tui = quiet();
        assert_eq!(tui.set(1, NeedsInput), osc9("Question: Task 1"));
        assert_eq!(tui.set(1, Running), "");
        assert_eq!(tui.set(1, InReview), osc9("Review: Task 1"));
        assert_eq!(tui.set(1, Failed), osc9("Failed: Task 1"));
        // It fails again after another try.
        assert_eq!(tui.set(1, Running), "");
        assert_eq!(tui.set(1, Failed), osc9("Failed: Task 1"));
        assert_eq!(tui.set(1, Done), "");

        let mut plan = Plan::default();
        plan.proposals.push(Proposal {
            id: ProposalId(1),
            author: Author::Planner,
            reason: "Two milestones\nMore about them".into(),
            edits: Vec::new(),
            revision: 0,
            result: Ok(Graph::default()),
        });
        event(&mut tui.app, Event::PlanChanged { plan });
        assert_eq!(tui.settle(), osc9("New plan: Two milestones"));

        let mut project = project(ProjectState::Active);
        project.problem = Some("disk full\nmore".into());
        let changed = |project: &_| Event::ProjectChanged {
            project: Clone::clone(project),
        };
        event(&mut tui.app, changed(&project));
        assert_eq!(tui.settle(), osc9("Problem: disk full more"));
        project.untrusted = vec!["check: make".into()];
        event(&mut tui.app, changed(&project));
        let consent = "Commands: choreographer.toml needs your consent";
        assert_eq!(tui.settle(), osc9(consent));
    }

    #[test]
    fn notifications_can_be_turned_off_and_on_while_something_waits() {
        let mut tui = Tui::new(working(vec![]), true, &[("TERM_PROGRAM", "rex")]);
        assert!(tui.set(1, InReview).contains("state=blocked"));
        tui.notifier.enable(false);
        assert_eq!(tui.settle(), CLEAR_STATUS);
        assert_eq!(tui.set(2, InReview), "");
        tui.notifier.enable(true);
        assert_eq!(tui.settle(), "", "this is not news");
        assert!(tui.set(3, InReview).contains("state=blocked"));
    }

    #[test]
    fn a_change_of_what_waits_already_does_not_notify() {
        let mut tui = quiet();
        tui.set(1, InReview);
        let mut changed = assignment(1, InReview);
        changed.title = "Another title".into();
        changed.summary = Some("New".into());
        tui.change(changed);
        assert_eq!(tui.settle(), "");

        let mut project = project(ProjectState::Active);
        for (problem, notifies) in [("4 GB are free", true), ("3 GB are free", false)] {
            project.problem = Some(problem.into());
            let project = project.clone();
            event(&mut tui.app, Event::ProjectChanged { project });
            assert_eq!(!tui.settle().is_empty(), notifies, "{problem}");
        }
    }

    #[test]
    fn a_question_notifies_when_the_planner_leaves_it_to_the_user() {
        let mut tui = quiet();
        let mut asking = assignment(1, NeedsInput);
        let mut question = Question {
            waits_for: Respondent::Planner,
            ..Question::new(QuestionId(1), vec![Part::new("Which one?", &[])])
        };
        asking.question = Some(question.clone());
        tui.change(asking.clone());
        assert_eq!(tui.settle(), "");
        question.waits_for = Respondent::User;
        asking.question = Some(question);
        tui.change(asking);
        assert_eq!(tui.settle(), osc9("Question: Task 1"));
    }

    #[test]
    fn several_at_once_become_one() {
        let mut tui = quiet();
        tui.change(assignment(1, InReview));
        assert_eq!(without_titles(&tui.update()), "");
        tui.now += TOGETHER / 2;
        tui.change(assignment(2, Failed));
        tui.change(assignment(3, NeedsInput));
        tui.change(assignment(4, NeedsInput));
        assert_eq!(without_titles(&tui.update()), "");
        // One of them is over before anything is shown.
        tui.change(assignment(4, Running));
        assert_eq!(tui.settle(), osc9("3 things need you"));
        // And nothing is shown if all are.
        tui.change(assignment(5, Failed));
        tui.update();
        tui.change(assignment(5, Running));
        assert_eq!(tui.settle(), "");
    }

    #[test]
    fn nothing_is_shown_while_the_user_looks() {
        let mut tui = quiet();
        tui.notifier.focus(true);
        assert_eq!(tui.set(1, InReview), "");
        tui.notifier.focus(false);
        assert_eq!(tui.settle(), "", "the user has seen it");
        assert_eq!(tui.set(2, InReview), osc9("Review: Task 2"));
        // The user comes back just before it would be shown.
        tui.change(assignment(3, InReview));
        tui.update();
        tui.notifier.focus(true);
        assert_eq!(tui.settle(), "");
    }

    fn open(app: &mut App, assignments: Vec<Assignment>) {
        let opened = Opened {
            project: project(ProjectState::Active),
            assignments,
            history: Vec::new(),
            plan: Plan::default(),
            chat: Vec::new(),
            planner_read: None,
            questions: Vec::new(),
            planner_activity: None,
            planner_now: None,
            planner_text: String::new(),
            limits: Default::default(),
            settings: STILL,
        };
        respond(app, 1, Reply::Opened(Box::new(opened)));
    }

    #[test]
    fn what_waits_at_a_connection_is_no_news() {
        let app = App::new("/work/demo".into());
        let mut tui = Tui::new(app, true, &[]);
        assert_eq!(tui.settle(), "");
        open(&mut tui.app, vec![assignment(1, InReview)]);
        tui.notifier.opened(&tui.app);
        assert!(tui.update().contains("(1) demo"));
        assert_eq!(tui.settle(), "");

        tui.app.update(Message::Disconnected);
        assert_eq!(tui.settle(), "");
        tui.app.update(Message::Connected);
        let waiting = vec![assignment(1, InReview), assignment(2, Failed)];
        open(&mut tui.app, waiting);
        tui.notifier.opened(&tui.app);
        assert_eq!(tui.settle(), "");
        assert_eq!(tui.set(3, Failed), osc9("Failed: Task 3"));
    }

    #[test]
    fn the_setting_only_keeps_the_title() {
        for terminal in ["rex", "ghostty"] {
            let app = working(vec![assignment(1, Running)]);
            let mut tui = Tui::new(app, false, &[("TERM_PROGRAM", terminal)]);
            tui.change(assignment(1, InReview));
            assert_eq!(tui.update(), "\x1b]2;(1) demo\x1b\\");
            assert_eq!(tui.settle(), "");
            assert!(!tui.notifier.end().contains("7501"));
        }
    }

    #[test]
    fn titles_cannot_control_the_terminal() {
        let evil = "a\x1b]0;x\x07b\x1b\\c\u{9c}d\u{9d}e\r\nf\tg\u{202e}h\x7f";
        assert_eq!(printable(evil), "a ]0;x b \\c d e f g h");
        let long = printable(&"\u{e4}".repeat(500));
        assert_eq!(long.chars().count(), LENGTH);
        assert!(long.ends_with('\u{2026}'));
        assert_eq!(printable(&"x".repeat(LENGTH)), "x".repeat(LENGTH));

        let mut tui = quiet();
        let mut work = assignment(1, InReview);
        work.title = evil.into();
        tui.change(work);
        assert_eq!(tui.settle(), osc9("Review: a ]0;x b \\c d e f g h"));

        let notifier = Notifier::new(Path::new("/work/a\x07\x1b]b"), true, |_| None);
        assert_eq!(notifier.project, "a ]b");
    }

    #[test]
    fn each_terminal_gets_what_it_understands() {
        let kitty = "\x1b]99;o=unfocused;Review: Task 1\x1b\\";
        let rex = "\x1b]7501;state=blocked:app=choreographer:msg=UmV2aWV3OiBUYXNrIDE=\x1b\\";
        let tmux = "\x1bPtmux;\x1b\x1b]9;Review: Task 1\x1b\x1b\\\x1b\\\x07";
        let other = "\x1b]9;Review: Task 1\x1b\\";
        for (variables, expected) in [
            (vec![("TERM", "xterm-kitty"), ("TMUX", "x")], kitty),
            (
                vec![("TERM", "xterm-256color"), ("TERM_PROGRAM", "rex")],
                rex,
            ),
            (vec![("TERM", "xterm-rex")], rex),
            // Inside Rex.
            (
                vec![("TMUX", "x"), ("TERM_PROGRAM", "tmux"), ("REX_BLOCK", "b")],
                tmux,
            ),
            (
                vec![("TERM", "xterm-ghostty"), ("TERM_PROGRAM", "ghostty")],
                other,
            ),
            (vec![], other),
        ] {
            let app = working(vec![assignment(1, Running)]);
            let mut tui = Tui::new(app, true, &variables);
            assert_eq!(tui.set(1, InReview), expected, "{variables:?}");
        }
    }

    #[test]
    fn the_status_in_rex_ends_when_nothing_waits() {
        let app = working(vec![assignment(1, Running)]);
        let mut tui = Tui::new(app, true, &[("TERM_PROGRAM", "rex")]);
        let status = |text: &str| Terminal::Rex.notification(text);
        assert_eq!(tui.set(1, InReview), status("Review: Task 1"));
        let again = format!("{CLEAR_STATUS}{}", status("Review: Task 2"));
        assert_eq!(tui.set(2, InReview), again);
        assert_eq!(
            tui.set(3, InReview),
            again.replace(&base64(b"Review: Task 2"), &base64(b"Review: Task 3"),)
        );
        // Somebody else decided. That is no news.
        assert_eq!(tui.set(3, Done), "");
        tui.notifier.focus(true);
        assert_eq!(tui.set(2, Done), status("Review: Task 1"));
        assert_eq!(tui.set(1, Done), CLEAR_STATUS);
        assert_eq!(tui.set(4, Running), "");
        assert!(tui.notifier.end().ends_with(CLEAR_STATUS));
    }

    #[test]
    fn base64_is_padded() {
        for (text, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("\u{ff}\u{fe}", "w7/Dvg=="),
        ] {
            assert_eq!(base64(text.as_bytes()), expected);
        }
    }

    #[test]
    fn the_title_counts_what_waits_and_is_restored() {
        let mut app = opened(ProjectState::Active, &["check: make"]);
        let notifier = Notifier::new(Path::new("/work/demo"), true, |_| None);
        let mut tui = Tui::new(App::new("/work/demo".into()), true, &[]);
        tui.notifier = notifier;
        assert_eq!(tui.notifier.start(), "\x1b[22;2t");
        assert_eq!(tui.update(), "\x1b]2;demo\x1b\\");
        std::mem::swap(&mut tui.app, &mut app);
        tui.notifier.opened(&tui.app);
        assert_eq!(tui.update(), "\x1b]2;(1) demo\x1b\\");
        assert_eq!(tui.update(), "", "it has not changed");
        tui.change(assignment(1, Failed));
        assert_eq!(tui.update(), "\x1b]2;(2) demo\x1b\\");
        assert_eq!(tui.notifier.end(), "\x1b]2;demo\x1b\\\x1b[23;2t");
    }
}
