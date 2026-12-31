// The names of saved images. Run by `bin/check`, with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { savedName } from "../src/saved-name.ts";

test("a saved image has an ending that fits its content", () => {
  for (const [name, type, expected] of [
    ["board.png", "image/png", "board.png"],
    ["Photo.JPEG", "image/jpeg", "Photo.JPEG"],
    ["photo.heic", "image/jpeg", "photo.heic.jpg"],
    ["v1.2", "image/webp", "v1.2.webp"],
    ["png", "image/png", "png.png"],
    ["logo.svg", "image/svg+xml", "logo.svg"],
    [undefined, "image/gif", "image.gif"],
    ["board", "", "board"],
  ]) {
    assert.equal(savedName(name, type), expected);
  }
});
