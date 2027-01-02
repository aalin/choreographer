// What the page knows of the output of a worker. It always has the newest entries, and older ones
// only where the user has scrolled back. Tests: `tests/log.mjs`.

import type { Entry, ToPage } from "./types";

type Answer = Omit<Extract<ToPage, { type: "output" }>, "type">;

export type Log = {
  /** The oldest one first. */
  entries: Entry[];
  /** The IDs of those that have older ones before them which are not here. */
  gaps: string[];
};

/** The run, and the number of the entry in it. */
const numbersOf = (id: string) => id.split(" ").map(Number) as [run: number, entry: number];

function compare(one: string, other: string): number {
  const [run, entry] = numbersOf(one);
  const [otherRun, otherEntry] = numbersOf(other);
  return run - otherRun || entry - otherEntry;
}

/**
 * The same with an answer of the server. `before` is where older entries were asked for, and
 * nothing for the newest. What has not changed stays the same object, so that it is not drawn again.
 */
export function joined(log: Log | undefined, { entries, changed, first }: Answer, before?: string): Log {
  const known = new Map(log?.entries.map((entry) => [entry.id, entry]));
  // The output of an earlier run ends where another agent goes on.
  const run = first === null ? 0 : numbersOf(first)[0];
  for (const id of known.keys()) if (numbersOf(id)[0] < run) known.delete(id);
  const gaps = new Set(log?.gaps.filter((id) => id !== before && known.has(id)));
  const oldest = entries[0]?.id;
  if (oldest !== undefined && !known.has(oldest) && oldest !== first) gaps.add(oldest);
  for (const entry of [...changed, ...entries]) {
    const last = known.get(entry.id);
    // An older one can have been dropped since.
    if (!last && changed.includes(entry)) continue;
    if (!last || JSON.stringify(last) !== JSON.stringify(entry)) known.set(entry.id, entry);
  }
  const all = [...known.values()].sort((one, other) => compare(one.id, other.id));
  return { entries: all, gaps: [...gaps] };
}

/** Those that can still change. The server also says how they are when they are not new any more. */
export function runningIn(log: Log | undefined): string[] {
  const running = log?.entries.filter(({ said, since }) =>
    // A wait for a turn has no state, only a beginning.
    since !== undefined || (said.type === "line" && said.state === "running"));
  return running?.map((entry) => entry.id).slice(-50) ?? [];
}

/** How many entries at the start of the run the daemon has dropped, once the user is there. */
export function droppedFrom({ entries, gaps }: Log): number {
  const first = entries[0];
  return !first || gaps.includes(first.id) ? 0 : numbersOf(first.id)[1];
}

export type Row = { type: "gap"; before: string } | { type: "entry"; entry: Entry; isOpen: boolean };

/** What the list shows. `open` has the IDs of the entries that the user has opened. */
export function rowsOf({ entries, gaps }: Log, open: string[]): Row[] {
  return entries.flatMap((entry): Row[] => {
    const row: Row = { type: "entry", entry, isOpen: entry.version !== undefined && open.includes(entry.id) };
    return gaps.includes(entry.id) ? [{ type: "gap", before: entry.id }, row] : [row];
  });
}
