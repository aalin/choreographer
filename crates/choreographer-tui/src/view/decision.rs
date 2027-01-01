//! The one place where the user decides, at the top of the middle pane: what there is to do, and
//! the possible answers as buttons. Confirmations replace the answers. Those that are about
//! nothing in this pane have a box in the middle of the screen.

use super::style::{self, CURRENT, Look};
use super::{cut, handed_over, key, ready, wrap};
use crate::app::choosing::{Asked, Kept};
use crate::app::decision::{After, Decided};
use crate::app::handed_over::Handed;
use crate::app::ideas::Idea;
use crate::app::{App, Confirm, Decision, Kind, View, title_of};
use crate::form::Purpose;
use crate::mouse::Target;
use crate::theme::{self, Color};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Fit};
use choreographer_core::fresh::{NOTHING_TO_DO, PlannerSession};
use choreographer_core::graph::{Edit, HandedOverState, ProposalId};
use choreographer_core::needs;
use choreographer_core::question::Part;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;

/// The bar on the left and the free column on the right.
const EDGES: usize = 3;
/// The free columns in a large button.
const FREE: usize = 2;
/// With less room for the place, its buttons have a single line.
const LARGE: usize = 9;
/// The box for a confirmation is not wider, so that it can be read at a glance.
const BOX: u16 = 76;

/// A possible answer, which is a button.
struct Answer {
    /// The key that does the same.
    key: &'static str,
    text: String,
    look: Look,
    /// What a click does.
    target: Option<Target>,
}

fn answer(key: &'static str, text: impl Into<String>, look: Look) -> Answer {
    let text = text.into();
    let target = self::key(key).map(Target::Key);
    Answer {
        key,
        text,
        look,
        target,
    }
}

/// The last answer about finished work. A click never means a selected image, like the key does.
fn reject() -> Answer {
    Answer {
        target: Some(Target::Reject),
        ..answer("x", "Reject", Look::Drops)
    }
}

/// Everything that the place says.
pub struct Place {
    /// The same words as in NEEDS YOU.
    title: Option<String>,
    /// The color of the item in NEEDS YOU, also while a question has another one.
    title_color: Color,
    color: Color,
    background: Color,
    /// What the user has to do, and the same in a few words for a low pane.
    task: [String; 2],
    /// Says that the architect decides. Its time grows, so it is not a part of what the place is
    /// about.
    status: Option<(String, Style)>,
    /// What the user must not miss, such as a question, or why an answer is not possible.
    notes: Vec<(String, Color)>,
    answers: Vec<Answer>,
    /// The notes ask for a yes or a no.
    is_question: bool,
}

impl Place {
    fn new(color: Color) -> Self {
        Self {
            title: None,
            title_color: color,
            color,
            background: match color {
                theme::FAILED => theme::FAILED_ROW,
                theme::DONE => theme::DONE_ROW,
                theme::ARCHITECT => theme::ARCHITECT_MESSAGE,
                _ => theme::NEEDS_YOU_ROW,
            },
            task: Default::default(),
            status: None,
            notes: Vec::new(),
            answers: Vec::new(),
            is_question: false,
        }
    }

    pub fn has_title(&self) -> bool {
        self.title.is_some()
    }

    fn task(&mut self, text: impl Into<String>, short: impl Into<String>) {
        self.task = [text.into(), short.into()];
    }
}

/// How a decision is called, with the symbol of its state, and its color.
pub fn name(decision: &Decision) -> (String, Color) {
    let kind = decision.kind;
    let color = match kind {
        Kind::Failure => theme::FAILED,
        _ => theme::NEEDS_YOU,
    };
    let text = format!("{} {}: {}", kind.symbol(), kind.words(), decision.title);
    (text, color)
}

/// The title of the place, which looks like the open item in NEEDS YOU.
fn title(decision: &Decision) -> String {
    format!("{CURRENT}{}", name(decision).0)
}

