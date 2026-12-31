// Which notifications are closed. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isOver } from "../src/over.ts";

test("only a notification about something that is certainly decided is closed", () => {
  const review = { project: 1, address: "#project=1&review=14" };
  const project = { project: 1, address: "#project=1" };
  const here = (...waiting) => ({ project: 1, waiting });
  assert.equal(isOver(review, here(review.address), new Map([[1, 1]])), false);
  assert.equal(isOver(review, here("#project=1&review=15"), new Map([[1, 1]])), true);
  // The user sees everything that it is about.
  assert.equal(isOver(project, here(review.address), new Map([[1, 1]])), true);

  // Of a project that is not shown, only the number is known.
  const other = { project: 2, waiting: [] };
  for (const target of [review, project]) {
    assert.equal(isOver(target, other, new Map([[1, 0], [2, 0]])), true);
    assert.equal(isOver(target, undefined, new Map([[1, 1]])), false);
    assert.equal(isOver(target, other, new Map([[2, 0]])), false);
    assert.equal(isOver(target, undefined, undefined), false);
  }
  // A test.
  assert.equal(isOver({ address: "/" }, here(), new Map([[1, 0]])), false);
});
