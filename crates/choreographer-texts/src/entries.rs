//! Reads `texts.json`, and writes its entries for Rust. Only for the build script and the tests.

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};
use std::fmt::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    Tui,
    Web,
}

#[derive(Debug)]
pub struct Entry {
    pub group: String,
    pub name: String,
    /// Nothing if both apps have it.
    pub only: Option<App>,
    text: String,
}

/// What a name in the file stands for.
enum Node {
    Text(String),
    Names(Vec<(String, Node)>),
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

/// Refuses a name that is there twice, which can happen in a merge. Other readers of JSON, also
/// that of the page, would silently take the last one.
struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a text or names with texts")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Node, E> {
        Ok(Node::Text(text.to_owned()))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut names: Vec<(String, Node)> = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            if names.iter().any(|(other, _)| *other == name) {
                return Err(Error::custom(format!("`{name}` is there twice")));
            }
            names.push((name, map.next_value()?));
        }
        Ok(Node::Names(names))
    }
}

/// All entries, in the order of the file. An entry with a text for each app is there twice.
pub fn read(file: &str) -> Result<Vec<Entry>, String> {
    let Node::Names(groups) = serde_json::from_str(file).map_err(|error| error.to_string())? else {
        return Err("the file has no groups".into());
    };
    let mut entries = Vec::new();
    for (group, names) in groups {
        let Node::Names(names) = names else {
            return Err(format!("`{group}` is in no group"));
        };
        check_name(&group, &group)?;
        for (name, value) in names {
            let full = format!("{group}.{name}");
            check_name(&name, &full)?;
            let texts = match value {
                Node::Names(apps) if !apps.is_empty() => apps
                    .into_iter()
                    .map(|(app, text)| match app.as_str() {
                        "tui" => Ok((Some(App::Tui), text)),
                        "web" => Ok((Some(App::Web), text)),
                        _ => Err(format!("`{full}.{app}`: an app is `tui` or `web`")),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                text => vec![(None, text)],
            };
            for (only, text) in texts {
                let text = match text {
                    Node::Text(text) if !text.trim().is_empty() => text,
                    _ => return Err(format!("`{full}` has no text")),
                };
                entries.push(Entry {
                    group: group.clone(),
                    name: name.clone(),
                    only,
                    text,
                });
            }
        }
    }
    Ok(entries)
}

/// The same name has to work in both languages.
fn check_name(name: &str, full: &str) -> Result<(), String> {
    let is_plain = name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '_');
    match is_plain {
        true => Ok(()),
        false => Err(format!("`{full}`: a name has only a-z, 0-9 and _")),
    }
}

/// The groups of one app with their entries.
fn groups(entries: &[Entry], app: App) -> Vec<Vec<&Entry>> {
    let mut groups: Vec<Vec<&Entry>> = Vec::new();
    for entry in entries {
        if entry.only.is_some_and(|only| only != app) {
            continue;
        }
        match groups.last_mut() {
            Some(group) if group[0].group == entry.group => group.push(entry),
            _ => groups.push(vec![entry]),
        }
    }
    groups
}

/// Only the build script needs it.
#[allow(dead_code)]
pub fn rust(entries: &[Entry]) -> String {
    let mut code = String::new();
    for (app, about) in [(App::Tui, "the TUI"), (App::Web, "the web page")] {
        let module = format!("{app:?}").to_lowercase();
        writeln!(code, "/// The texts of {about}.\npub mod {module} {{").unwrap();
        for group in groups(entries, app) {
            writeln!(code, "pub mod {} {{", group[0].group).unwrap();
            for Entry { name, text, .. } in group {
                let name = name.to_uppercase();
                writeln!(code, "pub const {name}: &str = {text:?};").unwrap();
            }
            code += "}\n";
        }
        code += "}\n";
    }
    code
}
