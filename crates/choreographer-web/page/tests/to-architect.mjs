// Messages to the architect. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { foundIdeas, notIn } from "../src/arrived.ts";
import { questionIn, refusalOf } from "../src/to-architect.ts";

test("only the whole word at the beginning is the prefix, as in `to_architect.rs`", () => {
  for (const [text, expected] of [
    ["@architect Is this good?", "Is this good?"],
    [" @Architect\n\nIs\nthis good? ", "Is\nthis good?"],
    ["@ARCHITECT: why?", "why?"],
    ["@architect: why?", "why?"],
    ["@architect", ""],
    ["@architect @architect?", "@architect?"],
    ["@architects are expensive", undefined],
    ["@architect's plan", undefined],
    ["@architect.rs is long", undefined],
    ["architect, why?", undefined],
    ["Ask @architect", undefined],
    ["ä@architect", undefined],
    ["", undefined],
  ]) {
    assert.equal(questionIn(text), expected, text);
  }
});

test("a question is refused before it is sent, and nothing for the planner", () => {
  const texts = { not_set_up: "there is none", no_question: "write one", still_asked: "it still has one" };
  const one = { ...texts, is_there: true };
  const none = { ...texts, is_there: false };
  assert.equal(refusalOf("@architect Why?", none, false), "There is none.");
  assert.equal(refusalOf("@architect: ", one, true), "Write one.");
  assert.equal(refusalOf("@architect Why?", one, true), "It still has one.");
  assert.equal(refusalOf("@architect Why?", one, false), undefined);
  assert.equal(refusalOf("Why?", none, true), undefined);
  // Nobody knows it yet, so the daemon decides.
  assert.equal(refusalOf("@architect Why?", undefined, false), undefined);
});

const told = (key, text, phase) => ({ key, text, images: [], at: 0, after: 4, phase });

test("a question arrives without its prefix, and is no message to the planner with the same text", () => {
  const all = [told(1, "Why?", "sent"), told(2, "@architect Why?", "sent")];
  const left = (for_architect) =>
    notIn([{ id: 5, source: "Why?", for_architect, images: [] }], all).map(({ key }) => key);
  assert.deepEqual(left(true), [1]);
  assert.deepEqual(left(false), [2]);
});

test("an idea that begins with a question is found by its title without the prefix", () => {
  const one = told(1, "@architect: Is offline\nworth it?", "unknown");
  assert.deepEqual(foundIdeas([{ id: 5, title: "Is offline" }], [one]), [[one, 5]]);
});
