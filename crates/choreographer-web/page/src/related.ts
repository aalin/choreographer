// What a selected task needs and what waits for it, one level further too, and the parts of the lines
// that lead there. This only calculates, so that Node can test it.

import { type Link, linksOf } from "./rows.ts";
import type { TaskId, Way } from "./types";

/** To what the selected task needs, or to what waits for it. */
export type Direction = "needs" | "waits";

/** The first level is connected to the selected task itself, the second one to those of the first. */
export type Relation = { direction: Direction; level: 1 | 2 };

/** Lines that look the same. Without a relation, they have nothing to do with the selected task. */
export type Layer<Part> = { relation?: Relation; ways: Part[] };

export type Related<Part = Way> = {
  /** Without the selected task. */
  tasks: Map<TaskId, Relation>;
  links: (Link & { relation: Relation })[];
  /** All parts of lines, in the order in which they are drawn: the first level is above all others. */
  layers: Layer<Part>[];
};

/** In the order in which they are drawn. */
export const RELATIONS: Relation[] = [
  { direction: "needs", level: 2 },
  { direction: "waits", level: 2 },
  { direction: "needs", level: 1 },
  { direction: "waits", level: 1 },
];

const WORDS: Record<Direction, [string, string]> = {
  needs: ["needed by the selected task", "needed one level further"],
  waits: ["waits for the selected task", "waits one level further"],
};

/** For screen readers. */
export const nameOf = ({ direction, level }: Relation): string => WORDS[direction][level - 1]!;

export function relatedTo<Part extends Pick<Way, "from" | "to">>(selected: TaskId | undefined, ways: Part[]): Related<Part> {
  const tasks = new Map<TaskId, Relation>();
  if (selected === undefined) return { tasks, links: [], layers: [{ ways }] };
  const all = linksOf(ways);
  const needed = new Set(all.filter(({ to }) => to === selected).map(({ from }) => from));
  const waiting = new Set(all.filter(({ from }) => from === selected).map(({ to }) => to));
  const between = (from: TaskId, to: TaskId): Relation | undefined => {
    if (to === selected) return { direction: "needs", level: 1 };
    if (from === selected) return { direction: "waits", level: 1 };
    if (needed.has(to)) return { direction: "needs", level: 2 };
    return waiting.has(from) ? { direction: "waits", level: 2 } : undefined;
  };

  const links = all.flatMap(({ from, to }) => {
    const relation = between(from, to);
    return relation ? [{ from, to, relation }] : [];
  });
  for (const level of [1, 2] as const) {
    for (const { from, to, relation } of links) {
      const other = relation.direction === "needs" ? from : to;
      if (relation.level === level && !tasks.has(other)) tasks.set(other, relation);
    }
  }

  const rest: Part[] = [];
  const layers = RELATIONS.map((relation) => ({ relation, ways: [] as Part[] }));
  for (const way of ways) {
    // A part that several tasks share belongs to the closest one of them.
    const relations = way.to.flatMap((to) => between(way.from, to) ?? []);
    const closest = relations.find(({ level }) => level === 1) ?? relations[0];
    const layer = layers.find(({ relation: { direction, level } }) =>
      direction === closest?.direction && level === closest.level);
    (layer?.ways ?? rest).push(way);
  }
  return { tasks, links, layers: [{ ways: rest }, ...layers] };
}

/** How many tasks of each level the graph shows in this direction. */
export function countOf({ tasks }: Pick<Related, "tasks">, direction: Direction): [number, number] {
  const levels = [...tasks.values()].filter((one) => one.direction === direction).map(({ level }) => level);
  const first = levels.filter((level) => level === 1).length;
  return [first, levels.length - first];
}
