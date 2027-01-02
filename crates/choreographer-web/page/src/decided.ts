// What the user has just decided stays in the Inbox for a moment, and says so, also if the server
// does not have it any more.

import { useState } from "preact/hooks";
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
};

type Item = Pick<Card, "key" | "project" | "name" | "need">;

type Decided = { item: Item; index: number; result: string; phase: Phase };

/**
 * Sends a decision with `carryOut`, which returns what went wrong. The card in the Inbox turns into
 * `result` after that. Without `about`, there is no card. Returns what went wrong as well.
 */
export type Decide = (
  about: About | undefined,
  result: string,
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

/** The cards of the Inbox, and what decides about those of a project. */
export function useDecided(projects: Waiting[]): [Card[], (project: ProjectId) => Decide] {
  const [decided, setDecided] = useState<Decided[]>([]);
  const items = projects.flatMap(({ project, name, needs }) =>
    needs.map((need): Item => ({ key: `${project} ${keyOf(need)}`, project, name, need })));
  const decideIn = (project: ProjectId): Decide => async (about, result, carryOut) => {
    const index = items.findIndex((item) =>
      about && item.project === project && item.need.about && isSame(item.need.about, about));
    const item = items[index];
    // It can be decided without a card, such as a question of paused work.
    if (!item) return feel(carryOut);
    const others = (all: Decided[]) => all.filter((one) => one.item.key !== item.key);
    const enter = (phase: Phase) => setDecided((all) => [...others(all), { item, index, result, phase }]);
    enter("sending");
    const failed = await feel(carryOut);
    if (failed !== undefined) {
      setDecided(others);
      return failed;
    }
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
  return [cardsOf(items, decided), decideIn];
}

function cardsOf(items: Item[], decided: Decided[]): Card[] {
  const cards: Card[] = items.filter(({ key }) => !decided.some(({ item }) => item.key === key));
  for (const { item, index, result, phase } of [...decided].sort((a, b) => a.index - b.index)) {
    if (phase === "gone") continue;
    const card = phase === "sending" ? item : { ...item, result, isLeaving: phase === "leaving" };
    cards.splice(index, 0, card);
  }
  return cards;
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
