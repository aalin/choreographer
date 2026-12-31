// Finds out which messages to the planner have arrived. This only compares, so that Node can test
// it: `tests/images.mjs`.

import type { Message } from "./types";
import type { Unsent } from "./unsent";

/** A message that the conversation does not have yet. */
export type Told = {
  /** Only for the page. */
  key: number;
  text: string;
  images: Unsent[];
  at: number;
  /** The newest message at that time. */
  after: number;
  /**
   * A `waiting` one was certainly not sent yet: others come first, or its images. Nobody knows
   * whether an `unknown` one has arrived.
   */
  phase: "waiting" | "sending" | "sent" | "failed" | "unknown";
  /** Why it was not sent. */
  problem?: string;
};

const areSame = (some: { name: string }[], others: { name: string }[]) =>
  some.length === others.length && some.every(({ name }, index) => name === others[index]!.name);

export type Sorted = {
  /** Those that the conversation does not have. The same list if it has none of them. */
  left: Told[];
  /** The others, each with its message there. */
  arrived: [Told, Message][];
};

export function sortOut(messages: Message[], told: Told[]): Sorted {
  let left = told;
  const arrived: Sorted["arrived"] = [];
  const isSame = (one: Told, other: Told) => one.text === other.text && areSame(one.images, other.images);
  // Of two with the same content, the one that nobody has refused is the one that has arrived.
  const order = [...told].sort((a, b) => Number(a.phase === "unknown") - Number(b.phase === "unknown"));
  for (const { key } of order) {
    const one = left.find((one) => one.key === key);
    if (!one || one.phase === "failed" || one.phase === "waiting") continue;
    const found = messages.find(({ id, source, images }) =>
      id > one.after && source === one.text && areSame(images, one.images));
    if (!found) continue;
    arrived.push([one, found]);
    // The same message is never two of them, also not later.
    left = left
      .filter((other) => other !== one)
      .map((other) => (isSame(other, one) ? { ...other, after: Math.max(other.after, found.id) } : other));
  }
  return { left, arrived };
}

export const notIn = (messages: Message[], told: Told[]) => sortOut(messages, told).left;
