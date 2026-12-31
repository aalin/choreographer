// The shape of the pill in the bar. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { pulled, sent } from "../src/pill.ts";

const near = (one, other) => assert.ok(Math.abs(one - other) < 0.001, `${one} is not ${other}`);

test("the pill has its own shape at each place, and never jumps when something else moves it", () => {
  const finger = pulled(1, 0);
  for (const place of [0, 1, 2]) near(finger(place), 0);
  assert.ok(finger(1.5) > 0.2);

  // The finger leaves it in the middle, a tap sends it far away, and a finger catches it there.
  const back = sent(1.4, 1, finger(1.4));
  near(back(1.4), finger(1.4));
  near(back(1), 0);
  const far = sent(1.4, 4, finger(1.4));
  near(far(1.4), finger(1.4));
  assert.ok(far(3) > 0);
  near(far(4), 0);
  const caught = pulled(2.7, far(2.7));
  near(caught(2.7), far(2.7));
  near(caught(2), 0);
});
