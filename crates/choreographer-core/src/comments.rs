//! Makes one message to the worker from everything that the user wrote about its changes, for every
//! client in which they can be reviewed.

/// What a comment is about, within its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place<'a> {
    File,
    /// A line with its number in the new file, or in the old one if it was removed.
    Line {
        number: usize,
        is_removed: bool,
        code: &'a str,
    },
    /// A line that the version before had, and that is gone now. The number is the one that it had
    /// there, on top of what is merged now.
    Gone {
        number: usize,
        code: &'a str,
    },
    /// Anything else, such as what git says about the file.
    Text(&'a str),
    /// A line in an earlier version of the work, or the whole file. Its code may be different now.
    Before {
        number: Option<usize>,
        is_removed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comment<'a> {
    pub file: &'a str,
    pub place: Place<'a>,
    pub text: &'a str,
}

/// The general comment comes first, and may be empty.
pub fn message<'a>(general: &str, comments: impl IntoIterator<Item = Comment<'a>>) -> String {
    let mut parts = Vec::new();
    if !general.is_empty() {
        parts.push(general.to_owned());
    }
    for Comment { file, place, text } in comments {
        let line = |is_removed| if is_removed { "removed line" } else { "line" };
        parts.push(match place {
            Place::File => format!("{file}:\n{text}"),
            Place::Line {
                number,
                is_removed,
                code,
            } => format!("{file}, {} {number}:\n> {code}\n{text}", line(is_removed)),
            Place::Gone { number, code } => {
                format!(
                    "{file}, line {number} in the version before, now removed:\n> {code}\n{text}"
                )
            }
            Place::Text(about) => format!("{file}, {about}:\n{text}"),
            Place::Before {
                number: Some(number),
                is_removed,
            } => format!(
                "{file}, {} {number} in the version before:\n{text}",
                line(is_removed)
            ),
            Place::Before { number: None, .. } => {
                format!("{file} in the version before:\n{text}")
            }
        });
    }
    parts.join("\n\n")
}
