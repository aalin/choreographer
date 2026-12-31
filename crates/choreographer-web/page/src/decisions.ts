// The list of what connected agents decided, newest first. It is read in portions. This only
// calculates, so that Node can test it. `settled.tsx` reads and draws it.

import type { Decision } from "./types";

export type List = {
  entries: Decision[];
  /** There are older ones than the last entry. */
  has_more: boolean;
};

/** Adds a portion that was just read. What is in both is taken from the portion. */
export function joined(list: List | undefined, portion: List): List {
  if (!list) return portion;
  const known = new Set(portion.entries.map(({ id }) => id));
  const entries = [...portion.entries, ...list.entries.filter(({ id }) => !known.has(id))];
  entries.sort((one, other) => other.id - one.id);
  const [last, end] = [list.entries.at(-1), portion.entries.at(-1)];
  // An empty one was asked for what is older.
  const isAtEnd = !last || !end || end.id <= last.id;
  return { entries, has_more: isAtEnd ? portion.has_more : list.has_more };
}

/** The entries up to the newest that the user has seen, and how many have arrived since. */
export function upTo(list: List, newest: number | undefined): [Decision[], number] {
  const shown = newest === undefined ? list.entries : list.entries.filter(({ id }) => id <= newest);
  return [shown, list.entries.length - shown.length];
}

/** The same as the server does with `mark_settled_read`. */
export function markRead(list: List, decision: number, andOlder: boolean): List {
  const isMeant = ({ id }: Decision) => id === decision || (andOlder && id < decision);
  return { ...list, entries: list.entries.map((one) => (isMeant(one) ? { ...one, is_read: true } : one)) };
}
