// Who says how many decisions wait, while the sheet with the projects is above one of them. Run by
// `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { mock, test } from "node:test";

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
const { waiting } = await import("../src/waiting.ts");

const counts = (...some) => ({
  type: "waiting",
  projects: some.map(([project, count]) => ({ project, count })),
  open: some.map(([project]) => project),
});

test("the sheet with the projects does not disturb the numbers of the project below", () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  waiting.arrive(1);
  waiting.hear(counts([1, 1], [2, 0]), "place");
  waiting.openSheet();
  waiting.hear(counts([1, 1], [2, 0]), "sheet");
  // It pulses in the sheet, and only once, although both connections say it.
  waiting.hear(counts([1, 1], [2, 1]), "sheet");
  waiting.hear(counts([1, 1], [2, 1]), "place");
  assert.deepEqual([waiting.pulseOf(2), waiting.pulse], [1, 0]);
  // Its own connection ends, and then the sheet is closed.
  waiting.lose("sheet");
  waiting.closeSheet();
  assert.deepEqual(waiting.besides(1), { number: 1, isCurrent: true });
  // The bar pulses again for what comes now, and not for what was in the sheet.
  waiting.hear(counts([1, 1], [2, 2]), "place");
  assert.deepEqual([waiting.pulseOf(2), waiting.pulse], [1, 1]);

  // A project that is gone says nothing, so only the sheet knows the numbers.
  waiting.arrive(3);
  mock.timers.tick(1_000);
  assert.equal(waiting.known, undefined);
  waiting.openSheet();
  waiting.hear(counts([1, 1]), "sheet");
  assert.equal(waiting.besides(3).isCurrent, true);
  waiting.closeSheet();
  assert.equal(waiting.besides(3).isCurrent, false);
});
