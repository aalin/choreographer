// Which images are beside an open one, and when a swipe leads to them. Run by `bin/check`, with
// `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { besides, groupAt, groupOf } from "../src/beside.ts";
import { GIVE, isForNext, pulledFrom, pulledTo, stepOf } from "../src/swipe.ts";

const REVIEW = { project: 1, review: 3 };

test("all images of a review are beside each other, also hidden ones", () => {
  // Only `a` and `b` have a preview. The planner has opened `c` as well.
  const planner = groupAt({ project: 1, isPlanner: true }, ["x", "c", "y"]);
  const groups = new Map([[{}, planner], [{}, groupAt(REVIEW, ["a", "b", "c", "d"])]]);
  const at = (seen) => besides(groupOf(groups, undefined, { ...REVIEW, seen }, seen), seen);
  assert.deepEqual(at("a"), { before: undefined, after: "b" });
  assert.deepEqual(at("c"), { before: "b", after: "d" });
  assert.deepEqual(at("d"), { before: "c", after: undefined });
  // The same review above the Inbox.
  assert.equal(groupOf(groups, undefined, { ...REVIEW, isInbox: true, seen: "c" }, "c").length, 4);
  // Nobody knows its group yet.
  assert.deepEqual(groupOf(groups, undefined, { ...REVIEW, seen: "z" }, "z"), ["z"]);
});

test("an image in two groups of a place belongs to the one that it was opened from", () => {
  const place = { project: 1, task: 2 };
  const [first, second] = [{}, {}];
  const groups = new Map([[first, groupAt(place, ["a", "b"])], [second, groupAt(place, ["c", "a", "c"])]]);
  const images = (opened) => groupOf(groups, opened, { ...place, seen: "a" }, "a");
  assert.deepEqual(images(second), ["c", "a"]);
  assert.deepEqual(images(undefined), ["a", "b"]);
  groups.delete(second);
  assert.deepEqual(images(second), ["a", "b"]);
});

test("the distance or the speed of a swipe changes the image, but never beyond the ends", () => {
  const middle = { hasBefore: true, hasAfter: true };
  const first = { hasBefore: false, hasAfter: true };
  const last = { hasBefore: true, hasAfter: false };
  // The way and the speed of the finger, with a width of 400.
  for (const [way, speed, sides, expected] of [
    [-200, 0, middle, 1],
    [200, 0, middle, -1],
    [-100, 0, middle, 0],
    [-40, -0.8, middle, 1],
    [40, 0.8, middle, -1],
    [-10, -0.8, middle, 0],
    // It was pulled far, but is thrown back.
    [-200, 0.8, middle, 0],
    [300, 2, first, 0],
    [-200, 0, first, 1],
    [-300, -2, last, 0],
    [200, 0, last, -1],
  ]) {
    const at = pulledTo(-way / 400, sides);
    assert.equal(stepOf(at, way, speed, sides), expected, `${way} ${speed} ${JSON.stringify(sides)}`);
  }
  const given = pulledTo(0.8, last);
  assert.ok(given > 0 && given < GIVE);
  assert.ok(Math.abs(pulledFrom(given, last) - 0.8) < 0.001);
});

test("only one finger sideways on an image that is not zoomed in leads to the next", () => {
  const pull = { from: { x: 200, y: 400 }, way: { x: -9, y: 3 } };
  assert.ok(isForNext(pull, 1, 9, 412));
  assert.ok(!isForNext(pull, 1.2, 9, 412));
  assert.ok(!isForNext(pull, 1, 1, 412));
  assert.ok(!isForNext({ ...pull, way: { x: 3, y: 9 } }, 1, 9, 412));
  // There the back gesture begins.
  assert.ok(!isForNext({ ...pull, from: { x: 10, y: 400 } }, 1, 9, 412));
});
