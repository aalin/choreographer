//! Drafts of ideas as text for connected agents, and what changed from one to another.
//!
//! The agent of the idea chooses the keys, and can rename them. What has the same key is the same,
//! and so is what has another key but the same title.

use super::{TITLE, short};
use choreographer_core::graph::{Edit, Graph, Reference};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// The names of what a draft refers to.
pub(super) struct Names<'a>(pub &'a Graph);

impl Names<'_> {
    fn milestone(&self, one: &Reference) -> String {
        let mut all = self.0.milestones.iter();
        name(one, |id| {
            all.find(|one| one.id.0 == id).map(|one| &*one.title)
        })
    }

    fn task(&self, one: &Reference) -> String {
        let mut all = self.0.tasks.iter();
        name(one, |id| {
            all.find(|one| one.id.0 == id).map(|one| &*one.title)
        })
    }

    fn tasks<'b>(&self, all: impl IntoIterator<Item = &'b Reference>) -> String {
        let names: Vec<_> = all.into_iter().map(|one| self.task(one)).collect();
        names.join(", ")
    }

    /// The whole text of an edit. The first word of its title says what happened to it.
    pub fn whole(&self, word: &str, edit: &Edit) -> String {
        let text = match edit {
            Edit::AddMilestone { key, title, goal } => {
                format!("## {word} milestone {key}: {title}\n\n{goal}")
            }
            Edit::AddTask {
                key,
                milestone,
                title,
                description,
                depends_on,
            } => {
                let mut lines = vec![format!("## {word} task {key}: {title}")];
                if let Some(milestone) = milestone {
                    lines.push(format!("Milestone: {}", self.milestone(milestone)));
                }
                if !depends_on.is_empty() {
                    lines.push(format!("Depends on: {}", self.tasks(depends_on)));
                }
                format!("{}\n\n{description}", lines.join("\n"))
            }
            other => format!("## {word} change of the plan\n\n{}", json(other)),
        };
        text.trim_end().to_owned()
    }
}

fn name<'a>(one: &Reference, title: impl FnOnce(i64) -> Option<&'a str>) -> String {
    match one {
        Reference::Key(key) => format!("{key} (new)"),
        Reference::Id(id) => match title(*id) {
            Some(title) => format!("{id} \"{}\"", short(title, TITLE)),
            None => format!("{id} (not in the plan any more)"),
        },
    }
}

fn json(edit: &Edit) -> Value {
    serde_json::to_value(edit).expect("edits are valid JSON")
}

/// How many milestones and tasks a draft adds.
pub(super) fn sizes(edits: &[Edit]) -> (usize, usize) {
    let count = |is: fn(&Edit) -> bool| edits.iter().filter(|edit| is(edit)).count();
    (
        count(|edit| matches!(edit, Edit::AddMilestone { .. })),
        count(|edit| matches!(edit, Edit::AddTask { .. })),
    )
}

/// What changed, one text for each milestone, task and other edit. Empty if nothing did.
pub(super) fn compare(before: &[Edit], after: &[Edit], graph: &Graph) -> Vec<String> {
    let names = Names(graph);
    let milestones = Pairs::new(New::milestones(before), New::milestones(after));
    let tasks = Pairs::new(New::tasks(before), New::tasks(after));
    let renamed = Renamed {
        milestones: milestones.renamed(),
        tasks: tasks.renamed(),
    };
    let mut parts = milestones.changes("milestone", &names, &renamed);
    parts.extend(tasks.changes("task", &names, &renamed));
    parts.extend(other_changes(before, after, &names, &renamed));
    parts
}

/// A milestone or a task that a draft adds.
#[derive(Clone, Copy)]
struct New<'a> {
    edit: &'a Edit,
    key: &'a str,
    title: &'a str,
    text: &'a str,
    milestone: Option<&'a Reference>,
    depends_on: &'a [Reference],
}

impl<'a> New<'a> {
    fn milestones(edits: &'a [Edit]) -> Vec<Self> {
        let found = edits.iter().filter_map(|edit| match edit {
            Edit::AddMilestone { key, title, goal } => Some(Self {
                edit,
                key,
                title,
                text: goal,
                milestone: None,
                depends_on: &[],
            }),
            _ => None,
        });
        found.collect()
    }

    fn tasks(edits: &'a [Edit]) -> Vec<Self> {
        let found = edits.iter().filter_map(|edit| match edit {
            Edit::AddTask {
                key,
                milestone,
                title,
                description,
                depends_on,
            } => Some(Self {
                edit,
                key,
                title,
                text: description,
                milestone: milestone.as_ref(),
                depends_on,
            }),
            _ => None,
        });
        found.collect()
    }

