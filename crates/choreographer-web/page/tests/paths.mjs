// Which texts are paths of files. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

const { canHavePath, knownFilesOf, piecesIn, targetOf } = await import("../src/paths.ts");

const ROOTS = { projects: ["/home/ann/shop/"], worktrees: ["/home/ann/.local/worktrees/1/"] };
const FILES = ["LICENSE", "README.md", "src/orders.rs", "src/mod.rs", "tests/mod.rs", "docs/a b.md", "docs/x:7"]
  .map((path) => ({ path }));
const known = knownFilesOf([...FILES, { path: "vendor/lib", kind: "submodule" }], 0, ROOTS);

test("a path can name a line or several", () => {
  const file = "src/orders.rs";
  for (const [text, expected] of [
    ["src/orders.rs", { file }],
    ["src/orders.rs:12", { file, line: 12 }],
    ["src/orders.rs:12:5", { file, line: 12 }],
    ["src/orders.rs:12-20", { file, line: 12, lastLine: 20 }],
    ["src/orders.rs:12-3", { file, line: 12 }],
    ["orders.rs:3", { file, line: 3 }],
    ["docs/a b.md", { file: "docs/a b.md" }],
    // It is the whole name.
    ["docs/x:7", { file: "docs/x:7" }],
    ["/home/ann/shop/src/orders.rs:2", { file, line: 2 }],
    ["/home/ann/.local/worktrees/1/planner/README.md", { file: "README.md" }],
  ]) assert.deepEqual(targetOf(text, known), expected, text);
});

test("only a file that exists is a path, and a name that two have is none", () => {
  for (const text of [
    "", "src", "src/", "src/gone.rs", "src/orders.rs:0", "src/orders.rs:x", "orders", "mod.rs", "vendor/lib",
    "/src/orders.rs", "/home/ann/other/src/orders.rs", "/home/ann/.local/worktrees/1/README.md", "cat src/orders.rs",
  ]) assert.equal(targetOf(text, known), undefined, text);
  assert.deepEqual(targetOf("src/mod.rs", known), { file: "src/mod.rs" });
  // Another `orders.rs` can be among the files that are missing.
  const part = knownFilesOf(FILES, 5, ROOTS);
  assert.equal(targetOf("orders.rs", part), undefined);
  assert.deepEqual(targetOf("src/orders.rs", part), { file: "src/orders.rs" });
});

test("a sentence keeps all of its letters, and only its paths have a target", () => {
  const text = "See (src/orders.rs:12), README.md.\nThe LICENSE and/or src/gone.rs... stay.";
  const pieces = piecesIn(text, known);
  assert.equal(pieces.map(({ text }) => text).join(""), text);
  assert.deepEqual(pieces.filter(({ target }) => target), [
    { text: "src/orders.rs:12", target: { file: "src/orders.rs", line: 12 } },
    { text: "README.md", target: { file: "README.md" } },
  ]);
  assert.deepEqual([text, "It works. Really.", "Done."].map(canHavePath), [true, false, false]);
});
