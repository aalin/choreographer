// The calculations for the graph. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { between, CELL, largest, limit, NORMAL, placeOf, reveal, smallest, startAt, whole, zoom } from "../src/view.ts";

const ROOM = { left: 0, top: 60, right: 412, bottom: 900 };
const BOX = { width: 32, height: 3 };
const GRAPH = { width: 700, height: 160 };

const near = (one, other) => assert.ok(Math.abs(one - other) < 0.001, `${one} is not ${other}`);

test("what is below the fingers stays there", () => {
  const view = { scale: 0.5, x: -300, y: -120 };
  const point = { x: 200, y: 400 };
  const cell = { x: (point.x - view.x) / CELL.x / view.scale, y: (point.y - view.y) / CELL.y / view.scale };
  const [least, most] = [smallest(GRAPH, ROOM), largest(BOX, ROOM)];
  // The last two reach the limits.
  for (const factor of [1.2, 0.8, 100, 0.001]) {
    const next = zoom(view, point, factor, least, most);
    assert.ok(next.scale >= least && next.scale <= most);
    const { x, y } = placeOf(next, cell);
    near(x, point.x);
    near(y, point.y);
    const half = placeOf(between(view, next, 0.5), cell);
    near(half.x, point.x);
    near(half.y, point.y);
  }
});

test("all of it is visible at the smallest scale, and a box at the largest", () => {
  const view = whole(GRAPH, ROOM);
  const end = placeOf(view, { x: GRAPH.width, y: GRAPH.height });
  assert.ok(view.x >= ROOM.left && view.y >= ROOM.top && end.x <= ROOM.right && end.y <= ROOM.bottom);
  assert.ok(BOX.width * CELL.x * largest(BOX, ROOM) <= ROOM.right - ROOM.left);
  // Few tasks are not larger than usual.
  assert.equal(smallest(BOX, ROOM), NORMAL);
});

test("the graph never gets lost", () => {
  for (const graph of [GRAPH, BOX]) {
    for (const scale of [smallest(graph, ROOM), 1]) {
      for (const far of [-1e6, 1e6]) {
        const start = limit({ scale, x: far, y: far }, graph, ROOM);
        const end = placeOf(start, { x: graph.width, y: graph.height });
        assert.ok(start.x < ROOM.right - 40 && end.x > ROOM.left + 40);
        assert.ok(start.y < ROOM.bottom - 10 && end.y > ROOM.top + 10);
      }
    }
  }
});

test("the first view shows its task, and nothing beyond the ends of the graph", () => {
  for (const cell of [{ x: 0, y: 0 }, { x: 300, y: 80 }, { x: 668, y: 157 }]) {
    const view = startAt(cell, BOX, GRAPH, ROOM);
    assert.equal(view.scale, NORMAL);
    assert.ok(view.x <= ROOM.left + 16 && view.y <= ROOM.top + 16);
    assert.deepEqual(reveal(view, cell, BOX, ROOM), view, "it is visible already");
  }
});
