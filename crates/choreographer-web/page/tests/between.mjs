// Where the images of the planner are in the conversation. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { placeImages } from "../src/between.ts";

test("images follow the newest message before them, and those between the same two share a row", () => {
  const messages = [{ id: 4 }, { id: 7 }, { id: 9 }];
  const images = [[1, 0], [2, 4], [3, 4], [4, 8], [5, 9]].map(([id, after]) => ({ id: `${id}`, file: "a.png", after }));
  const rows = [...placeImages(messages, images)].map(([id, row]) => [id, row.map((image) => image.id).join()]);
  assert.deepEqual(rows, [[0, "1"], [4, "2,3"], [7, "4"], [9, "5"]]);
});
