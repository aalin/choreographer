// The rules of the history. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";

globalThis.location = { pathname: "/" };
const { addressOf, entriesOf, keyIn, routeOf, sheetOf, wayTo } = await import("../src/history.ts");

/** The entries after going from one route to another, as the browser has them. */
function go(entries, route) {
  const { back, over, below } = wayTo(entries, entriesOf(route));
  const left = entries.slice(0, entries.length - back);
  if (over !== undefined) left[left.length - 1] = over;
  return [...left, ...below];
}

const LIST = { project: 1 };
const BOARD = { project: 1, view: "board" };
const GRAPH = { project: 1, view: "graph" };
const PLANNER = { project: 1, isPlanner: true, view: "board" };

test("the limits are a sheet above the view or the planner", () => {
  const usage = go(go(["/"], BOARD), { ...BOARD, usage: true });
  assert.deepEqual(usage, ["/", "#project=1", "#project=1&board", "#project=1&board&usage"]);
  assert.deepEqual(go(usage, BOARD), usage.slice(0, 3));
  assert.deepEqual(routeOf("project=1&board&usage"), { ...BOARD, usage: true });
  assert.deepEqual(entriesOf({ project: 1, isPlanner: true, usage: true }), ["/", "#project=1&planner", "#project=1&planner&usage"]);
});

test("the places and the views leave no entry behind that does nothing", () => {
  const board = go(go(["/"], LIST), BOARD);
  assert.deepEqual(board, ["/", "#project=1", "#project=1&board"]);
  assert.deepEqual(go(board, GRAPH), ["/", "#project=1", "#project=1&graph"]);
  // To the projects at once, and nothing leads into the project again.
  assert.deepEqual(go(board, {}), ["/"]);
  // Plan while the board is shown.
  assert.deepEqual(go(board, LIST), ["/", "#project=1"]);
  // To the planner, whose next entry is that of the projects, and back to the board.
  const planner = go(board, PLANNER);
  assert.deepEqual(planner, ["/", "#project=1&planner&board"]);
  assert.deepEqual(go(planner, BOARD), board);
  // A page that was opened with an address that the browser alone has added.
  assert.deepEqual(go(["#project=1&board"], {}), ["/"]);
});

test("an image that is not sent yet is closed alone, and only a whole key opens one", () => {
  const key = "0b9f3c1e-5a77-4d21-9c3e-1f2a3b4c5d6e";
  const image = { ...PLANNER, unsent: key };
  assert.deepEqual(entriesOf(image), [...entriesOf(PLANNER), addressOf(image)]);
  assert.equal(keyIn(new URLSearchParams(addressOf(image).slice(1)).get("unsent")), key);
  for (const text of [null, "", "7", key.slice(1), `${key}0`, `${key}\n`, key.toUpperCase()]) {
    assert.equal(keyIn(text), undefined);
  }
});

// `addresses_are_those_of_the_page` in `news.rs` has the same addresses.
test("a notification leads to the sheet of its decision, and back to its project", () => {
  for (const [about, expected] of [
    [{ type: "question", work: null, id: 2 }, "&question=2"],
    [{ type: "question", work: 14, id: 2 }, "&work=14&question=2"],
    [{ type: "proposal", id: 5 }, "&proposal=5"],
    [{ type: "approach", id: 14, version: 3 }, "&work=14&approach=3"],
    [{ type: "review", id: 14 }, "&review=14"],
    [{ type: "work", id: 14 }, "&failure=14"],
  ]) {
    const address = `#project=3${expected}`;
    assert.equal(addressOf(sheetOf(3, { about })), address);
    assert.equal(addressOf(routeOf(address.slice(1))), address);
    const elsewhere = go(["/"], { ...BOARD, task: 7 });
    assert.deepEqual(go(elsewhere, routeOf(address.slice(1))), ["/", "#project=3", address]);
  }
  for (const about of [{ type: "idea", id: 6 }, null]) assert.equal(sheetOf(3, { about }), undefined);
  assert.equal(addressOf(routeOf("project=3")), "#project=3");
  // Nothing else can come in.
  assert.deepEqual(routeOf("review=14"), {});
  assert.equal(addressOf(routeOf("project=3&review=-1&x=https://example.com")), "#project=3");
});
