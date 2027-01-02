use super::entries::{App, Entry, read};
use std::path::{Path, PathBuf};

const FILE: &str = include_str!("../texts.json");

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Adds the code in a directory, without its tests and comments.
fn add_code(directory: &Path, code: &mut String) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if path.is_dir() {
            if name != "tests" {
                add_code(&path, code);
            }
        } else if name.ends_with(".rs") && name != "tests.rs"
            || name.ends_with(".ts")
            || name.ends_with(".tsx")
        {
            let file = std::fs::read_to_string(&path).unwrap();
            let file = file.split("\nmod tests {").next().unwrap();
            for line in file.lines().filter(|line| !line.trim().starts_with("//")) {
                *code += line;
                code.push('\n');
            }
        }
    }
}

/// Whether the code has this as a whole, and not as a part of a longer name.
fn has(code: &str, wanted: &str) -> bool {
    let is_name = |one: char| one.is_alphanumeric() || one == '_';
    code.match_indices(wanted).any(|(start, _)| {
        !code[..start].ends_with(is_name) && !code[start + wanted.len()..].starts_with(is_name)
    })
}

/// How the page names an entry.
fn in_page(entry: &Entry) -> String {
    let Entry {
        group, name, only, ..
    } = entry;
    match only {
        Some(App::Tui) => format!("texts.{group}.{name}.tui"),
        Some(App::Web) => format!("texts.{group}.{name}.web"),
        None => format!("texts.{group}.{name}"),
    }
}

/// The texts of the TUI that the page uses. It reads the whole file, so its compiler allows them.
fn of_the_tui_in_page(entries: &[Entry], web: &str) -> Vec<String> {
    let of_the_tui = entries.iter().filter(|e| e.only == Some(App::Tui));
    of_the_tui
        .map(in_page)
        .filter(|name| has(web, name))
        .collect()
}

/// The entries that the code of their apps does not use, as the file names them.
fn unused(entries: &[Entry], tui: &str, web: &str) -> Vec<String> {
    let is_used = |entry: &&Entry| {
        let Entry { group, name, .. } = entry;
        let rust = format!("{group}::{}", name.to_uppercase());
        let page = in_page(entry);
        let in_tui = || has(tui, &rust);
        let in_web = || has(web, &rust) || has(web, &page);
        match entry.only {
            Some(App::Tui) => in_tui(),
            Some(App::Web) => in_web(),
            None => in_tui() || in_web(),
        }
    };
    let names = entries.iter().filter(|entry| !is_used(entry));
    names
        .map(|entry| match entry.only {
            Some(App::Tui) => format!("{}.{}.tui", entry.group, entry.name),
            Some(App::Web) => format!("{}.{}.web", entry.group, entry.name),
            None => format!("{}.{}", entry.group, entry.name),
        })
        .collect()
}

#[test]
fn every_entry_is_used() {
    let (mut tui, mut web) = (String::new(), String::new());
    add_code(&crates().join("choreographer-tui/src"), &mut tui);
    add_code(&crates().join("choreographer-web/src"), &mut web);
    add_code(&crates().join("choreographer-web/page/src"), &mut web);
    let entries = read(FILE).unwrap();
    let unused = unused(&entries, &tui, &web);
    assert!(
        unused.is_empty(),
        "Nothing uses these entries of texts.json: {}. Remove them, or use them together with \
         their group, as `group::NAME` in Rust and as `texts.group.name` in TypeScript, \
         with `.web` at the end if the entry has it.",
        unused.join(", ")
    );
    let wrong = of_the_tui_in_page(&entries, &web);
    assert!(
        wrong.is_empty(),
        "The page uses texts of the TUI: {wrong:?}"
    );
}

#[test]
fn unused_entries_are_found_in_each_app() {
    let file = r#"{"a": {
        "both": "1",
        "page": "2",
        "none": "3",
        "own": { "tui": "4", "web": "5" },
        "web": { "tui": "6", "web": "7" }
    }}"#;
    let tui = "a::BOTH a::NONE_OF_THEM a::OWN a::WEB";
    let web = "texts.a.page other.a.none texts.a.own.tui texts.a.web.web";
    let entries = read(file).unwrap();
    assert_eq!(unused(&entries, tui, web), ["a.none", "a.own.web"]);
    assert_eq!(of_the_tui_in_page(&entries, web), ["texts.a.own.tui"]);
}

#[test]
fn mistakes_in_the_file_are_named() {
    for (file, expected) in [
        (r#"{"a": {"b": ""}}"#, "`a.b` has no text"),
        (
            r#"{"a": {"b": {"tiu": "c"}}}"#,
            "`a.b.tiu`: an app is `tui` or `web`",
        ),
        (
            r#"{"a": {"B-c": "d"}}"#,
            "`a.B-c`: a name has only a-z, 0-9 and _",
        ),
        (r#"{"b": "c"}"#, "`b` is in no group"),
        (
            r#"{"a": {"b": "c", "b": "d"}}"#,
            "`b` is there twice at line 1 column 20",
        ),
    ] {
        assert_eq!(read(file).unwrap_err(), expected);
    }
}
