// The number for all projects, and who says it while several connections do. Run by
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

const waits = (...some) => ({
  type: "waiting",
  projects: some.map(([project, count]) => ({ project, name: `shop${project}`, needs: Array(count).fill({}) })),
});
const numberOf = (projects) => projects?.reduce((sum, { needs }) => sum + needs.length, 0);

test("the number is that of all projects, and pulses for each except where the user sees it", () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  assert.equal(waiting.known, undefined);
  waiting.open("inbox");
  waiting.hear(waits([1, 1], [2, 2]), "inbox");
  assert.equal(numberOf(waiting.known), 3);
  // It is in the list itself.
  waiting.hear(waits([1, 1], [2, 3]), "inbox");
  assert.equal(waiting.pulse, 0);

  // To the plan of project 1. Its connection follows in a moment.
  waiting.close("inbox");
  waiting.open("place");
  assert.equal(numberOf(waiting.known), 4);
  waiting.hear(waits([1, 1], [2, 3]), "place");
  mock.timers.tick(1_000);
  assert.equal(numberOf(waiting.known), 4);
  assert.equal(waiting.pulse, 0);
  // Something arrives in the project that is shown, and then in the other one.
  waiting.hear(waits([1, 2], [2, 3]), "place");
  waiting.hear(waits([1, 2], [2, 4]), "place");
  assert.deepEqual([numberOf(waiting.known), waiting.pulse], [6, 2]);

  // The sheet with the projects has its own numbers, and both connections say them.
  waiting.open("sheet");
  waiting.hear(waits([1, 2], [2, 4]), "sheet");
  const before = waiting.pulseOf(2);
  waiting.hear(waits([1, 2], [2, 5]), "sheet");
  waiting.hear(waits([1, 2], [2, 5]), "place");
  assert.deepEqual([waiting.pulseOf(2) - before, waiting.pulse], [1, 2]);
  waiting.lose("sheet");
  waiting.close("sheet");
  assert.equal(numberOf(waiting.known), 7);

  // Without a connection, it is only what was known last.
  waiting.lose("place");
  assert.equal(waiting.known, undefined);
  assert.equal(numberOf(waiting.projects), 7);
});
