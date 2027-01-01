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

test("the projects are a sheet above each stop, and switching leaves nothing of it behind", () => {
  const TREE = { project: 1, isFiles: true, folder: "src", view: "board" };
  const IDEAS = { project: 1, isIdeas: true, view: "board" };
  for (const place of [LIST, BOARD, PLANNER, IDEAS, TREE]) {
    const sheet = { ...place, projects: true };
    assert.deepEqual(entriesOf(sheet), [...entriesOf(place), addressOf(sheet)]);
    assert.equal(addressOf(sheet), `${addressOf(place)}&projects`);
    assert.equal(addressOf(routeOf(addressOf(sheet).slice(1))), addressOf(sheet));
    // The same stop of another project, with something else that was open there.
    for (const other of [{ ...place, project: 2 }, { ...TREE, project: 2, folder: undefined, file: "a/b.rs" }]) {
      assert.deepEqual(go(entriesOf(sheet), other), entriesOf(other));
    }
  }
  assert.deepEqual(routeOf("projects"), {});
});

test("the decisions of connected agents are a sheet above each view", () => {
  const decisions = { ...BOARD, decisions: true };
  assert.deepEqual(entriesOf(decisions), ["/", "#project=1", "#project=1&board", "#project=1&board&decisions"]);
  assert.deepEqual(routeOf("project=1&board&decisions"), decisions);
});

