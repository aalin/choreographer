// Run with `node --test crates/choreographer-web/page/tests/*.mjs`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { hasNew, seenWith, waitingIdeas } from "../src/answers.ts";
import { foundIdeas, titleOf } from "../src/arrived.ts";

const told = (key, text, change) => ({ key, text, images: [], at: 0, after: 4, phase: "unknown", ...change });

test("an idea whose answer was lost is found again, so that nobody starts it twice", () => {
  const ideas = [{ id: 3, title: "Same" }, { id: 5, title: "Same" }, { id: 6, title: "Same" }, { id: 7, title: "Other" }];
  const [first, second, third] = [told(1, "\n Same \nmore"), told(2, "Same"), told(3, "Same")];
  // The one from before is not meant, and each message has begun an idea of its own.
  assert.deepEqual(foundIdeas(ideas, [first, second, third]), [[first, 5], [second, 6]]);
  // It is still on its way, or the server has refused it.
  assert.deepEqual(foundIdeas(ideas, [told(1, "Same", { phase: "sending" }), told(2, "Same", { phase: "failed" })]), []);
});

test("titles are those of the daemon", () => {
  assert.equal(titleOf({ text: "ä".repeat(80), images: [] }), "ä".repeat(80));
  assert.equal(titleOf({ text: `${"😀".repeat(79)} end`, images: [] }), `${"😀".repeat(79)}…`);
  assert.equal(titleOf({ text: " \n", images: [{ name: "map.png" }] }), "map.png");
});

test("only an answer that comes later is new, until the user sees it", () => {
  const idea = { id: 6, status: "open", changed_at: 10, answered_at: 10 };
  const seen = seenWith([idea], {});
  assert.ok(!hasNew(idea, seen));
  const answered = { ...idea, answered_at: 20 };
  assert.equal(seenWith([answered], seen), seen);
  assert.ok(hasNew(answered, seen));
  assert.ok(!hasNew({ ...answered, status: "closed" }, seen));
  assert.ok(!hasNew(answered, seenWith([answered], seen, 6)));
});

test("an idea whose architect is asked only waits for the user if it has a question", () => {
  const idea = { id: 6, status: "asks_architect", changed_at: 20, answered_at: 20, waits: false };
  assert.equal(waitingIdeas([idea], { 6: 10 }), 0);
  assert.equal(waitingIdeas([{ ...idea, status: "open" }], { 6: 10 }), 1);
  assert.equal(waitingIdeas([{ ...idea, waits: true }], { 6: 10 }), 1);
});
