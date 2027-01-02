// What a selected task needs and what waits for it. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

const { countOf, relatedTo } = await import("../src/related.ts");

const way = (from, ...to) => ({ from, to });
const short = ({ direction, level }) => `${direction} ${level}`;
const tasksOf = ({ tasks }) => Object.fromEntries([...tasks].map(([task, relation]) => [task, short(relation)]));

test("both directions have two levels, without siblings", () => {
  // 5 is selected. 9 also waits for what 5 needs, and 10 is also needed by what waits for 5.
  const ways = [[1, 2], [2, 3], [3, 5], [4, 5], [3, 9], [5, 6], [6, 7], [7, 8], [10, 6]].map(([from, to]) => way(from, to));
  const related = relatedTo(5, ways);
  assert.deepEqual(tasksOf(related), { 3: "needs 1", 4: "needs 1", 6: "waits 1", 2: "needs 2", 7: "waits 2" });
  assert.deepEqual(countOf(related, "needs"), [2, 1]);
  assert.deepEqual(countOf(related, "waits"), [1, 1]);
  assert.deepEqual(
    related.links.map(({ from, to, relation }) => `${from} ${to} ${short(relation)}`),
    ["2 3 needs 2", "3 5 needs 1", "4 5 needs 1", "5 6 waits 1", "6 7 waits 2"],
  );
});

test("a task on both levels counts as the first, and its second line stays", () => {
  const related = relatedTo(3, [way(1, 2), way(1, 3), way(2, 3), way(3, 4), way(3, 5), way(4, 5)]);
  assert.deepEqual(tasksOf(related), { 1: "needs 1", 2: "needs 1", 4: "waits 1", 5: "waits 1" });
  assert.deepEqual(countOf(related, "needs"), [2, 0]);
  const second = related.links.filter(({ relation }) => relation.level === 2).map(({ from, to }) => [from, to]);
  assert.deepEqual(second, [[1, 2], [4, 5]]);
});

test("a shared line belongs to the selection only where it leads to a related task", () => {
  // The line of 1 goes to 2, 3 and 4, and that of 2 to 5 and 6. Of each part, all its tasks are named.
  const [all, toThree, later, toFour, toFive, next] =
    [way(1, 2, 3, 4), way(1, 3), way(1, 2, 4), way(1, 4), way(2, 5), way(2, 5, 6)];
  const ways = [all, toThree, later, toFour, toFive, next];
  const layersOf = (selected) =>
    relatedTo(selected, ways).layers.filter(({ ways }) => ways.length > 0)
      .map(({ relation, ways }) => [relation ? short(relation) : "rest", ways]);
  assert.deepEqual(layersOf(2), [["rest", [toThree, toFour]], ["needs 1", [all, later]], ["waits 1", [toFive, next]]]);
  assert.deepEqual(layersOf(5), [["rest", [toThree, toFour]], ["needs 2", [all, later]], ["needs 1", [toFive, next]]]);
  // Without a selection, all lines are the same.
  assert.deepEqual(layersOf(undefined), [["rest", ways]]);
});
