// Finds out which messages to the planner have arrived. This only compares, so that Node can test
// it: `tests/images.mjs`.

import { questionIn, saidIn } from "./to-architect.ts";
import type { IdeaId, ListedIdea, Message } from "./types";
import type { Unsent } from "./unsent";

/** A message that the conversation does not have yet. */
export type Told = {
  /** Only for the page. */
  key: number;
  text: string;
  images: Unsent[];
  at: number;
  /** The newest message at that time. For one that begins an idea, the newest idea. */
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

/** A question to the architect is stored without its prefix. */
const contentOf = ({ text }: Told) => ({ said: saidIn(text), isQuestion: questionIn(text) !== undefined });

export function sortOut(messages: Message[], told: Told[]): Sorted {
  let left = told;
  const arrived: Sorted["arrived"] = [];
  const isSame = (one: Told, other: Told) => {
    const [some, others] = [contentOf(one), contentOf(other)];
    return some.said === others.said && some.isQuestion === others.isQuestion && areSame(one.images, other.images);
  };
  // Of two with the same content, the one that nobody has refused is the one that has arrived.
  const order = [...told].sort((a, b) => Number(a.phase === "unknown") - Number(b.phase === "unknown"));
  for (const { key } of order) {
    const one = left.find((one) => one.key === key);
    if (!one || one.phase === "failed" || one.phase === "waiting") continue;
    const { said, isQuestion } = contentOf(one);
    const found = messages.find(({ id, source, for_architect, images }) =>
      id > one.after && source === said && !!for_architect === isQuestion && areSame(images, one.images));
    if (!found) continue;
    arrived.push([one, found]);
    // The same message is never two of them, also not later.
    left = left
      .filter((other) => other !== one)
      .map((other) => (isSame(other, one) ? { ...other, after: Math.max(other.after, found.id) } : other));
  }
  return { left, arrived };
}

/** Characters of a title that is made from the first message. The same as in `idea.rs`. */
const TITLE = 80;

/** The title that the daemon gives to an idea which begins with this message. */
export function titleOf({ text, images }: Pick<Told, "text" | "images">): string {
  const line = saidIn(text).split("\n").map((line) => line.trim()).find(Boolean);
  if (!line) return images[0]?.name ?? "";
  const letters = [...line];
  return letters.length > TITLE ? `${letters.slice(0, TITLE).join("").trimEnd()}…` : line;
}

/** The messages that have begun an idea although nobody has answered, each with its idea. */
export function foundIdeas(ideas: Pick<ListedIdea, "id" | "title">[], told: Told[]): [Told, IdeaId][] {
  const found: [Told, IdeaId][] = [];
  for (const one of told) {
    if (one.phase !== "unknown") continue;
    const isFree = (id: IdeaId) => id > one.after && !found.some(([, other]) => other === id);
    const title = titleOf(one);
    // The oldest one, because the messages are in their order, too.
    const ids = ideas.filter((idea) => idea.title === title && isFree(idea.id)).map(({ id }) => id);
    if (ids.length > 0) found.push([one, Math.min(...ids)]);
  }
  return found;
}

export const notIn = (messages: Message[], told: Told[]) => sortOut(messages, told).left;
