// The rows of the tree of files. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

const { columnsOf, parentOf, rowsIn, rowsOf, toggle, treeOf, unfold } = await import("../src/tree.ts");

const treeFrom = (...paths) => treeOf(paths.map((path) => ({ path })));
const shown = (tree, open = []) =>
  rowsOf(tree, new Set(open)).map(({ level, name, kind }) => `${level} ${name}${kind === "folder" ? "/" : ""}`);
const rowAt = (tree, open, path) => rowsOf(tree, open).find((row) => row.path === path);

test("folders come first, and both are sorted by name", () => {
  const tree = treeFrom("B.md", "a10", "a2", "lib/x", "src.rs", "src/b", "src/a/one", "zoo/y");
  assert.deepEqual(shown(tree), ["1 lib/", "1 src/", "1 zoo/", "1 a2", "1 a10", "1 B.md", "1 src.rs"]);
  assert.deepEqual(shown(tree, ["src"]).slice(1, 5), ["1 src/", "2 a/", "2 b", "1 zoo/"]);
  const row = rowAt(tree, new Set(["src"]), "src/b");
  assert.deepEqual([row.parent, row.position, row.count], ["src", 2, 2]);
  assert.deepEqual(shown(treeFrom()), []);
});

test("folders with nothing but a folder share its row", () => {
  const tree = treeFrom("src/main/java/A.java", "src/main/java/B.java", "top");
  assert.deepEqual(shown(tree), ["1 src/main/java/", "1 top"]);
  const open = toggle(new Set(), rowAt(tree, new Set(), "src/main/java"));
  assert.deepEqual(shown(tree, open), ["1 src/main/java/", "2 A.java", "2 B.java", "1 top"]);
  // A new file parts them, and all stay open.
  const parted = treeFrom("src/main/C.java", "src/main/java/A.java", "top");
  assert.deepEqual(shown(parted, open), ["1 src/main/", "2 java/", "3 A.java", "2 C.java", "1 top"]);
  assert.equal(toggle(open, rowAt(tree, open, "src/main/java")).size, 0);
});

test("a path opens all folders down to it", () => {
  const tree = treeFrom("a/b/c/x", "a/b/y", "a/z");
  assert.deepEqual([...unfold(tree, new Set(), "a/b")], ["a", "a/b"]);
  assert.equal(unfold(tree, new Set(["a", "a/b"]), "a/b"), undefined);
  for (const path of ["", "a/none", "a/z", "../a", "/a"]) assert.equal(unfold(tree, new Set(), path), undefined);
  // In the middle of a row.
  assert.deepEqual(shown(treeFrom("a/b/x"), unfold(treeFrom("a/b/x"), new Set(), "a")), ["1 a/b/", "2 x"]);
});

test("names can contain anything", () => {
  const names = ["__proto__/constructor", "with space /#&%?", '"quotes"', "*", "é/ü", "back\\slash"];
  const tree = treeFrom(...names);
  const open = new Set(names.map(parentOf));
  const files = rowsOf(tree, open).filter(({ kind }) => kind === "file");
  assert.deepEqual(files.map(({ path }) => path).sort(), [...names].sort());
  // Another text to show, and the path stays.
  const [folder, file] = rowsOf(treeOf([{ path: "a\nb/c\r", shown: "a<U+000A>b/c<U+000D>" }]), new Set(["a\nb"]));
  assert.deepEqual([folder.path, folder.name], ["a\nb", "a<U+000A>b"]);
  assert.deepEqual([file.path, file.name], ["a\nb/c\r", "c<U+000D>"]);
  // Two that became the same text.
  const keys = rowsOf(treeFrom("\ufffd", "\ufffd"), new Set()).map(({ key }) => key);
  assert.equal(new Set(keys).size, 2);
});

const columns = (tree, folder, file) =>
  columnsOf(tree, folder, file).map(({ folder, name, selected }) => [folder.path, name, selected]);

test("there is a column for each folder down to the open one", () => {
  const tree = treeFrom("a/b/c/x", "a/b/y", "a/z", "top");
  assert.deepEqual(columns(tree), [["", "", undefined]]);
  assert.deepEqual(columns(tree, "a/b"), [["", "", "a"], ["a", "a", "a/b"], ["a/b", "b", undefined]]);
  assert.deepEqual(rowsIn(columnsOf(tree, "a")[1].folder).map(({ name, level }) => `${level} ${name}`), ["1 b", "1 z"]);
  // An open file is marked in the column of its folder.
  assert.deepEqual(columns(tree, undefined, "a/z"), [["", "", "a"], ["a", "a", "a/z"]]);
  assert.deepEqual(columns(tree, undefined, "top"), [["", "", "top"]]);
  // What is gone leaves the folders around it.
  assert.deepEqual(columns(tree, "a/none/c"), [["", "", "a"], ["a", "a", undefined]]);
  assert.deepEqual(columns(tree, "ab"), [["", "", undefined]]);
});

test("folders in one row share a column, and both views open the same place", () => {
  const tree = treeFrom("src/main/java/A.java", "top");
  const all = [["", "", "src/main/java"], ["src/main/java", "src/main/java", undefined]];
  for (const folder of ["src", "src/main", "src/main/java"]) {
    assert.deepEqual(columns(tree, folder), all);
    // The tree opens the folder of the last column.
    assert.ok(unfold(tree, new Set(), folder).has("src/main/java"));
  }
  assert.deepEqual(columns(tree, "src/none"), all);
});
