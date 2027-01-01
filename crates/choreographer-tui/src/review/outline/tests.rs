use super::*;
use choreographer_core::assignment::{AssignmentId, Review};

/// The diff of a file with one line around each change, and both versions of it. Each line begins
/// with its sign.
pub fn change(path: &str, lines: &str) -> (String, FileVersions) {
    let lines: Vec<_> = lines.lines().map(|line| line.split_at(1)).collect();
    let is_changed = |index: usize| lines.get(index).is_some_and(|(sign, _)| *sign != " ");
    let is_shown =
        |index| is_changed(index) || is_changed(index + 1) || index > 0 && is_changed(index - 1);
    let mut diff = format!("diff --git a/{path} b/{path}\n");
    let (mut old, mut new) = (Vec::new(), Vec::new());
    let mut index = 0;
    while index < lines.len() {
        let count = (index..lines.len())
            .take_while(|index| is_shown(*index))
            .count();
        let part = &lines[index..index + count.max(1)];
        let kept = |sign| part.iter().filter(|line| line.0 != sign).count();
        if count > 0 {
            // An empty range names the line before it.
            let start = |before: usize, count| before + usize::from(count > 0);
            let (removed, added) = (kept("+"), kept("-"));
            let (from, to) = (start(old.len(), removed), start(new.len(), added));
            diff += &format!("@@ -{from},{removed} +{to},{added} @@\n");
            part.iter()
                .for_each(|(sign, text)| diff += &format!("{sign}{text}\n"));
        }
        old.extend(part.iter().filter(|line| line.0 != "+").map(|line| line.1));
        new.extend(part.iter().filter(|line| line.0 != "-").map(|line| line.1));
        index += part.len();
    }
    let text = |lines: Vec<&str>| (!lines.is_empty()).then(|| lines.join("\n"));
    let versions = FileVersions {
        path: path.into(),
        old: text(old),
        new: text(new),
    };
    (diff, versions)
}

fn reviewing(diff: String, files: &[FileVersions]) -> Reviewing {
    let outline = Outline::new(&diff, files);
    let mut reviewing = Reviewing::new(
        Review {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            checks: Vec::new(),
            diff,
            was_reviewed: false,
        },
        "Done",
        &[],
        &[],
    );
    reviewing.set_outline(outline);
    reviewing
}

/// Each entry with its numbers and the text of its row.
fn listed(reviewing: &Reviewing) -> Vec<String> {
    let entries = reviewing.entries().into_iter();
    let lines = entries.map(|entry| {
        let sign = match entry.change {
            Change::File => "",
            Change::Added => "+ ",
            Change::Changed => "~ ",
            Change::Removed => "- ",
        };
        let row = reviewing.rows[entry.row].text.trim();
        format!(
            "{sign}{} +{} -{}: {row}",
            entry.name, entry.added, entry.removed
        )
    });
    lines.collect()
}

const CHANGE: &str = "+use a::b;
 use c::d;
 
 impl App {
     fn same() {
         1
     }
 
     /// Doc.
     fn changed() {
         1;
-        2;
+        3;
+        4;
     }
+
+    fn added() {}
-    fn removed() {}
 }
 
 fn quiet() {
 }
 
-fn before() {
+fn after() {
     1
 }
 
 struct Order {
-    id: u32,
+    id: u64,
 }";

#[test]
fn each_changed_line_belongs_to_the_innermost_function_or_type() {
    let (diff, versions) = change("a.rs", CHANGE);
    let expected = [
        "a.rs +7 -4: a.rs",
        "~ App::changed +2 -1: 2;",
        "+ App::added +1 -0: fn added() {}",
        "- App::removed +0 -1: fn removed() {}",
        "- before +0 -1: fn before() {",
        "+ after +1 -0: fn after() {",
        "~ Order +1 -1: id: u32,",
    ];
    let known = reviewing(diff.clone(), std::slice::from_ref(&versions));
    // The import and the empty line in the `impl` only count for the file.
    assert_eq!(listed(&known), expected);
    let place = |text: &str| known.rows.iter().position(|row| row.text.trim() == text);
    let function = |text: &str| known.function(place(text).unwrap());
    assert_eq!(function("4;"), Some("App::changed"));
    assert_eq!(function("use a::b;"), None);
    let entries = known.entries();
    assert_eq!(known.entry_at(&entries, place("4;").unwrap()), 1);
    assert_eq!(known.entry_at(&entries, place("use a::b;").unwrap()), 0);

    // Git does not keep the old version of a merge, but the diff has all that is missing.
    let merged = FileVersions {
        old: None,
        ..versions.clone()
    };
    assert_eq!(listed(&reviewing(diff.clone(), &[merged])), expected);
    // Files that do not belong to the diff say nothing.
    let other = FileVersions {
        old: None,
        new: Some("fn other() {}".into()),
        ..versions
    };
    assert_eq!(listed(&reviewing(diff, &[other])), ["a.rs +7 -4: a.rs"]);
}

#[test]
fn new_deleted_and_unknown_files_are_listed() {
    let (new, new_file) = change("new.py", "+import a\n+def one():\n+    pass");
    let (gone, gone_file) = change("gone.rb", "-class A\n-  def one\n-  end\n-end");
    let (other, _) = change("a.txt", " a\n+b");
    let known = reviewing([new, gone, other].concat(), &[new_file, gone_file]);
    let expected = [
        "new.py +3 -0: new.py",
        "+ one +2 -0: def one():",
        "gone.rb +0 -4: gone.rb",
        "- A +0 -2: class A",
        "- A#one +0 -2: def one",
        "a.txt +1 -0: a.txt",
    ];
    assert_eq!(listed(&known), expected);
    // Before the parsing is done, and always if nothing is found.
    assert_eq!(known.files_with_functions(), ["new.py", "gone.rb"]);
}

#[test]
fn the_same_name_in_one_file_is_not_mixed_up() {
    let text = " #[cfg(unix)]
 fn open() {
-    1
+    2
 }
 
-#[cfg(windows)]
-fn open() {
-    1
-}
-
 #[cfg(other)]
 fn open() {
+    3
 }
 
 impl From<A> for App {
     fn from() {
+        1
     }
 }
 impl From<B> for App {
     fn from() {
+        2
     }
 }";
    let (diff, versions) = change("a.rs", text);
    let expected = [
        "a.rs +4 -6: a.rs",
        "~ open (line 2) +1 -1: 1",
        "- open (old line 7) +0 -4: #[cfg(windows)]",
        "~ open (line 7) +1 -0: 3",
        "~ App::from (From<A>) +1 -0: 1",
        "~ App::from (From<B>) +1 -0: 2",
    ];
    assert_eq!(listed(&reviewing(diff, &[versions])), expected);
}

#[test]
fn a_conflict_in_a_merge_is_no_old_version() {
    let text = "-<<<<<<< ours\n fn a() {\n+    1\n }\n->>>>>>> theirs";
    let (diff, mut versions) = change("a.rs", text);
    versions.old = None;
    let expected = ["a.rs +1 -2: a.rs", "~ a +1 -0: 1"];
    assert_eq!(listed(&reviewing(diff, &[versions])), expected);
}
