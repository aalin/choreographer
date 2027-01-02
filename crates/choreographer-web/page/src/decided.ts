// What the user has just decided stays in the Inbox for a moment, and says so, also if the server
// does not have it any more. What they have left to the architect there stays until they leave the
// Inbox, so that they see what happens to it.

import { useEffect, useState } from "preact/hooks";
import type { About, Need, ProjectId, Waiting } from "./types";

/** How long it says what was decided. Its sheet slides away in the first part of this. */
const SHOWN = 1_700;
/** As long as the animation in `inbox.module.css`. */
const LEAVING = 160;
/** How long the server may take to leave it out. */
const LONGEST = 3_000;

type Phase = "sending" | "decided" | "leaving" | "gone";

export type Card = {
  key: string;
  project: ProjectId;
  /** What the project is called. */
  name: string;
  need: Need;
  /** Such as "Sent", once it is decided. */
  result?: string;
  isLeaving?: boolean;
  /** Since when the architect decides about it. */
  architectSince?: number | null;
  /** The architect had it, and it is over. The conversation has the decision. */
  wasHanded?: boolean;
};

/** Otherwise it only says what has happened to it. */
export const waitsForUser = ({ result, architectSince }: Card) => !result && architectSince === undefined;

type Item = Pick<Card, "key" | "project" | "name" | "need">;

/** What the user has left to the architect in the Inbox. */
export type Handed = {
  item: Item;
  index: number;
  /** The server has said so. Before, it can still be among what waits for the user. */
  isThere: boolean;
};

type Decided = { item: Item; index: number; result: string; phase: Phase };

/**
 * Sends a decision with `carryOut`, which returns what went wrong. The card in the Inbox turns into
 * `result` after that. Without a result, the architect gets it. Without `about`, there is no card.
 * Returns what went wrong as well.
 */
export type Decide = (
  about: About | undefined,
  result: string | null,
  carryOut: () => Promise<string | undefined>,
) => Promise<string | undefined>;

/** For the hand, where the browser can do it. Nothing else vibrates. */
const SENT = 25;
const FAILED = [40, 70, 40];

async function feel(carryOut: () => Promise<string | undefined>): Promise<string | undefined> {
  const failed = await carryOut();
  navigator.vibrate?.(failed === undefined ? SENT : FAILED);
  return failed;
}

const sleep = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

/** What is still shown of it. What waits for the user again is a normal card. */
export function follow(handed: Handed[], projects: Waiting[]): Handed[] {
  const next = handed.flatMap((one) => {
    const now = projects.find(({ project }) => project === one.item.project);
    const isIn = (needs: Need[] | undefined) => !!needs?.some((need) => keyOf(need) === keyOf(one.item.need));
    if (isIn(now?.with_architect)) return [one.isThere ? one : { ...one, isThere: true }];
    return one.isThere && isIn(now?.needs) ? [] : [one];
  });
  return next.length === handed.length && next.every((one, index) => one === handed[index]) ? handed : next;
}

/** The cards of the Inbox, and what decides about those of a project. */
export function useDecided(projects: Waiting[], isInInbox: boolean): [Card[], (project: ProjectId) => Decide] {
  const [decided, setDecided] = useState<Decided[]>([]);
  const [handed, setHanded] = useState<Handed[]>([]);
  useEffect(() => setHanded((all) => (isInInbox ? follow(all, projects) : all.length > 0 ? [] : all)), [projects, isInInbox]);
  const items = projects.flatMap(({ project, name, needs }) =>
    needs.map((need): Item => ({ key: `${project} ${keyOf(need)}`, project, name, need })));
  const decideIn = (project: ProjectId): Decide => async (about, result, carryOut) => {
    const isIt = (item: Item) =>
      !!about && item.project === project && !!item.need.about && isSame(item.need.about, about);
    const place = items.findIndex(isIt);
    const before = handed.find(({ item }) => isIt(item));
    const item = items[place] ?? before?.item;
    // It can be decided without a card, such as a question of paused work.
    if (!item) return feel(carryOut);
    const index = place < 0 ? before!.index : place;
    const others = <Kind extends { item: Item }>(all: Kind[]) => all.filter((one) => one.item.key !== item.key);
    if (result === null) {
      if (!isInInbox) return feel(carryOut);
      // Before the answer, because the server can say it first.
      setHanded((all) => [...others(all), { item, index, isThere: false }]);
      const failed = await feel(carryOut);
      if (failed !== undefined) setHanded(others);
      return failed;
    }
    const enter = (phase: Phase) => setDecided((all) => [...others(all), { item, index, result, phase }]);
    enter("sending");
    const failed = await feel(carryOut);
    if (failed !== undefined) {
      setDecided(others);
      return failed;
    }
    setHanded(others);
    void (async () => {
      enter("decided");
      await sleep(SHOWN);
      enter("leaving");
      await sleep(LEAVING);
      enter("gone");
      await sleep(LONGEST);
      setDecided(others);
    })();
    return undefined;
  };
  return [cardsOf(items, decided, handed, projects), decideIn];
}

function cardsOf(items: Item[], decided: Decided[], handed: Handed[], projects: Waiting[]): Card[] {
  const isIn = (all: { item: Item }[], key: string) => all.some(({ item }) => item.key === key);
  const cards: Card[] = items.filter(({ key }) => !isIn(decided, key));
  const others = handed.flatMap(({ item, index }) => {
    const isShown = items.some(({ key }) => key === item.key) || isIn(decided, item.key);
    return isShown ? [] : [{ index, card: handedCard(item, projects) }];
  });
  for (const { item, index, result, phase } of decided) {
    if (phase === "gone") continue;
    const card = phase === "sending" ? item : { ...item, result, isLeaving: phase === "leaving" };
    others.push({ index, card });
  }
  for (const { index, card } of others.sort((a, b) => a.index - b.index)) cards.splice(index, 0, card);
  return cards;
}

/** One that does not wait for the user: the architect has it, or it is over. */
export function handedCard(item: Item, projects: Waiting[]): Card {
  const now = projects.find(({ project }) => project === item.project);
  const need = now?.with_architect.find((need) => keyOf(need) === keyOf(item.need));
  if (need) return { ...item, architectSince: need.since };
  // While the project is not open, nobody knows what happens to it.
  return now ? { ...item, result: "Decided", wasHanded: true } : { ...item, architectSince: null };
}

function isSame(one: About, other: About): boolean {
  return nameOf(one) === nameOf(other);
}

function nameOf(about: About): string {
  const work = about.type === "question" ? about.work : "";
  const version = about.type === "approach" ? about.version : "";
  return `${about.type} ${work} ${about.id} ${version}`;
}

/** An idea can be there twice, with questions and with a draft. */
function keyOf({ words, title, about }: Need): string {
  if (!about) return `${words} ${title}`;
  return `${words} ${nameOf(about)}`;
}
