//! What workers say about where they are in their task. Nothing is decided from it: it is only for
//! the people who watch.

use serde::{Deserialize, Serialize};

pub const MAX_STEPS: usize = 12;
/// Characters of one step.
pub const MAX_STEP: usize = 100;
/// Characters of a note.
pub const MAX_NOTE: usize = 500;

/// A report, with the whole list of steps each time. It does not end the worker's turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressReport {
    pub steps: Vec<String>,
    /// How many are finished. The worker begins the one after them.
    pub done: usize,
    pub note: String,
}

impl ProgressReport {
    /// Cleans the texts, and refuses what makes no sense. The worker reads the error.
    pub fn checked(self) -> Result<Self, String> {
        let steps: Vec<_> = self.steps.iter().map(|step| clean(step)).collect();
        let (count, done, note) = (steps.len(), self.done, clean(&self.note));
        if !(1..=MAX_STEPS).contains(&count) {
            return Err(format!(
                "list 1 to {MAX_STEPS} steps, and not {count}. Combine small ones"
            ));
        }
        if done > count {
            return Err(format!(
                "done is {done}, but the list has only {count}. It is the number of finished \
                 steps, and steps is always the whole list"
            ));
        }
        for (number, step) in (1..).zip(&steps) {
            check(&format!("step {number}"), step, MAX_STEP)?;
        }
        check("the note", &note, MAX_NOTE)?;
        Ok(Self { steps, done, note })
    }
}

pub(crate) fn check(what: &str, text: &str, max: usize) -> Result<(), String> {
    match text.chars().count() {
        0 => Err(format!("{what} is empty")),
        length if length > max => Err(format!(
            "{what} has {length} characters. Shorten it to at most {max}"
        )),
        _ => Ok(()),
    }
}

/// Makes a text safe for one line of a terminal: without control characters, and without those
/// that change the direction of the text around them.
pub(crate) fn clean(text: &str) -> String {
    let is_unsafe = |c: char| {
        (c.is_control() && !c.is_whitespace())
            || matches!(
                c,
                '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}'
            )
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
    };
    let text = text.replace(is_unsafe, "");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The progress of an assignment as clients see it. Empty if its worker has reported nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkProgress {
    pub steps: Vec<String>,
    /// How many of the steps are finished.
    pub done: usize,
    /// The newest notes from all runs, oldest first.
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(steps: &[&str], done: usize, note: &str) -> Result<ProgressReport, String> {
        let steps = steps.iter().map(|step| (*step).to_owned()).collect();
        let note = note.into();
        ProgressReport { steps, done, note }.checked()
    }

    #[test]
    fn texts_become_single_safe_lines() {
        let report = report(
            &["Read\nthe \u{1b}[31mcode\u{7}", "\u{202e}Write\t tests "],
            2,
            "One.\r\n\nTwo \u{0} \u{85}three\u{2028}four.",
        )
        .unwrap();
        assert_eq!(report.steps, ["Read the [31mcode", "Write tests"]);
        assert_eq!(report.note, "One. Two three four.");
        assert_eq!(report.done, 2);
    }

    #[test]
    fn what_makes_no_sense_is_refused_with_a_reason() {
        let many = vec!["step"; MAX_STEPS + 1];
        let long = |max: usize| "\u{e9}".repeat(max + 1);
        for (result, reason) in [
            (report(&[], 0, "x"), "list 1 to 12 steps, and not 0"),
            (report(&many, 0, "x"), "and not 13"),
            (
                report(&["a", "b"], 3, "x"),
                "done is 3, but the list has only 2",
            ),
            (report(&["a", "\u{1b} \n"], 0, "x"), "step 2 is empty"),
            (report(&["a"], 0, " "), "the note is empty"),
            (report(&["a", &long(MAX_STEP)], 0, "x"), "at most 100"),
            (report(&["a"], 0, &long(MAX_NOTE)), "at most 500"),
        ] {
            let error = result.unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
        assert!(report(&many[1..], MAX_STEPS, &long(MAX_NOTE - 1)).is_ok());
    }
}
