use super::*;
use crate::review::Reviewing;
use choreographer_core::assignment::{AssignmentId, Review};
use choreographer_syntax::Kind as Syntax;

fn reviewing(file: &str, hunks: &str) -> Reviewing {
    let review = Review {
        assignment: AssignmentId(1),
        commit: "abc".into(),
        checks: Vec::new(),
        diff: format!("diff --git a/{file} b/{file}\n{hunks}"),
    };
    Reviewing::new(review, "Done", &[])
}

/// The words with their kinds, in the row with this text.
fn tokens(reviewing: &Reviewing, text: &str) -> Vec<(String, Syntax)> {
    let row = reviewing.rows.iter().position(|row| row.text == text);
    let marks = reviewing.marks(row.unwrap()).unwrap();
    let tokens = marks.tokens.iter();
    tokens
        .map(|token| (text[token.range.clone()].to_owned(), token.kind))
        .collect()
}

fn changed(old: &str, new: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (before, after) = changes(old, new, &mut MAX_PAIRS.clone())?;
    let texts = |text: &str, ranges: Ranges| {
        let ranges = ranges.into_iter();
        ranges.map(|range| text[range].to_owned()).collect()
    };
    Some((texts(old, before), texts(new, after)))
}

#[test]
fn the_old_and_the_new_version_are_parsed_separately() {
    // Together, the string of the old line would go on in the new one.
    let hunks = "@@ -4,3 +4,3 @@\n fn a() {\n-    \"old\n+    \"new\";\n     b(1)";
    let reviewing = reviewing("src/a.rs", hunks);
    let expected = |text: &str, kind| (text.to_owned(), kind);
    assert_eq!(
        tokens(&reviewing, "    \"new\";"),
        [expected("\"new\"", Syntax::String)]
    );
    assert_eq!(
        tokens(&reviewing, "    b(1)"),
        [
            expected("b", Syntax::Function),
            expected("1", Syntax::Literal)
        ]
    );
    assert!(!tokens(&reviewing, "fn a() {").is_empty());
}

#[test]
fn each_file_has_its_language() {
    let hunks = "@@ -0,0 +1,2 @@\n+#!/bin/sh\n+exit 1 # why\n@@ -9,1 +11,1 @@\n-a # old\n+a # new\n\\ No newline at end of file\ndiff --git a/a.txt b/a.txt\n@@ -1 +1 @@\n-if 1\n+if 2";
    let reviewing = reviewing("bin/check", hunks);
    let is_comment = |text: &str| {
        let tokens = tokens(&reviewing, text);
        tokens
            .last()
            .is_some_and(|(_, kind)| *kind == Syntax::Comment)
    };
    assert!(is_comment("exit 1 # why"));
    assert!(is_comment("a # old") && is_comment("a # new"));
    assert_eq!(tokens(&reviewing, "if 2"), []);
    // Rows that are no code have nothing.
    assert_eq!(reviewing.marks(0), None);
    let file = reviewing.rows.iter().position(|row| row.kind == Kind::File);
    assert_eq!(reviewing.marks(file.unwrap()), None);
}

#[test]
fn only_the_words_that_changed_are_marked() {
    let texts = |texts: &[&str]| texts.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
    let expect = |old, new, before: &[&str], after: &[&str]| {
        assert_eq!(changed(old, new), Some((texts(before), texts(after))));
    };
    expect(
        "let total = order.total;",
        "let total = order.price + tax;",
        &["total"],
        &["price + tax"],
    );
    expect(
        "save(größe, 日本)",
        "save(größe, 日本, é\u{301})",
        &[],
        &[", é\u{301}"],
    );
    expect("    return total", "\treturn total", &["    "], &["\t"]);
    // Nothing in common, or only signs.
    assert_eq!(changed("let a = load(id);", "return Err(problem);"), None);
    assert_eq!(changed("}", "});"), None);
    assert_eq!(changed("", "a"), None);
}

#[test]
fn a_removed_line_belongs_to_the_next_similar_one() {
    let hunks = "@@ -1,3 +1,4 @@\n-save(order, 1);\n-something completely different\n-load(order, 1);\n+// A new comment\n+save(order, 2);\n+load(order, 2);\n+nobody knows what this is";
    let reviewing = reviewing("a.txt", hunks);
    let diff = reviewing.rows.iter().enumerate();
    let diff = diff.filter(|(_, row)| [Kind::Added, Kind::Removed].contains(&row.kind));
    let marked = diff.filter_map(|(index, row)| {
        let changed = &reviewing.marks(index)?.changed;
        (!changed.is_empty()).then_some(&*row.text)
    });
    let expected = [
        "save(order, 1);",
        "load(order, 1);",
        "save(order, 2);",
        "load(order, 2);",
    ];
    assert_eq!(marked.collect::<Vec<_>>(), expected);
}

#[test]
fn very_long_parts_and_lines_are_left_out() {
    let line = "+let a = 1;\n";
    let long = line.repeat(MAX_TEXT / 10);
    let hunks = format!(
        "@@ -1,0 +1,{} @@\n{long}@@ -9 +20000 @@\n+let b = 2;",
        MAX_TEXT / 10
    );
    let reviewing = reviewing("a.rs", &hunks);
    assert_eq!(tokens(&reviewing, "let a = 1;"), []);
    assert!(!tokens(&reviewing, "let b = 2;").is_empty());

    let words = "word ".repeat(MAX_LINE / 5 + 1);
    assert_eq!(changed(&words, &format!("{words} more")), None);
    // Many lines that nearly look the same.
    let old = "a b c d e f g h i j k l m n o p q r s t u v w x y z ".repeat(3);
    let mut budget = 10;
    assert_eq!(changes(&old, &old.replace('b', "c"), &mut budget), None);
}
