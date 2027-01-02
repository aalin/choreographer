// The graph with one task per row. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

const { linksOf, rowsOf, traced } = await import("../src/rows.ts");
const { relatedTo } = await import("../src/related.ts");

const MANY = 1000;
const link = ([from, to]) => ({ from, to });
const arrange = (count, pairs, most = MANY) =>
  rowsOf(Array.from({ length: count }, (_, index) => index + 1), pairs.map(link), most);
const order = ({ rows }) => rows.map(({ task }) => task);

/** A large plan that is the same each time. Some tasks need one from long ago. */
function large(count) {
  let seed = 7;
  const random = (end) => (seed = (seed * 48271) % 2147483647) % end;
  const pairs = new Map();
  for (let to = 2; to <= count; to += 1) {
    for (let need = random(4); need > 0; need -= 1) {
      const from = Math.max(1, to - 1 - random(need === 3 ? to : 20));
      pairs.set(`${from} ${to}`, [from, to]);
    }
  }
  return [...pairs.values()];
}

/** Follows all lines through the rows. Returns the connections that somebody sees. */
function seen({ rows, lines, lanes }) {
  const passes = rows.map(() => []);
  const found = [];
  for (const { from, lane, start, ends } of lines) {
    assert.deepEqual([rows[start].task, rows[start].lane], [from, lane], "a line begins at the dot of its task");
    const last = ends.at(-1);
    for (let row = start + 1; row < last; row += 1) passes[row].push(lane);
    // Where it ends, only the dot can be in its lane.
    assert.ok(!rows[last].passes.includes(lane));
    for (const end of ends) {
      assert.ok(end > start);
      found.push(`${from} ${rows[end].task}`);
    }
  }
  rows.forEach((row, index) => {
    const used = [...row.passes, row.lane];
    assert.equal(new Set(used).size, used.length, "nothing shares a lane");
    assert.ok(used.every((lane) => lane >= 0 && lane < lanes));
    assert.deepEqual([...row.passes].sort(), passes[index].sort());
  });
  return found.sort();
}

const named = (pairs) => pairs.map(([from, to]) => `${from} ${to}`).sort();

test("every task is below what it needs, and the same plan has the same order", () => {
  const pairs = large(400);
  const all = arrange(400, pairs);
  const rows = new Map(order(all).map((task, row) => [task, row]));
  assert.equal(rows.size, 400);
  for (const [from, to] of pairs) assert.ok(rows.get(from) < rows.get(to), `${to} is below ${from}`);
  const turned = rowsOf(order(all), pairs.toReversed().map(link), MANY);
  assert.deepEqual(turned, all);
});

test("each dependency has exactly one connected line", () => {
  const pairs = large(400);
  const all = arrange(400, pairs);
  assert.deepEqual(seen(all), named(pairs));
  assert.deepEqual(all.hidden, []);
  // Each part of a way in the graph names all tasks that it leads to.
  assert.deepEqual(linksOf([{ from: 1, to: [2, 3] }, { from: 1, to: [3] }]), [[1, 2], [1, 3]].map(link));
});

test("tasks that belong together stay close, and a free lane is used again", () => {
  const chains = arrange(6, [[1, 3], [3, 5], [2, 4], [4, 6]]);
  assert.deepEqual(order(chains), [1, 3, 5, 2, 4, 6]);
  assert.equal(chains.lanes, 1);
  // The branch ends at 3, and the next one takes its lane.
  const branches = arrange(5, [[1, 2], [1, 3], [1, 4], [4, 5]]);
  assert.deepEqual(order(branches), [1, 2, 3, 4, 5]);
  assert.deepEqual(branches.rows.map(({ lane }) => lane), [0, 1, 1, 0, 0]);
});

test("what does not fit is left out, and nothing wrong is shown", () => {
  const pairs = large(400);
  const all = arrange(400, pairs);
  for (const most of [2, 6, 13]) {
    const some = arrange(400, pairs, most);
    assert.ok(some.lanes <= most);
    assert.deepEqual(order(some), order(all));
    assert.ok(some.hidden.length > 0);
    const hidden = some.hidden.map(({ from, to }) => `${from} ${to}`);
    assert.deepEqual([...seen(some), ...hidden].sort(), named(pairs));
    // This lane is for the lines of the selected task.
    assert.ok(some.rows.every(({ lane, passes }) => lane > 0 && !passes.includes(0)));
  }
});

test("a selection has all lines of the first level, and nothing looks connected that is not", () => {
  const pairs = large(400);
  const ways = pairs.map(([from, to]) => ({ from, to: [to] }));
  const real = new Set(named(pairs));
  let second = 0;
  for (const most of [6, 13, MANY]) {
    const all = arrange(400, pairs, most);
    for (let selected = 1; selected <= 400; selected += 1) {
      const { links } = relatedTo(selected, ways);
      const traces = traced(all, links);
      const nameOf = ({ start, end }) => `${all.rows[start].task} ${all.rows[end].task}`;
      const shown = new Set(traces.map(nameOf));
      for (const { from, to, relation } of links) {
        if (relation.level === 1 || most === MANY) assert.ok(shown.has(`${from} ${to}`));
        else if (shown.has(`${from} ${to}`)) second += 1;
      }
      for (const one of traces) {
        assert.ok(one.lane < all.lanes);
        for (const other of traces) {
          if (one.lane !== other.lane || other.start >= one.end || other.end <= one.start) continue;
          // Somebody can follow the one line and then the other.
          assert.ok(real.has(`${all.rows[one.start].task} ${all.rows[other.end].task}`));
        }
      }
    }
  }
  assert.ok(second > 0);
});