/// The same title for the list in which the user answers, also if the question is over.
pub fn question_title(app: &App, kept: &Kept) -> String {
    let (kind, name, target) = match kept.asked {
        Asked::Worker(id, _) | Asked::Approach(id, _) => {
            let mut works = app.assignments.iter();
            let name = works.find(|work| work.id == id).map(title_of);
            let name = name.unwrap_or_default();
            let kind = match kept.asked {
                Asked::Approach(..) => Kind::Approach,
                _ => Kind::Question,
            };
            (kind, name, Target::Decide(id))
        }
        Asked::Planner(id) => {
            let topics = kept.choice.topics().iter();
            let parts: Vec<_> = topics.map(|one| Part::new(&one.question, &[])).collect();
            let name = needs::title(&parts);
            (Kind::PlannerQuestion, name, Target::Question(id))
        }
        Asked::Idea(id, _) => {
            let idea = app.ideas.chosen().filter(|idea| idea.summary.id == id);
            let name = idea.map(Idea::title).unwrap_or_default();
            (Kind::IdeaQuestion, name, Target::IdeaQuestion(id, None))
        }
    };
    title(&Decision {
        kind,
        title: name,
        target,
        is_open: true,
        since: None,
    })
}

/// What the middle pane shows at its top now, if there is something to decide or to confirm.
pub fn place(app: &App) -> Option<Place> {
    let deciding = app.deciding();
    if let Some(confirm) = app.confirming.as_ref().filter(|_| is_in_pane(app)) {
        let mut place = question(app, confirm);
        // Something else can be open by now.
        let same = deciding.filter(|one| Some(one.target) == target(confirm));
        if let Some(one) = same {
            place.title = Some(title(&one));
            place.title_color = name(&one).1;
        }
        return Some(place);
    }
    if app.writes_beside_details() {
        return deciding.map(|one| writing(app, &one));
    }
    if let Some(after) = &app.after {
        return Some(decided(app, after));
    }
    deciding.map(|one| waiting(app, &one))
}

/// The keys of the buttons for what the middle pane asks now.
pub fn answers(app: &App) -> Vec<&'static str> {
    let place = place(app).filter(|place| !place.is_question);
    let answers = place.into_iter().flat_map(|place| place.answers);
    answers.map(|answer| answer.key).collect()
}

/// What a confirmation is about, if the middle pane can show it.
fn target(confirm: &Confirm) -> Option<Target> {
    match confirm {
        Confirm::Accept(id, _) => Some(Target::Proposal(*id)),
        Confirm::Dismiss(id) => Some(Target::Question(*id)),
        Confirm::Cancel(id)
        | Confirm::Approve(id, _)
        | Confirm::ApproveApproach(id, _)
        | Confirm::LeaveReview(id) => Some(Target::Decide(*id)),
        Confirm::Stop
        | Confirm::Quit
        | Confirm::StartFresh
        | Confirm::StopArchitect(..)
        | Confirm::TakeBack(_)
        | Confirm::Open(_)
        | Confirm::CloseIdea(_)
        | Confirm::DismissInIdea(..)
        | Confirm::DecideRest(_)
        | Confirm::PlanIdea(..)
        | Confirm::RemoveImage(..)
        | Confirm::Trust(_)
        | Confirm::Promote { .. } => None,
    }
}

/// Whether the open confirmation is about the middle pane, and the user sees that pane.
fn is_in_pane(app: &App) -> bool {
    let target = app.confirming.as_ref().and_then(target);
    target.is_some() && app.shows_details() && !app.help.is_open()
}

