//! Images that the user attaches to messages and tasks.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The largest file that is accepted, and how many can be sent at once.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_IMAGES: usize = 10;

/// The names are only shown, so the end of a very long one does not matter.
const MAX_NAME: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ImageId(pub i64);

/// An image of which the daemon has a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    pub id: ImageId,
    /// What the file was called. This is only a text to show, and never a path.
    pub name: String,
    /// The name of the copy in the directory for the images of the project.
    pub file: String,
}

/// An image that a client has copied for the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewImage {
    pub path: PathBuf,
    pub name: String,
}

/// The ending for the format of an image, or nothing if it is none of those that agents can open.
/// Only the content decides.
pub fn format(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    }
}

/// Makes a name safe to show in one line.
pub fn clean_name(name: &str) -> String {
    // Some invisible characters change the direction of the text around them.
    let is_hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let shown: String = name
        .chars()
        .map(|c| if is_hidden(c) { ' ' } else { c })
        .take(MAX_NAME)
        .collect();
    let words: Vec<_> = shown.split_whitespace().collect();
    match words.is_empty() {
        true => "image".into(),
        false => words.join(" "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_content_decides_about_the_format() {
        for (bytes, expected) in [
            (&b"\x89PNG\r\n\x1a\nrest"[..], Some("png")),
            (b"\xff\xd8\xff\xe0", Some("jpg")),
            (b"GIF89a", Some("gif")),
            (b"RIFF\x01\x02\x03\x04WEBPVP8 ", Some("webp")),
            (b"RIFF\x01\x02\x03\x04WAVE", None),
            (b"a text", None),
            (b"", None),
        ] {
            assert_eq!(format(bytes), expected, "{bytes:?}");
        }
    }

    #[test]
    fn a_name_is_one_line_without_hidden_characters() {
        assert_eq!(clean_name("a\nb\x1b[31m \u{202e}c.png"), "a b [31m c.png");
        assert_eq!(clean_name("\n"), "image");
        assert_eq!(clean_name(&"x".repeat(500)).len(), MAX_NAME);
    }
}
