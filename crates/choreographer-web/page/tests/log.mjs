// What the page shows of the output of a worker. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { droppedFrom, joined, rowsOf, runningIn } from "../src/log.ts";

const entry = (number, version, state = "worked", run = 7) =>
  ({ id: `${run} ${number}`, said: { type: "line", words: `call ${number}`, result: null, state, images: [] }, version });
/** An answer with the entries from one number to another. */
const answer = (from, to, more = {}) => ({
  entries: Array.from({ length: to - from + 1 }, (_, index) => entry(from + index, 1)),
  changed: [],
  first: "7 0",
  ...more,
});
const shown = (log, open = []) =>
  rowsOf(log, open).map((row) => (row.type === "gap" ? "gap" : `${row.entry.id.split(" ")[1]}${row.isOpen ? " open" : ""}`));

test("an open entry stays open when new output arrives, also when it changes itself", () => {
  let log = joined(undefined, { ...answer(0, 1), entries: [entry(0, 1, "running"), entry(1, 1)] });
  const open = ["7 0", "7 1"];
  assert.deepEqual(shown(log, open), ["0 open", "1 open"]);
  assert.deepEqual(runningIn(log), ["7 0"]);
  const before = log.entries;
  // Neither is among the newest any more. The first one was running, and is read again.
  log = joined(log, answer(2, 4, { changed: [entry(0, 2)] }));
  log = joined(log, answer(1, 4), "7 2");
  assert.deepEqual(shown(log, open), ["0 open", "1 open", "2", "3", "4"]);
  assert.equal(log.entries[0].version, 2);
  assert.equal(log.entries[1], before[1], "it is not drawn again");
  assert.deepEqual(runningIn(log), []);
});

test("a wait that has ended gets its time, also when it is not new any more", () => {
  const wait = (times) => ({ ...entry(0, undefined, null), ...times });
  let log = joined(undefined, { ...answer(0, 0), entries: [wait({ since: 5_000 })] });
  assert.deepEqual(runningIn(log), ["7 0"]);
  log = joined(log, answer(1, 20, { changed: [wait({ took: 3_000 })] }));
  assert.deepEqual([log.entries[0].since, log.entries[0].took], [undefined, 3_000]);
  assert.deepEqual(runningIn(log), []);
});

test("older entries fill the gaps until the beginning", () => {
  let log = joined(undefined, answer(80, 99));
  assert.deepEqual([shown(log)[0], droppedFrom(log)], ["gap", 0]);
  log = joined(log, answer(30, 79), "7 80");
  assert.deepEqual([shown(log)[0], log.entries.length], ["gap", 70]);
  // The page was not visible for some time.
  log = joined(log, answer(140, 159));
  assert.deepEqual(log.gaps, ["7 30", "7 140"]);
  log = joined(log, answer(90, 139), "7 140");
  log = joined(log, answer(3, 29, { first: "7 3" }), "7 30");
  assert.deepEqual(log.gaps, []);
  assert.deepEqual(log.entries.map(({ id }) => id), answer(3, 159).entries.map(({ id }) => id));
  assert.equal(droppedFrom(log), 3);
  // Another agent goes on, so this is history.
  log = joined(log, { entries: [entry(0, 1, "running", 8)], changed: [], first: "8 0" });
  assert.deepEqual(shown(log), ["0"]);
});