/// Asks once more. The question replaces the answers.
fn question(app: &App, confirm: &Confirm) -> Place {
    let name = |id: &AssignmentId| cut(&app.name(*id), 40);
    let drops = |text: String, yes: &'static str, no: &'static str| {
        (text, theme::FAILED, (yes, Look::Drops), no)
    };
    let (text, color, (yes, look), no) = match confirm {
        Confirm::Stop if app.has_unsent() => drops(
            "Stop all work, leave, and drop your unsent text?".into(),
            "Yes, stop everything",
            "No",
        ),
        Confirm::Stop => drops(
            "Stop all work in this project and leave?".into(),
            "Yes, stop everything",
            "No",
        ),
        Confirm::Quit => drops(
            "Leave and drop your unsent text?".into(),
            "Yes, leave",
            "No, stay",
        ),
        Confirm::Cancel(id) => drops(
            format!("Cancel the work on {}? Its branch is kept.", name(id)),
            "Yes, cancel it",
            "No, keep it",
        ),
        Confirm::Dismiss(_) => drops(
            "Dismiss this question without an answer? The planner is told.".into(),
            "Yes, dismiss it",
            "No, keep it",
        ),
        Confirm::LeaveReview(_) => drops(
            "Leave the review and drop your comments?".into(),
            "Yes, drop them",
            "No, stay",
        ),
        Confirm::Accept(id, _) => (
            format!("Accept proposal {}? Its tasks can start then.", id.0),
            theme::NEEDS_YOU,
            ("Yes, accept", Look::Likely),
            "No",
        ),
        Confirm::Approve(id, _) => {
            let failed = app.reviews.get(id).map_or(0, |r| r.failed_checks());
            let (although, color, look) = match failed {
                0 => ("", theme::NEEDS_YOU, Look::Likely),
                _ => (" although checks failed", theme::FAILED, Look::Plain),
            };
            (
                format!("Approve and merge {}{although}?", name(id)),
                color,
                ("Yes, approve", look),
                "No",
            )
        }
        Confirm::ApproveApproach(id, _) => (
            format!(
                "Approve the approach for {}? Its worker starts the work then.",
                name(id)
            ),
            theme::NEEDS_YOU,
            ("Yes, approve", Look::Likely),
            "No",
        ),
        Confirm::StartFresh => (
            app.planner_session()
                .map_or(NOTHING_TO_DO.into(), PlannerSession::question),
            theme::NEEDS_YOU,
            ("Yes, start fresh", Look::Likely),
            "No, go on",
        ),
        Confirm::StopArchitect(idea, _) => {
            let who = if idea.is_some() { "agent" } else { "planner" };
            let after = match app.user_asked_architect() {
                true => String::new(),
                false => format!(", and the {who} goes on without the advice"),
            };
            drops(
                format!("Stop the architect? Its answer is lost{after}."),
                "Yes, stop it",
                "No, wait for it",
            )
        }
        Confirm::TakeBack(_) => drops(
            "Take this back? The architect also has something else to decide or to answer here, \
             and that stops, too."
                .into(),
            "Yes, stop all of it",
            "No, wait for it",
        ),
        Confirm::Open(address) => (
            format!("Open this address?\n{}", address.as_str()),
            theme::NEEDS_YOU,
            ("Yes, open it", Look::Likely),
            "No",
        ),
        Confirm::CloseIdea(_) => (
            "Close this idea without tasks? You can open it again.".into(),
            theme::NEEDS_YOU,
            ("Yes, close it", Look::Plain),
            "No, keep it open",
        ),
        Confirm::DismissInIdea(..) => drops(
            "Dismiss this question without an answer? The agent is told.".into(),
            "Yes, dismiss it",
            "No, keep it",
        ),
        Confirm::DecideRest(_) => (
            "Let the agent decide the rest? This ends the discussion: the agent withdraws its \
             questions, decides what is open and drafts the tasks. Nothing is in the plan yet."
                .into(),
            theme::NEEDS_YOU,
            ("Yes, decide the rest", Look::Likely),
            "No, go on",
        ),
        Confirm::PlanIdea(_, draft) => {
            let tasks = draft.iter();
            let tasks = tasks.filter(|edit| matches!(edit, Edit::AddTask { .. }));
            (
                format!(
                    "Put this draft into the plan? This ends the discussion: it adds {} to the \
                     plan and closes questions that are still open. Then the planner prepares the \
                     tasks.",
                    super::draft::tasks(tasks.count())
                ),
                theme::NEEDS_YOU,
                ("Yes, put it into the plan", Look::Likely),
                "No, go on",
            )
        }
        Confirm::RemoveImage(task, image) => {
            let images = app.plan.graph.task(*task).map(|task| &task.images);
            let image = images.into_iter().flatten().find(|i| i.id == *image);
            let name = image.map_or("this image", |image| &image.name);
            drops(
                format!("Remove {} from task {}?", cut(name, 40), task.0),
                "Yes, remove it",
                "No, keep it",
            )
        }
        Confirm::Trust(commands) => (
            match commands.len() {
                1 => "Allow this command of choreographer.toml?".into(),
                count => format!("Allow these {count} commands of choreographer.toml?"),
            },
            theme::NEEDS_YOU,
            ("Yes, allow", Look::Likely),
            "No",
        ),
        Confirm::Promote { main, commits, .. } => (
            format!(
                "Bring {} into {main}? Nothing is pushed.",
                ready::commits(*commits)
            ),
            theme::NEEDS_YOU,
            ("Yes, promote", Look::Likely),
            "No",
        ),
    };
    let mut place = Place::new(color);
    place.is_question = true;
    place.notes.push((text, color));
    place.answers = vec![answer("y", yes, look), answer("n", no, Look::Plain)];
    place
}

