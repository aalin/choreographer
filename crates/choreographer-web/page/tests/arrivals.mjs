// When the numbers of other projects pulse. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { Seen } from "../src/arrivals.ts";

test("only a decision that has arrived since the last look is new", () => {
  const seen = new Seen();
  const hear = (...counts) => {
    const now = new Map(counts);
    seen.hear(now);
    return now;
  };
  // What was there when the page was loaded, or when a project was opened.
  assert.deepEqual(seen.look(hear([1, 2])), []);
  assert.deepEqual(seen.look(hear([1, 2], [2, 4])), []);
  assert.deepEqual(seen.look(hear([1, 3], [2, 4])), [1]);
  assert.deepEqual(seen.look(hear([1, 1], [2, 4])), []);
  // The daemon was gone.
  hear();
  assert.deepEqual(seen.look(hear([1, 1], [2, 4])), []);
  // One was decided and another one has come, and one that came is decided already.
  hear([1, 0], [2, 5]);
  assert.deepEqual(seen.look(hear([1, 1], [2, 4])), [1]);
});
