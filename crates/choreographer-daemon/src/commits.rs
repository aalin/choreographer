//! The messages of the commits that Choreographer makes.

use crate::config::{Commits, MessageLength};
use choreographer_core::graph::TaskId;

/// More than this from a worker is cut off after a whole sentence. Three long sentences fit.
const MAX_SHORT: usize = 600;

/// What the messages are made of.
pub struct Work<'a> {
    pub task: TaskId,
    pub title: &'a str,
    pub summary: &'a str,
    /// What the worker wrote for the commit.
    pub short: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Messages {
    /// For every commit with the finished work.
    pub work: String,
    /// For the commit that merges it.
    pub merge: String,
}

/// The messages of all commits of the same work.
pub fn messages(commits: &Commits, work: &Work<'_>) -> Messages {
    let title = work.title;
    let body = match commits.message {
        MessageLength::Title => String::new(),
        MessageLength::Short => whole_sentences(work.short.unwrap_or_default()),
        MessageLength::Full => work.summary.to_owned(),
    };
    let line = match commits.task_line {
        true => format!("Choreographer-Task: {}", work.task.0),
        false => String::new(),
    };
    let join = |parts: &[&str]| {
        let parts = parts.iter().filter(|part| !part.is_empty());
        parts.copied().collect::<Vec<_>>().join("\n\n")
    };
    Messages {
        work: join(&[title, &body, &line]),
        merge: join(&[&format!("Merge \"{title}\""), &line]),
    }
}

/// The text as one paragraph. If it is too long, only the sentences that fit, which can be none.
fn whole_sentences(text: &str) -> String {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > MAX_SHORT {
        // The space after the last sentence can be right behind the limit.
        let start: String = text.chars().take(MAX_SHORT + 1).collect();
        let end = start
            .rmatch_indices(' ')
            .map(|(space, _)| space)
            .find(|space| start[..*space].ends_with(['.', '!', '?']));
        text.truncate(end.unwrap_or(0));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_decide_how_long_messages_are() {
        use MessageLength::{Full, Short, Title};
        let line = "\n\nChoreographer-Task: 84";
        let short = Some(" Adds a file,\nbecause it was missing. ");
        for (message, short, expected) in [
            (Title, short, "Add a file"),
            (
                Short,
                short,
                "Add a file\n\nAdds a file, because it was missing.",
            ),
            (Short, None, "Add a file"),
            (Short, Some(" \n"), "Add a file"),
            (Full, short, "Add a file\n\n- Added it.\n- Tested it."),
        ] {
            for (task_line, line) in [(true, line), (false, "")] {
                let commits = Commits { message, task_line };
                let work = Work {
                    task: TaskId(84),
                    title: "Add a file",
                    summary: "- Added it.\n- Tested it.",
                    short,
                };
                let expected = Messages {
                    work: format!("{expected}{line}"),
                    merge: format!("Merge \"Add a file\"{line}"),
                };
                assert_eq!(messages(&commits, &work), expected, "{commits:?} {short:?}");
            }
        }
    }

    #[test]
    fn a_text_that_is_too_long_ends_after_a_whole_sentence() {
        let sentence = format!("{}.", "\u{e9}".repeat(MAX_SHORT / 2 - 1));
        let two = format!("{sentence} {sentence}");
        assert_eq!(whole_sentences(&two), sentence);
        assert_eq!(whole_sentences(&sentence), sentence);
        assert_eq!(whole_sentences(&"\u{e9}".repeat(MAX_SHORT + 1)), "");
    }
}