/// The user writes in the box below, which gets all keys. So there are no buttons.
fn writing(app: &App, decision: &Decision) -> Place {
    let mut place = Place::new(name(decision).1);
    place.title = Some(title(decision));
    match app.form.as_ref().map(|form| &form.purpose) {
        Some(Purpose::Answer { .. }) => place.task(
            "Write your answer in the box below.",
            "Write your answer below.",
        ),
        Some(Purpose::Changes { .. }) => place.task(
            "Write in the box below what the worker has to change.",
            "Write below what has to change.",
        ),
        Some(Purpose::Approach { .. }) => {
            let has_choice =
                matches!(decision.target, Target::Decide(work) if app.has_choice(work));
            let also = match has_choice {
                true => " The answers that you have chosen are sent, too.",
                false => "",
            };
            place.task(
                format!(
                    "Write in the box below what has to be different. The worker then hands in a \
                     new version.{also}"
                ),
                "Write below what has to be different.",
            );
        }
        Some(Purpose::Pause { .. }) => place.task(
            "Write in the box below why you pause this work. It may stay empty.",
            "Write below why you pause this.",
        ),
        Some(Purpose::RejectWork { .. }) => place.task(
            "Write in the box below why you reject this work. It may stay empty.",
            "Write below why you reject this.",
        ),
        Some(Purpose::Rejection { .. }) => place.task(
            "Write in the box below why you reject this. It may stay empty.",
            "Write below why you reject this.",
        ),
        _ => {}
    }
    place
}

/// What happens now, and what comes next.
fn decided(app: &App, after: &After) -> Place {
    let mut assignments = app.assignments.iter();
    let work = assignments.find(|work| after.target == Target::Decide(work.id));
    let is_over = work.is_some_and(|work| work.state == AssignmentState::Done);
    // An approval ends like this if other work was merged first.
    let is_back = work.is_some_and(|work| {
        matches!(*work.fit, Fit::Misfit(_))
            && matches!(
                work.state,
                AssignmentState::Queued | AssignmentState::Running
            )
    });
    let is_paused = app.is_put_aside(after.target);
    let text = match after.decided {
        Decided::Accepted => "Accepted. The tasks start as soon as they can.",
        Decided::Rejected => "Rejected. The plan stays as it is.",
        Decided::Answered if matches!(after.target, Target::Question(_)) => {
            "Answered. The planner reads it."
        }
        Decided::Answered if is_paused => {
            "Answered. The work is paused, and goes on after you resume it with H."
        }
        Decided::ApproachApproved if is_paused => {
            "Approved. The work is paused, and goes on after you resume it with H."
        }
        Decided::ApproachCommented if is_paused => {
            "Sent. The work is paused, and goes on after you resume it with H."
        }
        Decided::Answered => "Answered. The worker goes on.",
        Decided::ApproachApproved => "Approved. The worker starts the work when it is its turn.",
        Decided::ApproachCommented => "Sent. The worker writes a new version of its approach.",
        Decided::Dismissed => "Dismissed. The planner is told.",
        Decided::Approved if is_over => "Approved. It is done.",
        Decided::Approved if is_back => {
            "It does not fit the merged work any more. Its worker adapts it."
        }
        Decided::Approved => "Approved. It is being merged.",
        Decided::ChangesRequested => "Sent. The worker makes the changes.",
        Decided::Retried => "It is tried again when a worker is free.",
        Decided::Cancelled => "Cancelled. Its branch is kept.",
        Decided::WorkRejected { tasks: 0 } => "Rejected. Its branch is kept.",
        Decided::WorkRejected { tasks: 1 } => {
            "Rejected. The task is on hold until you release it with H."
        }
        Decided::WorkRejected { .. } => {
            "Rejected. Its tasks are on hold until you release each of them with H."
        }
    };
    let mut place = Place::new(theme::DONE);
    place.notes.push((text.into(), theme::DONE));
    match app.next_decision() {
        Some(next) => {
            let text = format!("Next: {}", what(app, &next));
            place.answers.push(answer("o", text, Look::Likely));
        }
        None if app.notice_text().is_empty() => {
            place.task("Nothing else needs you now.", "Nothing else needs you.");
        }
        None => place.task(
            "The project still needs you. See the top of the screen.",
            "See the top of the screen.",
        ),
    }
    place
}

