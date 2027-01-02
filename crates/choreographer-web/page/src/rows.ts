// The graph with one task per row: in which order, and the lines between them. Each line has a lane,
// which another one uses as soon as it is free. This only calculates, so that Node can test it.

import type { Relation } from "./related.ts";
import type { TaskId, Way } from "./types";

/** `from` has to be done before `to`. */
export type Link = { from: TaskId; to: TaskId };

export type Row = {
  task: TaskId;
  /** Where its dot is. The line to what waits for it begins there. */
  lane: number;
  /** The lanes of the lines that go on below this row without beginning here. */
  passes: number[];
};

/** From one task down to those that wait for it. It branches off at each, and ends at the last one. */
export type Line = {
  from: TaskId;
  lane: number;
  /** Counted from 0, as all rows. */
  start: number;
  ends: number[];
};

export type Rows = {
  rows: Row[];
  lines: Line[];
  /** How many lanes there are. */
  lanes: number;
  /**
   * There was no room for these. Then the lane 0 is empty, for those of the selected task: what leads
   * to it is above its row, and what leads away from it below, so they can share it.
   */
  hidden: Link[];
};

/** The tasks and what each needs directly, by their places in `tasks`. Both are sorted. */
type Plan = { tasks: TaskId[]; needs: number[][]; users: number[][] };

/** Each connection once. The parts of a way in the graph all name the tasks at its end. */
export function linksOf(ways: Pick<Way, "from" | "to">[]): Link[] {
  const all = new Map(ways.flatMap(({ from, to }) => to.map((one) => [`${from} ${one}`, { from, to: one }] as const)));
  return [...all.values()];
}

function planOf(all: TaskId[], links: Link[]): Plan {
  const tasks = [...all].sort((a, b) => a - b);
  const places = new Map(tasks.map((task, place) => [task, place]));
  const needs: number[][] = tasks.map(() => []);
  const users: number[][] = tasks.map(() => []);
  for (const link of links) {
    const [from, to] = [places.get(link.from), places.get(link.to)];
    if (from === undefined || to === undefined) continue;
    needs[to]!.push(from);
    users[from]!.push(to);
  }
  return { tasks, needs, users };
}

/**
 * Each task below everything it needs. Of those that are possible, the next one is that which ends
 * the most lines, then that which continues the newest one, and then the one with the lowest number.
 */
function sorted({ tasks, needs, users }: Plan): number[] {
  const order: number[] = [];
  const row: number[] = [];
  /** How many tasks each still waits for, and how many still wait for it. */
  const missing = needs.map((all) => all.length);
  const waiting = users.map((all) => all.length);
  const ready = new Set([...tasks.keys()].filter((task) => missing[task] === 0));
  const rank = (task: number) => [
    needs[task]!.filter((need) => waiting[need] === 1).length - (waiting[task]! > 0 ? 1 : 0),
    Math.max(-1, ...needs[task]!.map((need) => row[need]!)),
    -task,
  ];
  const isBetter = (one: number[], other: number[]) => {
    const first = one.findIndex((value, index) => value !== other[index]);
    return first >= 0 && one[first]! > other[first]!;
  };
  while (ready.size > 0) {
    let next: { task: number; rank: number[] } | undefined;
    for (const task of ready) {
      const one = { task, rank: rank(task) };
      if (!next || isBetter(one.rank, next.rank)) next = one;
    }
    const { task } = next!;
    ready.delete(task);
    row[task] = order.length;
    order.push(task);
    for (const need of needs[task]!) waiting[need]! -= 1;
    for (const user of users[task]!) {
      missing[user]! -= 1;
      if (missing[user] === 0) ready.add(user);
    }
  }
  return order;
}

