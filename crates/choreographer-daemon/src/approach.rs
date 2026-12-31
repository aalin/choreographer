//! What agents are told about an approach. It belongs to the messages of single runs and not to
//! the instructions, because a session keeps the cache of its provider only if those stay the same.

use choreographer_core::approach::ApproachState;
use choreographer_core::assignment::Assignment;
use choreographer_core::settled::SettledBy;

/// How many changed files a worker is told by name.
const MAX_FILES: usize = 50;

/// Ends the first message of a session that works before the approval.
const FIRST: &str = "The user wants to see your approach before you change anything. In this turn, \
read only what you need to plan the work. Change no files, and run no builds or tests. Then hand \
in your approach with submit_approach, one for everything that you were given, and end your turn. \
If there is nothing to do, say so in the approach. Whatever you change before the approval is \
discarded. The decision of the user arrives as the next message.";

/// Ends all later messages before the approval.
const STILL: &str = "The user has not approved your approach yet. Change no files, run no builds or \
tests, and hand in the approach with submit_approach.";

/// What a worker must not forget as long as its approach is not approved.
pub fn rule(work: &Assignment, is_new_session: bool) -> Option<&'static str> {
    work.is_before_approval()
        .then_some(if is_new_session { FIRST } else { STILL })
}

/// What a new session has to know of an approach from an earlier one.
pub fn known(work: &Assignment) -> Option<String> {
    let approach = work.approach.as_ref()?;
    let text = approach.with_answers();
    let by = approach.settled_by.as_ref();
    Some(match approach.state {
        ApproachState::Approved => {
            let approved = match by {
                Some(by) => format!("{} approved this approach", by.capitalized()),
                None => "This approach was approved".into(),
            };
            format!("{approved} for the work, which you handed in earlier:\n\n{text}")
        }
        ApproachState::Commented => {
            let (refused, comment) = match by {
                Some(SettledBy::User) => (
                    "which the user did not approve".into(),
                    "The user's comment on it".into(),
                ),
                Some(by) => (
                    format!("which {by} did not approve"),
                    format!("The comment on it from {by}"),
                ),
                None => (
                    "which was not approved".into(),
                    "The comment on it".to_owned(),
                ),
            };
            format!(
                "The last version of your approach, {refused}:\n\n{text}\n\n{comment}:\n\n{}",
                approach.comment
            )
        }
        ApproachState::Waiting => format!("The last version of your approach:\n\n{text}"),
    })
}

/// What a reviewing agent has to know of an approved approach.
pub fn agreed(work: &Assignment) -> Option<String> {
    let approach = work.approach.as_ref();
    let approach = approach.filter(|approach| approach.state == ApproachState::Approved)?;
    let agreed = match &approach.settled_by {
        Some(by) => format!("{by} agreed to this approach"),
        None => "this approach was approved".into(),
    };
    Some(format!(
        "Before the work began, {agreed}:\n\n{}\n\nEnd of the approach. \
         Compare the work with it. A reasonable difference that the report explains is no mistake.",
        approach.with_answers()
    ))
}

/// The names of changed files as a list, which is cut off if it is long.
pub fn listed_files(files: &[String]) -> String {
    let names = files.iter().take(MAX_FILES);
    let mut names: Vec<_> = names.map(|file| format!("- {file}")).collect();
    match files.len().saturating_sub(MAX_FILES) {
        0 => {}
        more => names.push(format!("- and {more} more")),
    }
    names.join("\n")
}

/// What a worker is told if other work was merged since it wrote its approach.
pub fn merged_since(files: &[String]) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    Some(format!(
        "Other work was merged since you wrote the approach, and your files are in the newest state \
         now. These files changed:\n\n{}\n\nFirst check whether your approach still fits. If \
         something important is different, change nothing, call submit_approach again and say what \
         is different. Otherwise go on without asking.",
        listed_files(files)
    ))
}
