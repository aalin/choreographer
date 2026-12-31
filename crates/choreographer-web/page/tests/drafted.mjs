// Run with `node --test crates/choreographer-web/page/tests/*.mjs`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { changeOf, removedFrom, seenAfter, seenNow } from "../src/drafted.ts";

const drafted = (marks, planned = []) => ({
  draft: { mark: "", misfit: null, parts: Object.entries(marks).map(([key, mark]) => ({ key, mark, title: `Task ${key}` })) },
  planned: planned.map((task) => ({ task, title: "" })),
});

test("only what an update changed is marked, until the user writes", () => {
  const seen = seenAfter(undefined, drafted({ a: "1", b: "1" }));
  const next = drafted({ a: "1", b: "2", c: "1" });
  assert.equal(seenAfter(seen, next), seen);
  const { parts } = next.draft;
  assert.deepEqual(parts.map((part) => changeOf(part, seen)), [undefined, "changed", "new"]);
  assert.deepEqual(removedFrom(drafted({ b: "1" }).draft.parts, seen), ["Task a"]);
  assert.deepEqual(parts.map((part) => changeOf(part, seenNow(next))), [undefined, undefined, undefined]);
});

test("a first draft has no marks, also after the idea was put into the plan", () => {
  const empty = seenAfter(undefined, { draft: null, planned: [] });
  assert.equal(changeOf(drafted({ a: "1" }).draft.parts[0], empty), undefined);
  const again = seenAfter(seenNow(drafted({ a: "1" })), drafted({ b: "1" }, [16]));
  assert.equal(changeOf({ key: "b", mark: "1", title: "" }, again), undefined);
  assert.deepEqual(removedFrom([], again), []);
});
