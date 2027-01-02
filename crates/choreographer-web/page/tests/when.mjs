// The words for times. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { durationWords, stepWords } from "../src/when.ts";

const [SECOND, MINUTE, HOUR, DAY] = [1_000, 60_000, 3_600_000, 86_400_000];

test("a duration has the same words as in the core", () => {
  for (const [duration, expected] of [
    [-5 * MINUTE, "0s"],
    [999, "0s"],
    [40 * SECOND, "40s"],
    [MINUTE - 1, "59s"],
    [12 * MINUTE + 59 * SECOND, "12m"],
    [HOUR, "1h"],
    [3 * HOUR + 5 * MINUTE, "3h 5m"],
    [DAY - 1, "23h 59m"],
    [DAY + 59 * MINUTE, "1d"],
    [2 * DAY + 4 * HOUR, "2d 4h"],
  ]) assert.equal(durationWords(duration), expected);
});

test("a step has its exact time, but only from 2 seconds on", () => {
  for (const [duration, expected] of [
    [-5 * MINUTE, ""],
    [2 * SECOND - 1, ""],
    [2 * SECOND, "2s"],
    [2 * MINUTE + 14 * SECOND, "2m 14s"],
    [HOUR + 5 * MINUTE + 9 * SECOND, "1h 5m"],
  ]) assert.equal(stepWords(duration), expected);
});
