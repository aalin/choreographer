// Which notifications are closed. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isOver } from "../src/over.ts";

test("only a notification about something that is certainly decided is closed", () => {
  const review = { project: 1, address: "#project=1&inbox&review=14" };
  const inbox = { project: 1 };
  const nobody = new Set();
  const open = (...waiting) => new Map([[1, waiting], [2, []]]);
  assert.equal(isOver(review, open(review.address), nobody), false);
  assert.equal(isOver(review, open("#project=1&inbox&review=15"), nobody), true);
  // The user has seen everything that it is about, or nothing of it waits. A note has no address.
  assert.equal(isOver(inbox, open(undefined), new Set([2])), false);
  assert.equal(isOver(inbox, open(undefined), new Set([1, 2])), true);
  assert.equal(isOver(inbox, open(), nobody), true);

  // Of a project that is not open, or without a connection, nothing is known.
  for (const target of [review, inbox]) {
    assert.equal(isOver(target, new Map([[2, []]]), new Set([2])), false);
    assert.equal(isOver(target, undefined, nobody), false);
  }
  // A test.
  assert.equal(isOver({}, open(), new Set([1])), false);
});
