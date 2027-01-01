// Which ideas have an answer that the user has not seen on this device, and how many ideas wait for
// them. It is the rule of the TUI.

import type { SeenIdeas } from "./known";
import type { IdeaId, ListedIdea } from "./types";

type Answered = Pick<ListedIdea, "id" | "status" | "answered_at" | "changed_at">;

const isOpen = ({ status }: Pick<ListedIdea, "status">) => status !== "planned" && status !== "closed";

export function hasNew(idea: Answered, seen: SeenIdeas): boolean {
  const last = seen[idea.id];
  return isOpen(idea) && last !== undefined && idea.answered_at > last;
}

/** The same with `shown`, which the user sees now. What the device hears of for the first time is not new. */
export function seenWith(ideas: Answered[], seen: SeenIdeas, shown?: IdeaId): SeenIdeas {
  const next: SeenIdeas = {};
  for (const { id, answered_at, changed_at } of ideas) {
    const last = seen[id] ?? Math.max(answered_at, changed_at);
    next[id] = id === shown ? Math.max(last, answered_at) : last;
  }
  const isSame = Object.keys(seen).length === ideas.length && ideas.every(({ id }) => seen[id] === next[id]);
  return isSame ? seen : next;
}

/** How many ideas wait for the user. */
export const waitingIdeas = (ideas: ListedIdea[], seen: SeenIdeas): number =>
  // As long as the architect is asked, the agent goes on by itself.
  ideas.filter((idea) => idea.waits || (idea.status !== "asks_architect" && hasNew(idea, seen))).length;
