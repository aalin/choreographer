//! Brings the sample project of `bin/try-tui` into as many different states as possible, or with a
//! scene the one of `bin/screenshots` (`bin/sample/calm`) into the state in which one decision waits.
//! It makes the decisions that only a user can make, so do not run it on a real project.

use choreographer_client::{Client, Paths, start};
use choreographer_core::assignment::{Assignment, AssignmentState, Respondent};
use choreographer_core::protocol::{Command, Opened, Reply, Speaker};
use std::error::Error;
use std::path::PathBuf;
use std::process::Command as Process;
use std::thread::sleep;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(60);
/// The task that is paused.
const STOCK: &str = "Show how many are in stock";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Sample {
    client: Client,
    path: PathBuf,
}

fn main() -> Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(program), Some(path)) = (arguments.next(), arguments.next()) else {
        return Err("usage: sample PROGRAM PROJECT [SCENE]".into());
    };
    if std::env::var_os("CHOREOGRAPHER_HOME").is_none_or(|home| home.is_empty()) {
        return Err("CHOREOGRAPHER_HOME must be set, to protect your real installation".into());
    }
    let client = Client::connect_or_start_with(&Paths::from_environment()?, program)?;
    let mut sample = Sample {
        client,
        path: path.into(),
    };
    let path = sample.path.clone();
    let commands = sample.open()?.project.untrusted;
    sample.send(Command::Trust {
        path: path.clone(),
        commands,
    })?;

    if let Some(scene) = arguments.next() {
        return calm(&mut sample, &scene.to_string_lossy());
    }

    sample.tell("Build a small shop with accounts.")?;
    sample.accept_plan()?;

    // Everything else depends on the first task.
    let database = "Set up the database";
    let is_finished = |opened: &Opened| is(opened, database, AssignmentState::InReview);
    let opened = sample.wait("the first task", is_finished)?;
    let assignment = work(&opened, database).expect("it was found before").id;
    let commit = match sample.client.request(Command::ReadReview { assignment })? {
        Reply::Review(review) => review.commit,
        other => return Err(format!("unexpected reply: {other:?}").into()),
    };
    sample.send(Command::Approve { assignment, commit })?;
    let opened = sample.wait("the other tasks", |opened| {
        let asks = |title| {
            let question = work(opened, title).and_then(|work| work.question.as_ref());
            question.is_some_and(|question| question.waits_for == Respondent::User)
        };
        asks("Log in with a password")
            && asks("Show the nearest shop on a map")
            && work(opened, "Pay with an invoice").is_some_and(|w| w.waiting_approach().is_some())
            && is(opened, database, AssignmentState::Done)
            && is(
                opened,
                "Store orders in the database",
                AssignmentState::InReview,
            )
            && is(opened, "Edit the profile", AssignmentState::Failed)
            && is(
                opened,
                "Send a receipt by mail after the payment",
                AssignmentState::Running,
            )
            && is(opened, "Search for products", AssignmentState::Running)
            && is(opened, STOCK, AssignmentState::Running)
            // It changes the same code as the search.
            && opened.plan.states.iter().any(|state| state.held_back_by.is_some())
    })?;

    let assignment = work(&opened, STOCK).expect("it was found before").id;
    sample.send(Command::PauseWork {
        assignment,
        reason: "until the supplier sends the numbers".into(),
    })?;
    sample.wait("the paused task", |opened| {
        work(opened, STOCK).is_some_and(|work| work.pause.is_some())
            && !is(opened, STOCK, AssignmentState::Running)
    })?;

    let search = work(&opened, "Search for products").expect("it was found before");
    sample.send(Command::MessageWorker {
        assignment: search.id,
        text: "Also find products with a **typing mistake** in their name.".into(),
    })?;

    // Work that is not in the plan.
    std::fs::write(path.join("NEWS.md"), "# News\n")?;
    git(&path, &["add", "NEWS.md"])?;
    let commit = "commit --quiet --no-verify --message News";
    let commit: Vec<_> = commit.split(' ').collect();
    git(
        &path,
        &[&["-c", "commit.gpgsign=false"], commit.as_slice()].concat(),
    )?;
    // The project looks for new commits when something happens.
    sample.tell(&coupons())?;
    sample.wait("the new commit and another proposal", |opened| {
        let mut work = opened.assignments.iter();
        !opened.plan.proposals.is_empty()
            && !opened.project.planning
            && work.any(|w| w.title.starts_with("Bring in") && w.state == AssignmentState::Done)
    })?;
    sample.tell("I have a question about refunds.")?;
    sample.tell("How long does a refund take?")?;
    sample.wait("the answer about refunds", |opened| {
        let mut chat = opened.chat.iter();
        !opened.project.planning && chat.any(|message| message.text.contains("a small task."))
    })?;
    sample.tell("Ask the architect about the plan for refunds and coupons.")?;
    sample.wait("the advice of the architect", |opened| {
        let mut chat = opened.chat.iter();
        let advice = chat.find(|message| message.speaker == Speaker::Architect);
        let mut later = chat.filter(|message| message.speaker == Speaker::Planner);
        !opened.project.planning && advice.is_some() && later.next().is_some()
    })?;
    sample.discuss_ideas()?;
    // The planner takes a while for this, so all kinds of activity are visible at first.
    sample.tell("How do we send mail?")?;
    sample.wait("the planner and its question", |opened| {
        opened.planner_activity.is_some() && !opened.questions.is_empty()
    })?;
    // From now on, the list of projects has a second one.
    sample.path.set_file_name("blog");
    sample.open()?;
    Ok(())
}