    /// What is different in `self`, or nothing.
    fn change(&self, old: &Self, kind: &str, names: &Names, renamed: &Renamed) -> Option<String> {
        let mut lines = Vec::new();
        if self.key != old.key {
            lines.push(format!("Key before: {}", old.key));
        }
        if self.title != old.title {
            lines.push(format!("Title before: {}", old.title));
        }
        if self.milestone.cloned() != old.milestone.map(|one| renamed.milestone(one)) {
            let name = |one: Option<&Reference>| {
                one.map_or_else(|| "none".into(), |one| names.milestone(one))
            };
            lines.push(format!("Milestone before: {}", name(old.milestone)));
            lines.push(format!("Milestone now: {}", name(self.milestone)));
        }
        let before: BTreeSet<_> = old.depends_on.iter().map(|on| renamed.task(on)).collect();
        let now: BTreeSet<_> = self.depends_on.iter().cloned().collect();
        for (what, one, other) in [
            ("No longer depends on", &before, &now),
            ("Now also depends on", &now, &before),
        ] {
            let mut only = one.difference(other).peekable();
            if only.peek().is_some() {
                lines.push(format!("{what}: {}", names.tasks(only)));
            }
        }
        if self.text != old.text {
            let or_none = |text: &'a str| if text.is_empty() { "None." } else { text };
            lines.push(format!(
                "\n### Text before\n\n{}\n\n### Text now\n\n{}",
                or_none(old.text),
                or_none(self.text)
            ));
        }
        let head = format!("## Changed {kind} {}: {}", self.key, self.title);
        (!lines.is_empty()).then(|| format!("{head}\n{}", lines.join("\n")))
    }
}

/// Which of two drafts belong together.
struct Pairs<'a> {
    removed: Vec<New<'a>>,
    /// In the order of the newer draft, with the place in the older one.
    now: Vec<(New<'a>, Option<(usize, New<'a>)>)>,
}

impl<'a> Pairs<'a> {
    fn new(before: Vec<New<'a>>, after: Vec<New<'a>>) -> Self {
        let mut left: Vec<_> = before.into_iter().enumerate().collect();
        let mut now: Vec<_> = after.into_iter().map(|one| (one, None)).collect();
        // All keys come first, so that no title takes away what has the same key.
        let is_same: [fn(&New, &New) -> bool; 2] =
            [|a, b| a.key == b.key, |a, b| a.title == b.title];
        for is_same in is_same {
            for (one, old) in now.iter_mut().filter(|(_, old)| old.is_none()) {
                let found = left.iter().position(|(_, old)| is_same(one, old));
                *old = found.map(|index| left.remove(index));
            }
        }
        let removed = left.into_iter().map(|(_, one)| one).collect();
        Self { removed, now }
    }

    /// The new keys by the old ones.
    fn renamed(&self) -> HashMap<&'a str, &'a str> {
        let pairs = self.now.iter();
        pairs
            .filter_map(|(one, old)| old.map(|(_, old)| (old.key, one.key)))
            .collect()
    }

    fn changes(&self, kind: &str, names: &Names, renamed: &Renamed) -> Vec<String> {
        let mut parts = Vec::new();
        for (one, old) in &self.now {
            match old {
                None => parts.push(names.whole("Added", one.edit)),
                Some((_, old)) => parts.extend(one.change(old, kind, names, renamed)),
            }
        }
        let removed = self.removed.iter();
        parts.extend(removed.map(|one| names.whole("Removed", one.edit)));
        let places = self.now.iter().filter_map(|(_, old)| *old);
        if !places.map(|(place, _)| place).is_sorted() {
            let order: Vec<_> = self.now.iter().map(|(one, _)| one.key).collect();
            parts.push(format!(
                "## Changed order of the {kind}s\n\nNow: {}",
                order.join(", ")
            ));
        }
        parts
    }
}

struct Renamed<'a> {
    milestones: HashMap<&'a str, &'a str>,
    tasks: HashMap<&'a str, &'a str>,
}

impl Renamed<'_> {
    fn milestone(&self, one: &Reference) -> Reference {
        renamed(&self.milestones, one)
    }

    fn task(&self, one: &Reference) -> Reference {
        renamed(&self.tasks, one)
    }

    /// The fields of an edit of an older draft with the keys of the newer one.
    fn fields(&self, edit: &Edit) -> Value {
        let mut fields = json(edit);
        for (name, keys) in [
            ("milestone", &self.milestones),
            ("task", &self.tasks),
            ("before", &self.tasks),
            ("depends_on", &self.tasks),
            ("tasks", &self.tasks),
        ] {
            let all = match fields.get_mut(name) {
                Some(Value::Array(all)) => &mut all[..],
                Some(one) => std::slice::from_mut(one),
                None => &mut [],
            };
            for one in all {
                if let Some(new) = one.as_str().and_then(|key| keys.get(key)) {
                    *one = Value::from(*new);
                }
            }
        }
        fields
    }
}