/// What the user has to do, such as "answer task 53".
fn what(app: &App, decision: &Decision) -> String {
    let name = match decision.target {
        Target::Decide(id) => app.name(id),
        _ => String::new(),
    };
    match decision.kind {
        Kind::Proposal => "read a new plan".into(),
        Kind::PlannerQuestion => "answer the planner".into(),
        Kind::IdeaQuestion => "answer a question about an idea".into(),
        Kind::IdeaDraft => "read the draft of an idea".into(),
        Kind::Question => format!("answer {name}"),
        Kind::Approach => format!("read the approach for {name}"),
        Kind::Review => format!("review {name}"),
        Kind::Failure => format!("look at {name}, which failed"),
    }
}

/// Something needs the user, who sees it.
fn waiting(app: &App, decision: &Decision) -> Place {
    let mut place = Place::new(name(decision).1);
    place.title = Some(title(decision));
    match decision.target {
        Target::Decide(_) if app.view() == View::Graph => {
            place.answers = vec![answer("enter", "Open it to decide", Look::Likely)];
        }
        Target::Decide(id) => match decision.kind {
            Kind::Question => about_question(app, id, &mut place),
            Kind::Approach => about_approach(app, id, &mut place),
            Kind::Failure => about_failure(app, id, &mut place),
            _ => about_review(app, id, &mut place),
        },
        Target::Proposal(id) => about_proposal(app, id, &mut place),
        Target::Question(_) => {
            place.task(
                "The planner waits for your answer. Read the question below, then answer it.",
                "Read the question, then answer it.",
            );
            place.answers = vec![
                answer("a", "Answer", Look::Likely),
                answer("x", "Dismiss", Look::Drops),
            ];
        }
        _ => {}
    }
    if app.view() != View::Graph || matches!(decision.target, Target::Proposal(_)) {
        about_architect(app, decision, &mut place);
    }
    if app.is_put_aside(decision.target) && app.view() != View::Graph {
        let text = "This work is paused. The worker goes on only after you resume it with H.";
        place.notes.push((text.into(), theme::WARNING));
    }
    if !app.can_decide() {
        let text = "There is no connection to the daemon, so you cannot decide now.";
        place.status = None;
        place.notes = vec![(text.into(), theme::WARNING)];
        place.answers.clear();
    }
    place
}

/// What the architect does with it, what came of that, and the button for it.
fn about_architect(app: &App, decision: &Decision, place: &mut Place) {
    let what = match (decision.target, decision.kind) {
        (Target::Proposal(id), _) => Handed::Proposal(id),
        (Target::Question(id), _) => Handed::Question(Asked::Planner(id)),
        (Target::Decide(id), Kind::Question) => {
            let mut works = app.assignments.iter();
            let question = works.find(|work| work.id == id);
            let Some(question) = question.and_then(|work| work.question.as_ref()) else {
                return;
            };
            Handed::Question(Asked::Worker(id, question.id))
        }
        _ => return,
    };
    let state = app.handed_over(what);
    place.status = handed_over::status(app, state);
    match state {
        Some(HandedOverState::Deciding { .. }) => {
            let colors = Place::new(theme::ARCHITECT);
            (place.color, place.title_color) = (colors.color, colors.title_color);
            place.background = colors.background;
            place.task(
                "You can wait for it, take it back, or decide yourself.",
                "You can still decide yourself.",
            );
            for answer in &mut place.answers {
                if answer.look == Look::Likely {
                    answer.look = Look::Plain;
                }
            }
        }
        Some(HandedOverState::LeftToUser { advice }) => {
            let advice: Vec<_> = advice.split_whitespace().collect();
            let text = format!("{}: {}", handed_over::ADVICE, advice.join(" "));
            place.notes.push((text, theme::TEXT));
        }
        Some(HandedOverState::Failed { why }) => place.notes.push((why.clone(), theme::WARNING)),
        None => {}
    }
    if let Some(text) = app.architect_button(what) {
        place.answers.push(answer("J", text, Look::Plain));
    }
}

/// The name of work at the start of a sentence.
fn start(app: &App, id: AssignmentId) -> String {
    match app.task_of(id) {
        Some(task) => format!("Task {}", task.0),
        None => "This work".into(),
    }
}

