//! What connected agents recommend. It has a sign and a color of its own, so that nobody takes it
//! for an answer, or for the opinion of the worker or the planner.

use super::choice::labelled;
use super::{who, with_bar, with_lead, wrap_lines};
use crate::markdown::Markdown;
use crate::selection::decoration;
use crate::theme;
use choreographer_core::assignment::Question;
use choreographer_core::recommended::{Decision, Recommendation};
use choreographer_core::settled::SettledBy;
use choreographer_core::topic::Advice;
use choreographer_texts::tui as texts;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

/// Marks what a connected agent recommends. The full star is for the worker and
/// the planner.
pub const SIGN: &str = "\u{2606}";

/// Such as "Codex, a connected agent,".
fn name(agent: &str) -> String {
    let by = SettledBy::Connected { name: agent.into() };
    let who = who::connected_first(Some(&by)).unwrap_or_default();
    match agent {
        "" => who,
        _ => format!("{who},"),
    }
}

/// Puts the sign before a recommendation. `format` gets the width that is left.
fn signed(width: usize, format: impl FnOnce(usize) -> Vec<Line<'static>>) -> Vec<Line<'static>> {
    let lines = format(width.saturating_sub(2).max(1));
    let sign = format!("{SIGN} ").fg(theme::AGENT).bold();
    with_lead(lines, decoration(sign))
}

/// What an agent recommends about an option, or about the whole question.
pub fn lines(markdown: &Markdown, advice: &Advice, width: usize) -> Vec<Line<'static>> {
    let who = name(&advice.agent);
    let reason = advice.reason.as_deref();
    signed(width, |width| {
        let label = |what: &str, text: Option<&str>| {
            let label = format!("{who} recommends{what}");
            labelled(markdown, &label, theme::AGENT, text, width)
        };
        match (&advice.own, reason) {
            (None, reason) if advice.is_about_marked => label(" what is marked", reason),
            (None, Some(reason)) => label("", Some(reason)),
            (None, None) => label(" this", None),
            (Some(own), reason) => {
                let mut lines = label("", Some(own));
                lines.extend(why(markdown, reason, width));
                lines
            }
        }
    })
}

fn why(markdown: &Markdown, reason: Option<&str>, width: usize) -> Vec<Line<'static>> {
    reason.map_or(Vec::new(), |reason| {
        labelled(
            markdown,
            texts::recommendations::WHY,
            theme::AGENT,
            Some(reason),
            width,
        )
    })
}

/// What agents recommend for a whole approach or finished work. Empty without any.
pub fn about_whole<'a>(
    markdown: &Markdown,
    all: impl IntoIterator<Item = &'a Recommendation>,
    width: usize,
) -> Vec<Line<'static>> {
    let width = width.saturating_sub(2);
    let mut lines = Vec::new();
    for one in all {
        let who = name(&one.agent);
        let advice = &one.advice;
        lines.extend(signed(width, |width| match advice.decision {
            Some(Decision::RequestChanges) => {
                let label = format!("{who} recommends to request changes");
                let changes = Some(&*advice.changes);
                let mut lines = labelled(markdown, &label, theme::AGENT, changes, width);
                lines.extend(why(markdown, Some(&advice.reason), width));
                lines
            }
            Some(Decision::Approve) | None => {
                let label = format!("{who} recommends to approve this");
                labelled(markdown, &label, theme::AGENT, Some(&advice.reason), width)
            }
        }));
    }
    if lines.is_empty() {
        return lines;
    }
    let style = Style::new().fg(theme::SECONDARY);
    lines.extend(wrap_lines(texts::recommendations::YOU_DECIDE, width, style));
    with_bar(lines, theme::AGENT)
}

/// Says in short who recommends something, where the options have no room for it.
pub fn in_short(question: &Question, width: usize) -> Vec<Line<'static>> {
    let all = question.from_connected.iter();
    let lines = all.flat_map(|one| {
        let text = format!("{} recommends an answer", name(&one.agent));
        signed(width, |width| {
            wrap_lines(&text, width, Style::new().fg(theme::AGENT))
        })
    });
    lines.collect()
}
