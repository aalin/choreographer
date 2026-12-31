// The calculations for the chart of the usage. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { columnAfter, labelsOf, nearest } from "../src/chart.ts";

test("a finger chooses the nearest column, also beside the chart", () => {
  const at = [-20, 0, 12, 14, 311, 400].map((x) => nearest(x, 312, 24));
  assert.deepEqual(at, [0, 0, 0, 1, 23, 23]);
});

test("the arrows begin at an end and stay in the chart", () => {
  const after = (key, chosen) => columnAfter(key, chosen, 7);
  assert.deepEqual([after("ArrowLeft"), after("ArrowRight")], [6, 0]);
  assert.deepEqual([after("ArrowLeft", 0), after("ArrowRight", 6), after("ArrowRight", 2)], [0, 6, 3]);
  assert.equal(after("ArrowUp", 2), undefined);
});

test("names never overlap or leave the chart", () => {
  for (const [count, own, isFromStart] of [[24, 30, true], [24, 44, false], [7, 44, false], [7, 90, false], [1, 44, false], [13, 60, false]]) {
    for (const width of [180, 320, 800]) {
      const labels = labelsOf(Array(count).fill(own), width, isFromStart);
      assert.ok(labels.length > 0);
      assert.ok(labels.every(({ left }) => left >= 0 && left + own <= width));
      assert.ok(labels.every(({ left }, at) => at === 0 || left > labels[at - 1].left + own));
      // Today, or midnight, has its name.
      assert.equal(isFromStart ? labels[0].index : labels.at(-1).index, isFromStart ? 0 : count - 1);
    }
  }
});
