// Stopping the architect. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { stepOf } from "../src/stopping.ts";

test("the question before stopping is only about the question to the architect that the user saw", () => {
  const asks = { since: 70, step: "asks", at: 75 };
  assert.equal(stepOf(undefined, 70), undefined);
  assert.equal(stepOf(asks, 70), "asks");
  // The answer has arrived, and perhaps the agent asks something else already.
  assert.equal(stepOf(asks, null), "ended");
  assert.equal(stepOf(asks, 90), "ended");
  // What was stopped has not ended by itself.
  for (const step of ["sends", "stops"]) {
    assert.equal(stepOf({ since: 70, step }, 70), step);
    assert.equal(stepOf({ since: 70, step }, null), undefined);
    assert.equal(stepOf({ since: 70, step }, 90), undefined);
  }
});