/// Everything is decided except for what the scene is about.
fn calm(sample: &mut Sample, scene: &str) -> Result<()> {
    sample.tell(
        "Build a small shop with accounts.\n\nCustomers search for a product, pay for it and get a \
        receipt by mail. Keep it simple: one server and few dependencies.",
    )?;
    if scene == "start" {
        sample.wait("the proposal", |opened| {
            !opened.plan.proposals.is_empty() && !opened.project.planning
        })?;
        return Ok(());
    }
    sample.accept_plan()?;
    let orders = "Store orders in the database";
    let invoice = "Pay with an invoice";
    let login = "Log in with a password";
    let waiting = match scene {
        "question" => login,
        "approach" => invoice,
        "review" => orders,
        "idea" => "",
        _ => return Err(format!("there is no scene {scene}").into()),
    };
    let database = "Set up the database";
    for title in [
        database,
        "Show the products",
        "Search for products",
        orders,
        invoice,
        login,
    ] {
        if title != waiting {
            sample.approve(title)?;
        }
    }
    sample.wait("the running tasks and the decision", |opened| {
        let has_step = |title, done| {
            is(opened, title, AssignmentState::Running)
                && work(opened, title).is_some_and(|work| work.progress.done == done)
        };
        let question = work(opened, login).and_then(|work| work.question.as_ref());
        let is_waiting = match scene {
            "question" => question.is_some_and(|question| question.waits_for == Respondent::User),
            "approach" => work(opened, invoice).is_some_and(|w| w.waiting_approach().is_some()),
            "review" => is(opened, orders, AssignmentState::InReview),
            _ => true,
        };
        is_waiting
            && has_step("Send a receipt by mail", 3)
            && has_step("Filter the search by price", 1)
            && (scene == "question" || has_step("Edit the profile", 1))
    })?;
    sample.tell("How do we send the receipts? I have no account at a mail service.")?;
    sample.wait("the answer", |opened| {
        let mut chat = opened.chat.iter();
        !opened.project.planning && chat.any(|message| message.text.contains("local mail server"))
    })?;
    if scene == "idea" {
        sample.discuss_ideas()?;
    }
    Ok(())
}

impl Sample {
    fn accept_plan(&mut self) -> Result<()> {
        let opened = self.wait("a plan", |opened| !opened.plan.proposals.is_empty())?;
        let proposal = &opened.plan.proposals[0];
        self.send(Command::Accept {
            proposal: proposal.id,
            revision: proposal.revision,
        })
    }

