// The list of what connected agents decided. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { joined, markRead, upTo } from "../src/decisions.ts";

const list = (ids, has_more = false) => ({ entries: ids.map((id) => ({ id, is_read: false })), has_more });
const ids = ({ entries }) => entries.map(({ id }) => id);

test("one that has just arrived waits, and marking all leaves it unread", () => {
  const now = joined(list([5, 4]), list([6, 5, 4]));
  const [shown, waiting] = upTo(now, 5);
  assert.deepEqual([ids({ entries: shown }), waiting], [[5, 4], 1]);
  const { entries } = markRead(now, shown[0].id, true);
  assert.deepEqual(entries.map(({ is_read }) => is_read), [false, true, true]);
  assert.deepEqual(markRead(now, 5, false).entries.map(({ is_read }) => is_read), [false, true, false]);
});

test("older ones follow until the first one is there, also after the newest were read again", () => {
  let all = joined(list([9, 8], true), list([7, 6], true));
  all = joined(all, list([10, 9], true));
  assert.deepEqual([ids(all), all.has_more], [[10, 9, 8, 7, 6], true]);
  all = joined(all, list([5]));
  assert.deepEqual([ids(all), all.has_more], [[10, 9, 8, 7, 6, 5], false]);
  assert.equal(joined(all, list([10, 9], true)).has_more, false);
  assert.equal(joined(list([2], true), list([])).has_more, false);
});