fn about_proposal(app: &App, id: ProposalId, place: &mut Place) {
    let mut proposals = app.plan.proposals.iter();
    let Some(proposal) = proposals.find(|proposal| proposal.id == id) else {
        return;
    };
    let who = proposal.author.proposes();
    if proposal.result.is_ok() {
        place.task(
            format!("{who} to change the plan. Read what changes, then accept or reject it."),
            "Read it, then accept or reject it.",
        );
        place.answers.push(answer("a", "Accept", Look::Likely));
    } else {
        place.task(
            format!("{who} a change that does not fit the plan any more. The reason is below."),
            "The reason is below.",
        );
        let text = "It cannot be accepted, only rejected.";
        place.notes.push((text.into(), theme::WARNING));
    }
    place.answers.push(answer("x", "Reject", Look::Drops));
}

fn about_question(app: &App, id: AssignmentId, place: &mut Place) {
    let name = start(app, id);
    place.task(
        format!("{name} waits for your answer. Read the question below, then answer it."),
        "Read the question, then answer it.",
    );
    place.answers = vec![
        answer("a", "Answer", Look::Likely),
        answer("c", "Cancel this work", Look::Drops),
    ];
}

fn about_approach(app: &App, id: AssignmentId, place: &mut Place) {
    let name = start(app, id);
    let mut works = app.assignments.iter();
    let work = works.find(|work| work.id == id);
    let Some(approach) = work.and_then(|work| work.waiting_approach()) else {
        return;
    };
    let comment = Purpose::Approach {
        assignment: id,
        version: approach.version,
    };
    let cancel = || answer("c", "Cancel this work", Look::Drops);
    if app.draft(&comment).is_some() {
        // An approval would drop it.
        place.task(
            format!("{name} shows its approach. Send your comment to the worker."),
            "Send your comment.",
        );
        let text = "You cannot approve while you have an unsent comment.";
        place.notes.push((text.into(), theme::WARNING));
        place.answers = vec![answer("r", "Comment", Look::Likely), cancel()];
        return;
    }
    let what = match approach.parts.len() {
        0 => "approve it or comment on it",
        1 => "answer its question to approve it, or comment on it",
        _ => "answer its questions to approve it, or comment on it",
    };
    place.task(
        format!("{name} shows what it will do. Nothing has changed yet. Read it, then {what}."),
        format!("Read it, then {what}."),
    );
    place.answers = vec![
        answer("a", "Approve", Look::Likely),
        answer("r", "Comment", Look::Plain),
        cancel(),
    ];
}

fn about_failure(app: &App, id: AssignmentId, place: &mut Place) {
    let name = start(app, id);
    place.task(
        format!("{name} has failed. Read why below, then try again or cancel this work."),
        "Try again, or cancel this work.",
    );
    place.answers = vec![
        answer("r", "Try again", Look::Likely),
        answer("c", "Cancel this work", Look::Drops),
    ];
}

fn about_review(app: &App, id: AssignmentId, place: &mut Place) {
    let name = start(app, id);
    let Some(reviewing) = app.reviews.get(&id) else {
        let (text, button) = if app.view() == View::Review {
            place.task(
                format!(
                    "{name} is finished. You can approve it or ask for changes as soon as you see \
                     them."
                ),
                "",
            );
            ("The changes are still being read.", "Read them again")
        } else {
            place.task(
                format!("{name} is finished. Look at the changes first."),
                "",
            );
            (
                "Before you have seen them, you can only reject the work.",
                "Look at the changes",
            )
        };
        place.notes.push((text.into(), theme::WARNING));
        place.answers = vec![answer("enter", button, Look::Likely), reject()];
        return;
    };
    let failed = reviewing.failed_checks();
    if failed > 0 {
        let mut checks = reviewing.review.checks.iter();
        let command = checks.find(|check| !check.passed);
        let command = command.map_or("", |check| check.command.as_str());
        let text = match failed {
            1 => format!("A check failed: {command}"),
            _ => format!("{failed} checks failed: {command}, ..."),
        };
        place.notes.push((text, theme::FAILED));
    }
    let comments = reviewing.comments.len();
    if comments > 0 || app.unsent_before_approval(id).next().is_some() {
        // An approval would drop them.
        place.task(
            format!("{name} is finished. Send your comments to the worker."),
            "Send your comments.",
        );
        let text = if comments > 0 {
            "You cannot approve while there are comments. Rejecting does not send them."
        } else {
            "You cannot approve while you have unsent text. Rejecting does not send it."
        };
        place.notes.push((text.into(), theme::WARNING));
        place.answers = vec![answer("r", "Request changes", Look::Likely), reject()];
        return;
    }
    place.task(
        format!(
            "{name} is finished. Look at the changes, then approve them, ask for others or reject \
             the work."
        ),
        "Approve, ask for changes, or reject.",
    );
    place.answers = if failed > 0 {
        vec![
            answer("a", "Approve anyway", Look::Plain),
            answer("r", "Request changes", Look::Likely),
        ]
    } else {
        vec![
            answer("a", "Approve", Look::Likely),
            answer("r", "Request changes", Look::Plain),
        ]
    };
    place.answers.push(reject());
}

