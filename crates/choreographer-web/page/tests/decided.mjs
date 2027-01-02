// What the user leaves to the architect in the Inbox. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";

// Preact is only there in the bundle.
registerHooks({
  resolve(name, context, next) {
    if (name !== "preact/hooks") return next(name, context);
    return { url: "data:text/javascript,export const useEffect = null, useState = null;", shortCircuit: true };
  },
});
const { follow, handedCard, waitsForUser } = await import("../src/decided.ts");

const need = (since) => ({ words: "Question", title: "Which?", about: { type: "question", work: 4, id: 7 }, since });
const project = (needs, with_architect) => [{ project: 1, name: "shop", needs, with_architect }];
const item = { key: "1 a", project: 1, name: "shop", need: need(5) };

test("what the architect has stays in the Inbox, does not count, and says what came of it", () => {
  const sent = [{ item, index: 0, isThere: false }];
  // The server has not said it yet.
  assert.equal(follow(sent, project([need(5)], [])), sent);

  const deciding = project([], [need(9)]);
  const there = follow(sent, deciding);
  assert.equal(there[0].isThere, true);
  assert.equal(follow(there, deciding), there);
  const card = handedCard(item, deciding);
  assert.equal(card.architectSince, 9);
  assert.equal(waitsForUser(card), false);

  // It was taken back, or is left to the user: a normal card again.
  assert.deepEqual(follow(there, project([need(5)], [])), []);

  const over = project([], []);
  assert.equal(follow(there, over), there);
  assert.equal(handedCard(item, over).wasHanded, true);
  // Without a connection, nobody knows that.
  assert.equal(handedCard(item, []).wasHanded, undefined);
});
