// What counts as code while the user writes. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { blocksOf, codeIn, withCode } from "../src/code.ts";

const found = (text) => codeIn(text).map(([start, end]) => text.slice(start, end));

test("code is found as in Markdown, with its backticks", () => {
  for (const [text, ...code] of [
    ["Rename `save` to `store`.", "`save`", "`store`"],
    ["not `closed", ],
    ["🙂 ``a ` b`` `c", "``a ` b``"],
    ["\\`a` and `b\\`", "` and `"],
    ["over `two\nlines` but `not\n\nthree`", "`two\nlines`"],
    ["- a `b\n- c` d"],
    ["\t`a`\n", "`a`"],
    ["a\n```rust\nfn b() {}\n\n```\nc `d`", "```rust\nfn b() {}\n\n```", "`d`"],
    ["a\n```\nnot closed `yet`", "```\nnot closed `yet`"],
    ["1. a\n   ```\n   b\n   ```\n2. c", "```\n   b\n   ```"],
    ["a\n\n\tb\n\nc", "b"],
  ]) {
    assert.deepEqual(found(text), code, text);
  }
});

test("a message on its way has its code, its paragraphs and its line breaks", () => {
  const text = (text) => ({ type: "text", text });
  const code = (text) => ({ type: "code", text });
  assert.deepEqual(blocksOf("Do `` a`b ``:  \n  now\n\n- c \\*\n- d\n```sh\n  e\n```\n"), [
    { type: "paragraph", content: [text("Do "), code("a`b"), text(":\nnow")] },
    { type: "paragraph", content: [text("- c *\n- d")] },
    { type: "code", text: "  e" },
  ]);
});

test("the path of a file is put behind what is written, as code", () => {
  for (const [text, expected] of [
    ["", "`src/a.rs:12`"],
    ["Look at", "Look at `src/a.rs:12`"],
    ["Look at ", "Look at `src/a.rs:12`"],
    ["Look at:\n", "Look at:\n`src/a.rs:12`"],
    ["`b.rs`", "`b.rs` `src/a.rs:12`"],
  ]) {
    assert.equal(withCode(text, "src/a.rs:12"), expected);
    assert.equal(found(expected).at(-1), "`src/a.rs:12`");
  }
  assert.deepEqual(blocksOf(withCode("", "`a``b")), [
    { type: "paragraph", content: [{ type: "code", text: "`a``b" }] },
  ]);
});
