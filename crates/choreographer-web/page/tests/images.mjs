// Which images are made smaller, and which messages with images have arrived. Run by `bin/check`,
// with `node --test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { notIn } from "../src/arrived.ts";
import { kindOf, sizeFor } from "../src/shrink.ts";

const MB = 1024 * 1024;

test("photos are always encoded again, and small screenshots stay as they are", () => {
  const large = { width: 4000, height: 3000 };
  const small = { width: 1080, height: 2400 };
  const smaller = { width: 2576, height: 1932 };
  for (const [kind, size, bytes, expected] of [
    ["jpeg", large, 5 * MB, smaller],
    ["jpeg", small, 1000, small],
    ["other", small, 1000, small],
    ["png", small, MB, undefined],
    ["webp", small, 3 * MB, small],
    ["png", large, 1000, smaller],
    ["gif", large, 5 * MB, undefined],
  ]) {
    assert.deepEqual(sizeFor(kind, size, bytes), expected, `${kind} ${size.width} ${bytes}`);
  }
});

test("only the content says what an image is", () => {
  const bytes = (text) => Uint8Array.from(text, (letter) => letter.charCodeAt(0));
  assert.equal(kindOf(bytes("\x89PNG\r\n\x1a\n...")), "png");
  assert.equal(kindOf(bytes("RIFF\n\0\r\x01WEBPVP8 ")), "webp");
  assert.equal(kindOf(bytes("\0\0\0\x18ftypheic")), "other");
});

test("a message without a text is recognised by its images", () => {
  const told = (key, phase, ...names) =>
    ({ key, phase, text: "", at: 0, after: 5, images: names.map((name) => ({ key: name, name })) });
  const message = (id, ...names) => ({ id, source: "", images: names.map((name) => ({ id, name })) });
  const [one, other, both] = [told(1, "sent", "a"), told(2, "sent", "b"), told(3, "sent", "a", "b")];
  const keys = (messages, all) => notIn(messages, all).map(({ key }) => key);
  assert.deepEqual(keys([message(6, "b")], [one, other, both]), [1, 3]);
  assert.deepEqual(keys([message(5, "a"), message(6)], [one, other, both]), [1, 2, 3]);
  // One message is never two of them, also not when this is asked again.
  const twice = [message(6, "a")];
  const left = notIn(twice, [one, told(4, "sent", "a")]);
  assert.deepEqual(left.map(({ key }) => key), [4]);
  assert.equal(notIn(twice, left), left);
  // These were never sent.
  assert.deepEqual(keys(twice, [told(1, "failed", "a"), told(2, "waiting", "a")]), [1, 2]);
});