test("the question about a fresh start is a sheet above the planner only", () => {
  const fresh = { ...PLANNER, fresh: true };
  assert.deepEqual(go(go(["/"], PLANNER), fresh), ["/", "#project=1&planner&board", "#project=1&planner&board&fresh"]);
  assert.deepEqual(routeOf(addressOf(fresh).slice(1)), fresh);
  assert.equal(routeOf("project=1&fresh").fresh, undefined);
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

test("a folder and a file have an address, whatever their names contain", () => {
  assert.equal(addressOf({ project: 1, isFiles: true, file: "src/orders.rs" }), "#project=1&file=src/orders.rs");
  for (const path of ["src", "a b/#1 & 50%/x=y?+.md", "%2F", "é\n*", "&planner", "board"]) {
    for (const place of [{ folder: path }, { file: path }]) {
      const route = { project: 1, isFiles: true, ...place, view: "board" };
      assert.deepEqual(routeOf(addressOf(route).slice(1)), { ...route });
    }
  }
  const tree = { project: 1, isFiles: true, view: undefined };
  for (const damaged of ["files", "files=", "file=", "file=&files"]) assert.deepEqual(routeOf(`project=1&${damaged}`), tree);
  assert.equal(routeOf("project=1&file=%E0%A4%A").isFiles, true);
});

test("back from a file leads to its folder, and then to the projects", () => {
  const FILE = { project: 1, isFiles: true, file: "src/a.rs", view: "board" };
  const TREE = { project: 1, isFiles: true, folder: "src", view: "board" };
  const file = go(["/"], FILE);
  assert.deepEqual(file, ["/", "#project=1&files=src&board", "#project=1&file=src/a.rs&board"]);
  assert.deepEqual(go(file, TREE), file.slice(0, 2));
  // The limits are a sheet above it.
  assert.deepEqual(go(file, { ...FILE, usage: true }), [...file, `${file[2]}&usage`]);
  // So is an image, whatever its path contains.
  const picture = { ...FILE, picture: "web/a b&c#1.svg" };
  assert.deepEqual(go(file, picture), [...file, addressOf(picture)]);
  assert.deepEqual(routeOf(addressOf(picture).slice(1)), picture);
  assert.equal(routeOf("project=1&picture=a.svg").picture, undefined);
  // To the other places and back.
  const board = go(file, BOARD);
  assert.deepEqual(board, ["/", "#project=1", "#project=1&board"]);
  assert.deepEqual(go(board, FILE), file);
  const planner = go(file, PLANNER);
  assert.deepEqual(planner, ["/", "#project=1&planner&board"]);
  assert.deepEqual(go(planner, FILE), file);
});

test("back from the planner leads to the file that the user asks about", () => {
  const FILE = { project: 1, isFiles: true, file: "src/a.rs", view: "board" };
  const file = entriesOf(FILE);
  // As `goAside` leaves them.
  const planner = [...file, addressOf(PLANNER)];
  // The stops leave nothing behind.
  assert.deepEqual(go(planner, FILE), file);
  assert.deepEqual(go(planner, BOARD), entriesOf(BOARD));
});

test("the address of a file holds its lines, and what has led to it", () => {
  const FILE = { project: 1, isFiles: true, file: "src/a.rs", view: undefined };
  for (const [route, end] of [
    [{ ...FILE, line: 12 }, "&line=12"],
    [{ ...FILE, line: 12, lastLine: 20 }, "&line=12-20"],
    [{ ...FILE, line: 3, isFromReview: true }, "&line=3&from=review"],
  ]) {
    const address = `#project=1&file=src/a.rs${end}`;
    assert.equal(addressOf(route), address);
    assert.deepEqual(routeOf(address.slice(1)), route);
    // A sheet above it leads back to the same lines.
    assert.deepEqual(entriesOf({ ...route, usage: true }), ["/", "#project=1&files=src", address, `${address}&usage`]);
  }
  for (const damaged of ["line=0", "line=x", "line=-3", "from=me"]) {
    assert.deepEqual(routeOf(`project=1&file=src/a.rs&${damaged}`), FILE);
  }
});

test("folders and files in columns take the place of each other", () => {
  const files = (place) => ({ project: 1, isFiles: true, ...place });
  const file = go(go(["/"], files({ folder: "src" })), files({ file: "src/a.rs" }));
  assert.deepEqual(go(file, files({ file: "docs/b.md" })), ["/", "#project=1&files=docs", "#project=1&file=docs/b.md"]);
  assert.deepEqual(go(file, files({ folder: "docs/x" })), ["/", "#project=1&files=docs/x"]);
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

test("an image of an agent is closed alone, above its sheet or its place", () => {
  const seen = `${"0a".repeat(32)}.png`;
  for (const below of [{ ...BOARD, task: 7 }, { ...LIST, failure: 14 }, PLANNER]) {
    const image = { ...below, seen };
    assert.deepEqual(entriesOf(image), [...entriesOf(below), addressOf(image)]);
    assert.equal(addressOf(routeOf(addressOf(image).slice(1))), addressOf(image));
  }
  for (const text of ["", "../a.png", `${seen}/`, seen.toUpperCase(), seen.slice(1)]) {
    assert.equal(addressOf(routeOf(`project=1&task=7&seen=${encodeURIComponent(text)}`)), "#project=1&task=7");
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
  assert.equal(sheetOf(3, { about: null }), undefined);
  assert.equal(addressOf(routeOf("project=3")), "#project=3");
  // Nothing else can come in.
  assert.deepEqual(routeOf("review=14"), {});
  assert.equal(addressOf(routeOf("project=3&review=-1&x=https://example.com")), "#project=3");
});

test("a notification opens its idea, and going back leads to the list of ideas", () => {
  const address = "#project=3&idea=6";
  assert.equal(addressOf(sheetOf(3, { about: { type: "idea", id: 6 } })), address);
  assert.deepEqual(go(["/"], routeOf(address.slice(1))), ["/", "#project=3&ideas", address]);
  const draft = `${address}&draft`;
  assert.equal(addressOf(sheetOf(3, { about: { type: "idea", id: 6, has_draft: true } })), draft);
  assert.deepEqual(entriesOf(routeOf(draft.slice(1))), ["/", "#project=3&ideas", address, draft]);
  // A question of the planner has no idea above it.
  assert.equal(addressOf(routeOf("project=3&idea=6&question=2")), `${address}&question=2`);
  assert.equal(addressOf(routeOf("project=3&ideas&question=2")), "#project=3&ideas");
  assert.equal(addressOf(routeOf("project=3&idea=new")), "#project=3&idea=new");
  assert.equal(addressOf(routeOf("project=3&idea=-1")), "#project=3&ideas");
  const image = { ...routeOf(address.slice(1)), image: 4 };
  assert.deepEqual(entriesOf(image), ["/", "#project=3&ideas", address, addressOf(image)]);
});
