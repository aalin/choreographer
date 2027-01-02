// The limits that the device has seen last. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";

// What is only there in the browser or its bundle.
globalThis.document = { visibilityState: "visible", addEventListener() {} };
const stored = {};
Object.defineProperties(stored, {
  getItem: { value: (key) => stored[key] ?? null },
  setItem: { value: (key, value) => (stored[key] = value) },
  removeItem: { value: (key) => delete stored[key] },
});
Object.defineProperty(globalThis, "localStorage", { value: stored });
const OTHERS = {
  "./api": "export const isPaired = () => true;",
  "./icons": "export const SIGNS = {};",
  "./status": "export const STATES = {};",
};
registerHooks({
  resolve: (name, context, next) =>
    name in OTHERS ? { url: `data:text/javascript,${OTHERS[name]}`, shortCircuit: true } : next(name, context),
});
/** As after loading the page again. */
let loads = 0;
const load = () => import(`../src/known.ts?${(loads += 1)}`);

const WINDOW = { name: "5h", left: 57, is_reached: false, words: "57% left", level: "good", resets_at: null, reported_at: 1 };

test("the limits are there after loading the page again, until the device is forgotten", async () => {
  const first = await load();
  assert.equal(first.knownLimits(), undefined);
  first.keepLimits([WINDOW, { ...WINDOW, name: "7d", left: null, level: "quiet", resets_at: 2 }]);
  const second = await load();
  assert.equal(second.knownLimits().length, 2);
  assert.deepEqual(second.knownLimits()[0], WINDOW);
  // The button is drawn again only if they change.
  assert.equal(second.knownLimits(), second.knownLimits());
  second.forgetAll();
  assert.equal(second.knownLimits(), undefined);
  assert.equal((await load()).knownLimits(), undefined);
});

test("damaged limits are ignored", async () => {
  for (const windows of [5, [{}], [{ ...WINDOW, left: "57" }], [{ ...WINDOW, level: "other" }], [{ ...WINDOW, resets_at: undefined }]]) {
    stored["known limits"] = JSON.stringify({ windows });
    assert.equal((await load()).knownLimits(), undefined);
  }
  stored["known limits"] = "{";
  assert.equal((await load()).knownLimits(), undefined);
});
