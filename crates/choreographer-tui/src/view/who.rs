//! The words for who decided, where that was a connected agent or the architect.

use choreographer_core::settled::SettledBy;

/// Such as "Codex, a connected agent". The name is not verified, so it never stands alone. Also the
/// architect, if the user left it to the architect. Nothing if somebody else decided, or if that is
/// not known.
pub fn connected(by: Option<&SettledBy>) -> Option<String> {
    match by {
        Some(SettledBy::Connected { name }) if name.is_empty() => Some("a connected agent".into()),
        Some(SettledBy::Connected { name }) => Some(format!("{name}, a connected agent")),
        Some(SettledBy::Architect { .. }) => Some("the architect".into()),
        Some(SettledBy::User | SettledBy::Planner) | None => None,
    }
}

/// The same for the start of a sentence.
pub fn connected_first(by: Option<&SettledBy>) -> Option<String> {
    let who = connected(by)?;
    // A name stays as it is.
    Some(match &*who {
        "a connected agent" => "A connected agent".into(),
        "the architect" => "The architect".into(),
        _ => who,
    })
}

/// Such as "Approved by Codex, a connected agent", for finished work.
pub fn reviewed(by: &SettledBy, is_approved: bool) -> Option<String> {
    let what = if is_approved { "Approved" } else { "Sent back" };
    connected(Some(by)).map(|who| format!("{what} by {who}"))
}

/// Such as "Answered by Codex, a connected agent".
pub fn answered(by: Option<&SettledBy>) -> Option<String> {
    connected(by).map(|who| format!("Answered by {who}"))
}