/** Puts the lines into at most so many lanes, and leaves out what does not fit. */
function place({ tasks, users }: Plan, order: number[], most: number): Rows {
  const row: number[] = [];
  order.forEach((task, index) => (row[task] = index));
  const lines: Line[] = [];
  const hidden: Link[] = [];
  let lanes = 0;
  /** Those that have begun and not ended. */
  let open: Line[] = [];
  const rows = order.map((task, index): Row => {
    const ending = () => open.filter(({ ends }) => ends.at(-1) === index);
    // The task takes the lane of a line that ends here, or else one more.
    while (open.length + (ending().length > 0 ? 0 : 1) > most && open.length > 0) {
      // The one with the longest way without a task leaves out the rest of it.
      const wayOf = ({ start, ends }: Line) =>
        ends.find((end) => end >= index)! - Math.max(start, ...ends.filter((end) => end < index));
      const cut = open.reduce((far, one) => (wayOf(one) > wayOf(far) ? one : far));
      for (const end of cut.ends) if (end >= index) hidden.push({ from: cut.from, to: tasks[order[end]!]! });
      cut.ends = cut.ends.filter((end) => end < index);
      open = open.filter((line) => line !== cut);
    }
    // Or else the free one that is nearest to what it needs.
    const near = open.find(({ ends }) => ends.includes(index))?.lane ?? 0;
    const used = new Set(open.map(({ lane }) => lane));
    const free = [...Array(lanes).keys()].filter((lane) => !used.has(lane));
    const lane = ending()[0]?.lane ??
      free.sort((a, b) => Math.abs(a - near) - Math.abs(b - near))[0] ?? lanes;
    lanes = Math.max(lanes, lane + 1);
    open = open.filter(({ ends }) => ends.at(-1)! > index);
    if (users[task]!.length > 0) {
      const ends = users[task]!.map((user) => row[user]!).sort((a, b) => a - b);
      const line = { from: tasks[task]!, lane, start: index, ends };
      lines.push(line);
      open.push(line);
    }
    return { task: tasks[task]!, lane, passes: [] };
  });
  // Only now it is known where each line ends.
  for (const { lane, start, ends } of lines) {
    for (let index = start + 1; index < (ends.at(-1) ?? 0); index += 1) rows[index]!.passes.push(lane);
  }
  return { rows, lines: lines.filter(({ ends }) => ends.length > 0), lanes, hidden };
}

/** All tasks with their lines, in at most so many lanes. */
export function rowsOf(tasks: TaskId[], links: Link[], most: number): Rows {
  const plan = planOf(tasks, links);
  const order = sorted(plan);
  const all = place(plan, order, most);
  if (all.hidden.length === 0) return all;
  const { rows, lines, lanes, hidden } = place(plan, order, most - 1);
  return {
    rows: rows.map((row) => ({ ...row, lane: row.lane + 1, passes: row.passes.map((lane) => lane + 1) })),
    lines: lines.map((line) => ({ ...line, lane: line.lane + 1 })),
    lanes: lanes + 1,
    hidden,
  };
}

/** A line between two tasks: from the row `start` down to the row `end` in this lane. */
export type Trace = { relation: Relation; lane: number; start: number; end: number };

/**
 * The lines of a selection, also those that were left out. These are in the empty lane 0, and those of
 * the second level wherever a lane is free on their way. Without one, they stay left out.
 */
export function traced({ rows, lines, lanes, hidden }: Rows, links: (Link & { relation: Relation })[]): Trace[] {
  const places = new Map(rows.map(({ task }, index) => [task, index]));
  const begun = new Map(lines.map((line) => [line.from, line]));
  const isHidden = new Set(hidden.map(({ from, to }) => `${from} ${to}`));
  const traces: Trace[] = [];
  const added: Trace[] = [];
  const missing: Omit<Trace, "lane">[] = [];
  for (const { from, to, relation } of links) {
    const [start, end] = [places.get(from), places.get(to)];
    if (start === undefined || end === undefined) continue;
    if (!isHidden.has(`${from} ${to}`)) traces.push({ relation, lane: begun.get(from)!.lane, start, end });
    else if (relation.level === 1) added.push({ relation, lane: 0, start, end });
    else missing.push({ relation, start, end });
  }
  // The short ones first, so that more of them fit.
  for (const one of missing.sort((a, b) => a.end - a.start - (b.end - b.start))) {
    const { start, end } = one;
    const isFree = (lane: number) =>
      rows.slice(start, end + 1).every((row, index) => {
        const isInside = index > 0 && index < end - start;
        return !row.passes.includes(lane) && !(isInside && row.lane === lane);
      }) &&
      // Two lines in one lane look connected, which is only right if they begin or end at the same task.
      added.every((other) =>
        other.lane !== lane || other.start >= end || other.end <= start || other.start === start || other.end === end);
    const lane = [...Array(lanes).keys()].find(isFree);
    if (lane !== undefined) added.push({ ...one, lane });
  }
  return [...traces, ...added];
}
