//! The words for who decided, where that was a connected agent.

use choreographer_core::settled::SettledBy;

/// Such as "Codex, a connected agent". The name is not verified, so it never stands alone. Nothing
/// if somebody else decided, or if that is not known.
pub fn connected(by: Option<&SettledBy>) -> Option<String> {
    match by {
        Some(SettledBy::Connected { name }) if name.is_empty() => Some("a connected agent".into()),
        Some(SettledBy::Connected { name }) => Some(format!("{name}, a connected agent")),
        Some(SettledBy::User | SettledBy::Planner) | None => None,
    }
}

/// The same for the start of a sentence.
pub fn connected_first(by: Option<&SettledBy>) -> Option<String> {
    let who = connected(by)?;
    // A name stays as it is.
    match who.strip_prefix("a ") {
        Some(rest) if rest == "connected agent" => Some(format!("A {rest}")),
        _ => Some(who),
    }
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
