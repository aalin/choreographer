import assert from "node:assert/strict";
import test from "node:test";
import { arrange } from "../try/sheets.mjs";
import { EXAMPLE, readSteps } from "../try/steps.mjs";

const read = (line) => {
  const { step, line: _, source, ...rest } = readSteps(line)[0];
  return [step, rest];
};

test("steps are read", () => {
  assert.equal(readSteps(EXAMPLE).length, EXAMPLE.split("\n").length);
  assert.deepEqual(read('tap button "Say \\"hi\\"" nth 2'), ["tap", { element: { role: "button", text: 'Say "hi"', nth: 2 } }]);
  assert.deepEqual(read("wait gone dialog within 3"), ["wait", { isGone: true, element: { role: "dialog" }, seconds: 3 }]);
  assert.deepEqual(read("swipe left 200 from 5 300"), ["swipe", { direction: "left", distance: 200, speed: 800, from: [5, 300] }]);
  assert.deepEqual(read('picture card of css ".a > b"'), ["picture", { name: "card", element: { css: ".a > b" } }]);
  assert.deepEqual(read("key Meta+a"), ["key", { key: "a", modifiers: ["Meta"] }]);
  // The name of a picture must not hide what the step is.
  assert.equal(read("picture open")[0], "picture");
});

test("steps cannot leave the page or choose a file", () => {
  for (const line of ["open http://example.com", "open //example.com", "open javascript:alert(1)", "open /api/live"]) {
    assert.throws(() => readSteps(line), /a place is/);
  }
  assert.throws(() => readSteps("picture ../../x"), /a name has only/);
  assert.throws(() => readSteps("constructor"), /There are: open, reload/);
  assert.throws(() => readSteps('tap "a" "b"'), /too much/);
  assert.throws(() => readSteps('list\n\ntap "a'), /line 3/);
});

test("joined pictures stay below the largest size and do not overlap", () => {
  const phone = (group) => ({ width: 412, height: 915, group });
  const sheets = arrange([...Array(7).fill(phone("light")), { width: 915, height: 412, group: "light" }, ...Array(3).fill(phone("dark"))]);
  assert.equal(sheets.flatMap(({ places }) => places).length, 11);
  for (const { width, height, places } of sheets) {
    assert.ok(width <= 1560 && height <= 1560, `${width} x ${height}`);
    for (const one of places) {
      assert.ok(one.left + one.width <= width && one.top + one.height <= height);
      for (const other of places) {
        const isBeside = one.left + one.width <= other.left || other.left + other.width <= one.left;
        const isBelow = one.top + one.height <= other.top || other.top + other.height <= one.top;
        assert.ok(one === other || isBeside || isBelow);
      }
    }
  }
});
