// When something looks old while the page connects, and when its connection is lost. Run by
// `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { afterEach, beforeEach, mock, test } from "node:test";

// What is only there in the browser or its bundle: the document, Preact and imports without an ending.
globalThis.document = { visibilityState: "visible", addEventListener() {} };
registerHooks({
  resolve(name, context, next) {
    if (name === "preact/hooks") {
      const url = "data:text/javascript,export const useLayoutEffect = null, useReducer = null;";
      return { url, shortCircuit: true };
    }
    return next(/^\.\/[a-z-]+$/.test(name) ? `${name}.ts` : name, context);
  },
});
const { Aging } = await import("../src/aging.ts");
const { waiting } = await import("../src/waiting.ts");

beforeEach(() => mock.timers.enable({ apis: ["setTimeout", "Date"] }));
afterEach(() => mock.timers.reset());
const pass = (time) => mock.timers.tick(time);

test("a short time of connecting does not show, and a long one does", () => {
  const aging = new Aging();
  // A long swipe does not count.
  aging.tell("away");
  pass(10_000);
  aging.tell("connecting");
  pass(1_900);
  assert.equal(aging.isOld, false);
  aging.tell("current");
  pass(10_000);
  assert.equal(aging.isOld, false);

  aging.tell("connecting");
  pass(2_000);
  assert.equal(aging.isOld, true);
  aging.tell("current");
  assert.equal(aging.isOld, false);

  // Nothing happens after the user has left.
  aging.tell("connecting");
  pass(1_000);
  aging.tell("away");
  pass(10_000);
  assert.equal(aging.isOld, false);
});

test("a lost connection shows at once, until it is current again", () => {
  const aging = new Aging();
  aging.tell("current");
  aging.tell("lost");
  assert.equal(aging.isOld, true);
  for (const phase of ["connecting", "away", "connecting"]) {
    aging.tell(phase);
    assert.equal(aging.isOld, true);
  }
  aging.tell("current");
  assert.equal(aging.isOld, false);
});

test("the numbers follow the same rule, whoever says them", () => {
  const says = (source) => waiting.hear({ type: "waiting", projects: [] }, source);
  waiting.open("inbox");
  says("inbox");
  // To the plan. Both moments in `waiting.ts` are over after 2 seconds, counted from the arrival.
  waiting.close("inbox");
  waiting.open("place");
  pass(1_900);
  assert.deepEqual([waiting.isCurrent, waiting.isOld], [false, false]);
  pass(100);
  assert.equal(waiting.isOld, true);
  says("place");
  assert.equal(waiting.isOld, false);

  // After the phone was asleep.
  waiting.reconnect("place");
  assert.deepEqual([waiting.isCurrent, waiting.isOld], [false, false]);
  says("place");
  waiting.lose("place");
  assert.deepEqual([waiting.isOld, waiting.isLost], [true, true]);
  waiting.reconnect("place");
  assert.equal(waiting.isOld, true);
  says("place");
  assert.deepEqual([waiting.isOld, waiting.isLost], [false, false]);

  // The daemon ends. The server still says the last numbers.
  waiting.setProblem("place", true);
  says("place");
  assert.deepEqual([waiting.isCurrent, waiting.isOld], [true, true]);
  waiting.setProblem("place", false);
  assert.equal(waiting.isOld, false);
});
