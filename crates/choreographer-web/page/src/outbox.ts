// What the user writes to the planner, and what is on its way there. Both survive a reload, because
// phones drop pages in the background. A message is never sent twice by itself.

import { send } from "./api";
import { keepDraft, readDraft, removeDraft } from "./drafts";
import { hold } from "./latest";
import { tooLongBy } from "./placed";
import type { Route } from "./route";
import { problemIn } from "./status";
import { Store } from "./store";
import type { FromPage, Message, ProjectId } from "./types";

/** A message that the conversation does not have yet. */
export type Told = {
  /** Only for the page. */
  key: number;
  text: string;
  at: number;
  /** The newest message at that time. */
  after: number;
  /** Nobody knows whether an `unknown` one has arrived. */
  phase: "sending" | "sent" | "failed" | "unknown";
  /** Why it was not sent. */
  problem?: string;
};

type Draft = { text: string; told: Told[] };

const requestOf = (project: ProjectId, text: string): FromPage => ({ type: "tell_planner", project, text });

export function isTooLong(project: ProjectId, text: string): boolean {
  return tooLongBy(requestOf(project, text.trim())) > 0;
}

export class Outbox extends Store {
  text = "";
  told: Told[] = [];
  private readonly place: Route;
  /** One after the other, so that they arrive in their order. */
  private queue = Promise.resolve();

  constructor(private readonly project: ProjectId) {
    super();
    this.place = { project, isPlanner: true };
    const draft = readDraft<Draft>(this.place);
    if (!draft) return;
    this.text = draft.text;
    // The page was gone before the answer came.
    this.told = draft.told.map((one) => (one.phase === "sending" ? { ...one, phase: "unknown" } : one));
  }

  write(text: string) {
    this.text = text;
    this.keep();
  }

  /** Sends the text. `newest` is the newest message of the conversation. */
  tell(newest: number) {
    const text = this.text.trim();
    const key = Math.max(0, ...this.told.map((one) => one.key)) + 1;
    this.told = [...this.told, { key, text, at: Date.now(), after: newest, phase: "sending" }];
    this.text = "";
    this.keep();
    // From now on, because it can wait for those before it.
    const release = hold();
    this.queue = this.queue.then(async () => {
      const result = await post(requestOf(this.project, text));
      this.told = this.told.map((one) => (one.key === key ? { ...one, ...result } : one));
      this.keep();
      release();
    });
  }

  /** Puts a message that was not sent back into the field, above what is there. */
  takeBack(key: number) {
    const one = this.told.find((one) => one.key === key);
    if (!one) return;
    this.told = this.told.filter((other) => other !== one);
    this.text = [one.text, this.text].filter((text) => text.trim()).join("\n\n");
    this.keep();
  }

  /** Forgets those that have arrived. */
  settle(messages: Message[]) {
    const told = notIn(messages, this.told);
    if (told === this.told) return;
    this.told = told;
    this.keep();
  }

  private keep() {
    if (this.text || this.told.length > 0) {
      keepDraft<Draft>(this.place, { text: this.text, told: this.told });
    } else {
      removeDraft(this.place);
    }
    this.changed();
  }
}

/** Those that the conversation does not have. The same list if it has none of them. */
export function notIn(messages: Message[], told: Told[]): Told[] {
  let rest = told;
  // Of two with the same text, the one that nobody has refused is the one that has arrived.
  const order = [...told].sort((a, b) => Number(a.phase === "unknown") - Number(b.phase === "unknown"));
  for (const { key, text } of order) {
    const one = rest.find((one) => one.key === key);
    if (!one || one.phase === "failed") continue;
    const found = messages.find(({ id, source }) => id > one.after && source === text);
    if (!found) continue;
    rest = rest
      .filter((other) => other !== one)
      .map((other) => (other.text === text ? { ...other, after: Math.max(other.after, found.id) } : other));
  }
  return rest;
}

async function post(request: FromPage): Promise<Pick<Told, "phase" | "problem">> {
  try {
    const answer = await send(request);
    if (answer.type === "done") return { phase: "sent" };
    if (answer.type === "failed") return { phase: "failed", problem: problemIn(answer)?.[1] };
  } catch {
    // Perhaps only the answer was lost.
  }
  return { phase: "unknown" };
}

/** They live as long as the page, so that an answer still counts when the user has gone elsewhere. */
const all = new Map<ProjectId, Outbox>();

export function outboxOf(project: ProjectId): Outbox {
  const outbox = all.get(project) ?? new Outbox(project);
  all.set(project, outbox);
  return outbox;
}
