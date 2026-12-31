// The entries of the browser's history that belong to a route, and how to get from one to another.
// This only calculates, so that Node can test it. `route.ts` carries it out.

import type { Route } from "./route";

/** The key of an image that is not sent yet, if this text from an address is one. */
export function keyIn(text: string | null): string | undefined {
  // As `crypto.randomUUID` makes them.
  return text && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(text) ? text : undefined;
}

export function addressOf(route: Route): string {
  const { project, isPlanner, view, question, proposal, approach, review, failure, task, usage, image, unsent } = route;
  if (project === undefined) return location.pathname;
  const address = `#project=${project}${isPlanner ? "&planner" : ""}${view ? `&${view}` : ""}`;
  if (image !== undefined) return `${address}&image=${image}`;
  if (unsent !== undefined) return `${address}&unsent=${unsent}`;
  if (usage) return `${address}&usage`;
  if (proposal !== undefined) return `${address}&proposal=${proposal}`;
  if (review !== undefined) return `${address}&review=${review}`;
  if (failure !== undefined) return `${address}&failure=${failure}`;
  if (task !== undefined) return `${address}&task=${task}`;
  if (approach) return `${address}&work=${approach.work}&approach=${approach.version}`;
  if (!question) return address;
  const work = question.work === null ? "" : `&work=${question.work}`;
  return `${address}${work}&question=${question.id}`;
}

/**
 * The addresses from the list of projects down to this route: going back leaves one after the other.
 * The planner takes the place of the plan. The board and the graph are below the list of tasks.
 */
export function entriesOf(route: Route): string[] {
  const { project, isPlanner, view } = route;
  const entries = [addressOf({})];
  if (project === undefined) return entries;
  entries.push(addressOf(isPlanner ? { project, isPlanner, view } : { project }));
  if (view && !isPlanner) entries.push(addressOf({ project, view }));
  const own = addressOf(route);
  if (entries.at(-1) !== own) entries.push(own);
  return entries;
}

export type Way = {
  /** So many entries are left first. */
  back: number;
  /** Then this takes the place of the entry that is reached. */
  over?: string;
  /** Then these follow. */
  below: string[];
};

/** How the history gets from these entries to those. What both have in common stays. */
export function wayTo(from: string[], to: string[]): Way {
  let same = 0;
  while (same < from.length && same < to.length && from[same] === to[same]) same += 1;
  const isOver = same < from.length && same < to.length;
  return {
    back: from.length - same - (isOver ? 1 : 0),
    over: isOver ? to[same] : undefined,
    below: to.slice(isOver ? same + 1 : same),
  };
}