fn renamed(keys: &HashMap<&str, &str>, one: &Reference) -> Reference {
    match one {
        Reference::Key(key) => Reference::Key((*keys.get(&**key).unwrap_or(&&**key)).to_owned()),
        Reference::Id(id) => Reference::Id(*id),
    }
}

/// What changed in edits of what is in the plan already. `idea::check_draft` allows none at the
/// moment, so they are compared field by field, with the names that they have as JSON.
fn other_changes(before: &[Edit], after: &[Edit], names: &Names, renamed: &Renamed) -> Vec<String> {
    let is_other = |edit: &&Edit| !matches!(edit, Edit::AddMilestone { .. } | Edit::AddTask { .. });
    let before = before.iter().filter(is_other);
    let mut left: Vec<_> = before.map(|edit| (edit, renamed.fields(edit))).collect();
    let mut parts = Vec::new();
    for edit in after.iter().filter(is_other) {
        let now = json(edit);
        let found = left.iter().position(|(_, old)| target(old) == target(&now));
        let Some(found) = found else {
            parts.push(names.whole("Added", edit));
            continue;
        };
        let (_, old) = left.remove(found);
        let fields: BTreeSet<_> = [&old, &now]
            .into_iter()
            .filter_map(Value::as_object)
            .flat_map(|fields| fields.keys())
            .collect();
        let lines: Vec<_> = fields
            .into_iter()
            .filter(|name| old[&**name] != now[&**name])
            .map(|name| format!("{name} before: {}\n{name} now: {}", old[name], now[name]))
            .collect();
        if !lines.is_empty() {
            let (kind, of) = target(&now);
            parts.push(format!(
                "## Changed change of the plan: {} of {of}\n\n{}",
                kind.as_str().unwrap_or_default(),
                lines.join("\n")
            ));
        }
    }
    parts.extend(left.iter().map(|(edit, _)| names.whole("Removed", edit)));
    parts
}

/// The kind of an edit, and what it changes.
fn target(fields: &Value) -> (&Value, &Value) {
    let of = ["task", "tasks", "milestone"];
    let of = of.into_iter().find_map(|name| fields.get(name));
    (&fields["edit"], of.unwrap_or(&Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(key: &str, title: &str, text: &str, depends_on: &[&str]) -> Edit {
        Edit::AddTask {
            key: key.into(),
            milestone: Some(Reference::Key("m".into())),
            title: title.into(),
            description: text.into(),
            depends_on: depends_on
                .iter()
                .map(|key| Reference::Key((*key).into()))
                .collect(),
        }
    }

    #[test]
    fn a_comparison_shows_only_what_changed() {
        let milestone = Edit::AddMilestone {
            key: "m".into(),
            title: "First".into(),
            goal: "Kept goal".into(),
        };
        let update = |title: &str| Edit::UpdateTask {
            task: Reference::Id(7),
            title: Some(title.into()),
            description: Some("Kept".into()),
            milestone: None,
        };
        let before = [
            milestone.clone(),
            task("rails", "Lay rails", "Of steel", &[]),
            task("trains", "Buy trains", "Two", &["rails"]),
            task("paint", "Paint", "Red", &["rails"]),
            task("bell", "Hang a bell", "Loud", &[]),
            update("Old"),
        ];
        let after = [
            milestone,
            // Only its key changed, also where others depend on it.
            task("track", "Lay rails", "Of steel", &[]),
            task("trains", "Buy new trains", "Three", &["track"]),
            task("paint", "Paint", "Red", &["trains"]),
            task("test", "Test", "Everything", &["trains"]),
            update("New"),
        ];
        let graph = Graph::default();
        let expected = [
            "## Changed task track: Lay rails\nKey before: rails",
            "## Changed task trains: Buy new trains\nTitle before: Buy trains\n\n\
             ### Text before\n\nTwo\n\n### Text now\n\nThree",
            "## Changed task paint: Paint\nNo longer depends on: track (new)\n\
             Now also depends on: trains (new)",
            "## Added task test: Test\nMilestone: m (new)\nDepends on: trains (new)\n\nEverything",
            "## Removed task bell: Hang a bell\nMilestone: m (new)\n\nLoud",
            "## Changed change of the plan: update_task of 7\n\n\
             title before: \"Old\"\ntitle now: \"New\"",
        ];
        assert_eq!(compare(&before, &after, &graph), expected);
        assert!(compare(&after, &after, &graph).is_empty());
    }
}