/// A place whose texts are wrapped.
pub struct Arranged {
    title_color: Color,
    color: Color,
    background: Color,
    title: Vec<String>,
    /// Not all of the title fits.
    pub is_cut: bool,
    text: Vec<(String, Style, bool)>,
    /// The rows with their buttons: what a click does, and the button.
    buttons: Vec<Vec<(Option<Target>, Vec<Span<'static>>)>>,
    /// Large buttons have an edge above and below.
    is_large: bool,
    /// What it is about, so that no click for something else hits a button.
    about: String,
}

impl Arranged {
    pub fn height(&self) -> u16 {
        let button = if self.is_large { 3 } else { 1 };
        (self.title.len() + self.text.len() + self.buttons.len() * button) as u16
    }
}

/// Fits a place into `most` lines. The buttons come first, then what must not be missed, then what
/// to do, and at last the whole title. If there are not even `room` lines, the title is left out,
/// which NEEDS YOU shows as well, and all buttons share a line.
pub fn arrange(place: &Place, width: u16, most: u16, room: u16) -> Arranged {
    let (width, most) = (usize::from(width).saturating_sub(EDGES), usize::from(most));
    // Large buttons need room on all sides.
    let rows = |free: usize| {
        let mut rows: Vec<Vec<_>> = Vec::new();
        let mut used = 0;
        for one in &place.answers {
            let room = width.saturating_sub(one.key.len() + 3 + 2 * free);
            let button = style::answer(one.key, &cut(&one.text, room), one.look, free);
            let size = usize::from(style::width(&button));
            match rows.last_mut() {
                Some(row) if used + 1 + size <= width => {
                    used += 1 + size;
                    row.push((one.target, button));
                }
                _ => {
                    used = size;
                    rows.push(vec![(one.target, button)]);
                }
            }
        }
        rows
    };
    let mut small = rows(0);
    let title = place.title.as_ref();
    let title = title.map_or_else(Vec::new, |title| wrap(title, width));
    let notes = place.notes.iter();
    let notes = notes.map(|(note, color)| (note, Style::new().fg(*color)));
    let status = place.status.iter().map(|(text, style)| (text, *style));
    let notes: Vec<_> = status.chain(notes).collect();
    let is_tight = small.len() + title.len().min(1) + notes.len() > usize::from(room);
    if is_tight && small.len() > 1 {
        let share = (width + 1) / place.answers.len();
        let buttons = place.answers.iter().map(|one| {
            let text = cut(&one.text, share.saturating_sub(one.key.len() + 4));
            (one.target, style::answer(one.key, &text, one.look, 0))
        });
        small = vec![buttons.collect()];
    }
    let mut left = most.saturating_sub(small.len() + title.len().min(1));
    let mut text = Vec::new();
    for (index, (note, style)) in notes.iter().enumerate() {
        let mut lines = wrap(note, width);
        // A question is never cut, and every other note has a line, also if there is no room.
        let later = notes.len() - index - 1;
        let room = left.saturating_sub(later).max(1);
        if !place.is_question {
            shorten(&mut lines, room, width);
        }
        left = left.saturating_sub(lines.len());
        text.extend(lines.into_iter().map(|line| (line, *style, true)));
    }
    let tasks = place.task.iter().map(|task| wrap(task, width));
    let task = tasks.into_iter().find(|lines| lines.len() <= left);
    let task = task.unwrap_or_default();
    left -= task.len();
    let task = task
        .into_iter()
        .map(|line| (line, Style::new().fg(theme::TEXT), false));
    // What to do comes first, except after a decision, which is said first.
    if place.color == theme::DONE {
        text.extend(task);
    } else {
        text.splice(0..0, task);
    }
    let mut shown = title.clone();
    shorten(&mut shown, if is_tight { 0 } else { 1 + left }, width);
    left = (1 + left).saturating_sub(shown.len().max(1));
    let large = rows(FREE);
    let is_large =
        !small.is_empty() && most >= LARGE && large.len() == small.len() && left >= 3 * small.len();
    Arranged {
        title_color: place.title_color,
        color: place.color,
        background: place.background,
        is_cut: shown.len() < title.len(),
        about: format!(
            "{:?} {:?} {}",
            place.title,
            place.notes,
            place.status.is_some()
        ),
        title: shown,
        text,
        buttons: if is_large { large } else { small },
        is_large,
    }
}

/// Keeps at most `most` lines, and marks the last one if some are left out.
pub fn shorten(lines: &mut Vec<String>, most: usize, width: usize) {
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            let text = cut(last.trim_end(), width.saturating_sub(1));
            *last = format!("{}\u{2026}", text.trim_end_matches('\u{2026}'));
        }
    }
}

