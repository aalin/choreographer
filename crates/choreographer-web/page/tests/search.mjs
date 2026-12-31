// The search for files. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

const { marksIn, piecesOf, search, searchableOf, wordsIn } = await import("../src/search.ts");

const filesFrom = (...paths) => searchableOf(paths.map((path) => ({ path })));
const found = (text, ...paths) => search(filesFrom(...paths), wordsIn(text)).map(({ path }) => path);
/** With brackets around what is marked. */
const marked = (text, path) => {
  const [file] = filesFrom(path);
  return piecesOf(path, 0, marksIn(file, wordsIn(text)))
    .map(({ text, isMarked }) => (isMarked ? `[${text}]` : text)).join("");
};

test("names come before folders, then shorter paths", () => {
  assert.deepEqual(
    found("app", "app/x", "app/a/long", "lib/none", "src/deep/app.ts", "src/app.ts", "z/app.ts"),
    ["z/app.ts", "src/app.ts", "src/deep/app.ts", "app/x", "app/a/long"],
  );
  // The more words are in the name, the better.
  assert.deepEqual(found("web app", "web/app/x", "web/app.ts", "src/long/web-app.ts"), [
    "src/long/web-app.ts", "web/app.ts", "web/app/x",
  ]);
  assert.deepEqual(found("b/x", "a/b/x/y", "a/long/b/x.ts"), ["a/long/b/x.ts", "a/b/x/y"]);
});

test("all words must occur, in any order", () => {
  const paths = ["src/tree.ts", "src/files.tsx", "tests/tree.mjs"];
  assert.deepEqual(found("tree src", ...paths), ["src/tree.ts"]);
  assert.deepEqual(found("  src   tree ", ...paths), ["src/tree.ts"]);
  assert.deepEqual(found("tree none", ...paths), []);
});

test("upper and lower case do not matter", () => {
  assert.deepEqual(found("readme", "README.md"), ["README.md"]);
  assert.deepEqual(found("ÄRGER", "docs/ärger.md"), ["docs/ärger.md"]);
  // This letter is longer in lower case, and must not move the marks.
  assert.equal(marked("MD", "İİ/a.md"), "İİ/a.[md]");
});

test("each word is marked once, in the name if possible", () => {
  assert.equal(marked("app src", "src/app/app.ts"), "[src]/app/[app].ts");
  assert.equal(marked("page/fi iles", "page/files.tsx"), "[page/files].tsx");
  const [file] = filesFrom("src/app.ts");
  const marks = marksIn(file, wordsIn("c/a"));
  assert.deepEqual(piecesOf("app.ts", 4, marks), [{ text: "a", isMarked: true }, { text: "pp.ts", isMarked: false }]);
  assert.deepEqual(piecesOf("src", 0, marks).at(-1), { text: "c", isMarked: true });
});