    /// Approves finished work, and waits until it is merged.
    fn approve(&mut self, title: &str) -> Result<()> {
        loop {
            let opened = self.wait(title, |opened| {
                is(opened, title, AssignmentState::InReview)
                    || is(opened, title, AssignmentState::Done)
            })?;
            if is(&opened, title, AssignmentState::Done) {
                return Ok(());
            }
            let assignment = work(&opened, title).expect("it was found before").id;
            if let Reply::Review(review) =
                self.client.request(Command::ReadReview { assignment })?
            {
                // This fails if other work was merged since, because the commit is a new one then.
                let commit = review.commit;
                self.client
                    .request(Command::Approve { assignment, commit })?;
            }
            sleep(Duration::from_millis(100));
        }
    }

    /// Starts three ideas and closes the first. The last one asks a question.
    fn discuss_ideas(&mut self) -> Result<()> {
        self.discuss("Should the shop speak other languages?")?;
        self.discuss("Export all orders for the accountant.")?;
        self.discuss("Regular customers should get a discount.\n\nHow could this work?")?;
        let opened = self.wait("the ideas", |opened| {
            opened
                .ideas
                .iter()
                .all(|idea| !idea.is_working && idea.changed_at > idea.created_at)
                && opened.ideas.iter().any(|idea| idea.open_questions > 0)
        })?;
        let (path, idea) = (self.path.clone(), opened.ideas[0].id);
        self.send(Command::CloseIdea { path, idea })
    }

    fn send(&mut self, command: Command) -> Result<()> {
        match self.client.request(command)? {
            Reply::Error { message } => Err(message.into()),
            _ => Ok(()),
        }
    }

    fn tell(&mut self, text: &str) -> Result<()> {
        let (path, text) = (self.path.clone(), text.into());
        self.send(Command::Tell {
            path,
            text,
            images: Vec::new(),
        })
    }

    fn discuss(&mut self, text: &str) -> Result<()> {
        let (path, text) = (self.path.clone(), text.into());
        self.send(Command::StartIdea {
            path,
            text,
            images: Vec::new(),
        })
    }

    fn open(&mut self) -> Result<Opened> {
        let path = self.path.clone();
        match self.client.request(Command::Open { path })? {
            Reply::Opened(opened) => Ok(*opened),
            Reply::Error { message } => Err(message.into()),
            other => Err(format!("unexpected reply: {other:?}").into()),
        }
    }

    fn wait(&mut self, what: &str, check: impl Fn(&Opened) -> bool) -> Result<Opened> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let opened = self.open()?;
            if check(&opened) {
                return Ok(opened);
            }
            if Instant::now() > deadline {
                let log = opened.history.iter().map(|entry| entry.message.as_str());
                let log: Vec<_> = log.collect();
                return Err(format!("timed out: {what}\n{}", log.join("\n")).into());
            }
            sleep(Duration::from_millis(100));
        }
    }
}

/// A message that is longer than any screen.
fn coupons() -> String {
    let rules = (1..=80).map(|rule| format!("{rule}. Coupon {rule} lowers the total by {rule}."));
    let rules: Vec<_> = rules.collect();
    format!(
        "We also want coupons. These are all of them:\n\n{}\n\nThis is the last line.",
        rules.join("\n")
    )
}

fn work<'a>(opened: &'a Opened, title: &str) -> Option<&'a Assignment> {
    opened.assignments.iter().find(|work| work.title == title)
}

fn is(opened: &Opened, title: &str, state: AssignmentState) -> bool {
    work(opened, title).is_some_and(|work| work.state == state)
}

fn git(path: &PathBuf, arguments: &[&str]) -> Result<()> {
    let mut git = Process::new("git");
    git.arg("-C").arg(path).args(arguments);
    if !start::spawn(&mut git)?.wait()?.success() {
        return Err(format!("git {arguments:?} failed").into());
    }
    Ok(())
}