/// Draws the place from the left edge of the pane to its right edge.
pub fn draw(frame: &mut Frame<'_>, app: &App, place: &Arranged, area: Rect) {
    let style = Style::new().bg(place.background).fg(theme::TEXT);
    frame.buffer_mut().set_style(area, style);
    let mut rows = area.rows();
    for title in &place.title {
        let Some(row) = rows.next() else { return };
        let style = style::title(place.title_color);
        frame.buffer_mut().set_style(row, style);
        frame.render_widget(Line::styled(format!(" {title}"), style), row);
    }
    let bar = || "\u{258c}".fg(place.color);
    for (text, style, is_bold) in &place.text {
        let Some(row) = rows.next() else { return };
        let mut text = Span::styled(text.clone(), *style);
        if *is_bold {
            text = text.bold();
        }
        frame.render_widget(Line::from(vec![bar(), text]), row);
    }
    for buttons in &place.buttons {
        let height = if place.is_large { 3 } else { 1 };
        let lines: Vec<_> = rows.by_ref().take(height).collect();
        for line in &lines {
            frame.render_widget(Line::from(bar()), *line);
        }
        let mut x = area.x + 1;
        for (target, button) in buttons {
            let width = style::width(button);
            for (index, line) in lines.iter().enumerate() {
                let part = Rect::new(x, line.y, width, 1).intersection(*line);
                if part.is_empty() {
                    continue;
                }
                if height == 1 || index == 1 {
                    frame.render_widget(Line::from(button.clone()), part);
                } else {
                    // Half of a line, so that the button is not too heavy.
                    let edge = if index == 0 { "\u{2584}" } else { "\u{2580}" };
                    let color = button[0].style.bg.unwrap_or(theme::BUTTON);
                    let edge = edge.repeat(part.width.into()).fg(color);
                    frame.render_widget(Line::from(edge), part);
                }
                if let Some(target) = target {
                    let mut hits = app.hits.borrow_mut();
                    hits.add_decision(part, *target, &place.about);
                }
            }
            x += width + 1;
        }
    }
}

/// Asks in the middle of the screen if the question belongs to nothing in the middle pane, or if
/// that pane is not visible.
pub fn draw_box(frame: &mut Frame<'_>, app: &App) {
    let Some(confirm) = app.confirming.as_ref().filter(|_| !is_in_pane(app)) else {
        return;
    };
    let screen = frame.area();
    let mut place = question(app, confirm);
    place.title = Some("Please answer first".into());
    let width = screen.width.saturating_sub(2).min(BOX);
    let inner = usize::from(width).saturating_sub(EDGES);
    // An address must be readable, so a very long one says how much is missing.
    let most = usize::from(screen.height).saturating_sub(4).max(1);
    if let Some((text, _)) = place.notes.first_mut() {
        let mut lines = wrap(text, inner);
        if lines.len() > most {
            let hidden = lines.drain(most - 1..);
            let hidden: usize = hidden.map(|line| line.chars().count()).sum();
            lines.push(format!("... {hidden} more characters"));
        }
        *text = lines.join("\n");
    }
    let arranged = arrange(&place, width, screen.height, screen.height);
    let height = arranged.height().min(screen.height);
    let area = Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    };
    // Free space around it separates it from the text behind.
    let around = Rect {
        x: area.x.saturating_sub(1),
        y: area.y.saturating_sub(1),
        width: area.width + 2,
        height: area.height + 2,
    };
    let around = around.intersection(screen);
    frame.render_widget(Clear, around);
    let style = Style::new().bg(theme::BACKGROUND).fg(theme::TEXT);
    frame.buffer_mut().set_style(around, style);
    draw(frame, app, &arranged, area);
}

#[cfg(test)]
mod tests;
