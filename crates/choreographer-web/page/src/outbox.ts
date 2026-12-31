// What the user writes to the planner, and what is on its way there. Both survive a reload, because
// phones drop pages in the background. A message is never sent twice by itself.

import { send, sendImage } from "./api";
import { sortOut, type Told } from "./arrived";
import { withCode } from "./code";
import { keepDraft, readDraft, removeDraft } from "./drafts";
import { hold } from "./latest";
import { give } from "./pictures";
import { tooLongBy } from "./placed";
import type { Route } from "./route";
import { shrink, Unusable } from "./shrink";
import { problemIn } from "./status";
import { Store } from "./store";
import type { FromPage, Message, ProjectId } from "./types";
import { blobOf, bringBack, dropImage, keepImage, type Unsent, urlOf } from "./unsent";

type Draft = { text: string; images?: Unsent[]; told: (Omit<Told, "images"> & { images?: Unsent[] })[] };

/** The same as in `image.rs`. */
const MOST = 10;
const TOO_MANY = `A message has room for ${MOST} images, so the others were left out.`;

const requestOf = (project: ProjectId, text: string, images: string[]): FromPage =>
  ({ type: "tell_planner", project, text, images });

export function isTooLong(project: ProjectId, text: string): boolean {
  // With as many tokens as there can be.
  return tooLongBy(requestOf(project, text.trim(), Array(MOST).fill("0".repeat(64)))) > 0;
}

export class Outbox extends Store {
  text = "";
  /** The images for the next message. */
  images: Unsent[] = [];
  /** What went wrong with images, for the user. */
  problem = "";
  told: Told[] = [];
  /** Something was put into the text elsewhere, so the user goes on writing here. */
  wantsFocus = false;
  private readonly place: Route;
  /** One after the other, so that they arrive in their order. */
  private queue = Promise.resolve();
  /** The same for making images smaller, because a large photo needs much memory. */
  private preparing = Promise.resolve();

  constructor(private readonly project: ProjectId) {
    super();
    this.place = { project, isPlanner: true };
    const draft = readDraft<Draft>(this.place);
    if (!draft) return;
    this.text = draft.text;
    this.images = draft.images ?? [];
    // The page was gone before the answer came, or before it has sent them.
    this.told = draft.told.map(({ images = [], ...one }): Told => {
      if (one.phase === "sending") return { ...one, images, phase: "unknown" };
      if (one.phase !== "waiting") return { ...one, images };
      return { ...one, images, phase: "failed", problem: "The page was closed before that." };
    });
    void this.restore();
  }

  /** Whether all images can be sent. */
  get isReady(): boolean {
    return this.images.every(({ key }) => urlOf(key));
  }

  write(text: string) {
    this.text = text;
    this.keep();
  }

  /** Puts a file, or a line such as `src/orders.rs:12`, behind what the user has written. */
  mention(place: string) {
    this.wantsFocus = true;
    this.write(withCode(this.text, place));
  }

  add(files: File[]) {
    if (files.length === 0) return;
    const room = MOST - this.images.length;
    this.problem = files.length > room ? TOO_MANY : "";
    for (const file of files.slice(0, room)) {
      const image = { key: crypto.randomUUID(), name: file.name || "image" };
      this.images = [...this.images, image];
      const release = hold();
      this.preparing = this.preparing.then(async () => {
        await this.prepare(image, file);
        release();
      });
    }
    this.keep();
  }

  remove(key: string) {
    this.images = this.images.filter((one) => one.key !== key);
    this.problem = "";
    dropImage(key);
    this.keep();
  }

  /** Sends the text and the images. `newest` is the newest message of the conversation. */
  tell(newest: number) {
    const { images } = this;
    const text = this.text.trim();
    const key = Math.max(0, ...this.told.map((one) => one.key)) + 1;
    this.told = [...this.told, { key, text, images, at: Date.now(), after: newest, phase: "waiting" }];
    this.text = this.problem = "";
    this.images = [];
    this.keep();
    // From now on, because it can wait for those before it.
    const release = hold();
    this.queue = this.queue.then(async () => {
      this.change(key, await this.deliver(key, text, images));
      release();
    });
  }

  /** Puts a message that was not sent back into the field, above what is there. */
  takeBack(key: number) {
    const one = this.told.find((one) => one.key === key);
    if (!one) return;
    this.told = this.told.filter((other) => other !== one);
    this.text = [one.text, this.text].filter((text) => text.trim()).join("\n\n");
    const images = [...one.images, ...this.images];
    this.images = images.slice(0, MOST);
    this.problem = images.length > MOST ? TOO_MANY : "";
    for (const { key } of images.slice(MOST)) dropImage(key);
    // Some may be gone since the page was loaded again.
    void this.restore();
    this.keep();
  }

  /** Forgets those that have arrived. */
  settle(messages: Message[]) {
    const { left, arrived } = sortOut(messages, this.told);
    if (arrived.length === 0) return;
    for (const [{ images }, message] of arrived) {
      images.forEach(({ key }, index) => {
        const blob = blobOf(key);
        // So it does not have to be loaded, and nobody sees it go for a moment.
        if (blob) give(this.project, message.images[index]!.id, blob);
        dropImage(key);
      });
    }
    this.told = left;
    this.keep();
  }

  private async prepare(image: Unsent, file: File) {
    const isWanted = () => this.images.includes(image);
    try {
      const blob = isWanted() && (await shrink(file));
      // The user can have removed it meanwhile.
      if (blob && isWanted()) await keepImage(image.key, blob);
    } catch (error) {
      if (!isWanted()) return;
      this.images = this.images.filter((one) => one !== image);
      this.report(error instanceof Unusable ? error.message : `${image.name} could not be added.`);
    }
    // Or while it was stored.
    if (!isWanted()) dropImage(image.key);
    this.keep();
  }

  private report(problem: string) {
    this.problem = [this.problem, problem].filter(Boolean).join(" ");
  }

  /** Gets the images back that were stored before the page was loaded again. */
  private async restore() {
    const release = hold();
    // Only those of now: what is added meanwhile was never stored before.
    const keys = [...this.images, ...this.told.flatMap(({ images }) => images)].map(({ key }) => key);
    await this.preparing;
    const missing = await bringBack(keys);
    const gone = this.images.filter(({ key }) => missing.has(key));
    if (gone.length > 0) {
      this.images = this.images.filter((one) => !gone.includes(one));
      this.report(`${gone.map(({ name }) => name).join(", ")} could not be kept. Add it again.`);
    }
    this.keep();
    release();
  }

  private change(key: number, change: Partial<Told>) {
    this.told = this.told.map((one) => (one.key === key ? { ...one, ...change } : one));
    this.keep();
  }

  /** Uploads the images and then sends the message. Until that, it was certainly not sent. */
  private async deliver(key: number, text: string, images: Unsent[]): Promise<Partial<Told>> {
    const tokens: string[] = [];
    const named: Unsent[] = [];
    for (const image of images) {
      const failed = (problem: string) => ({ phase: "failed" as const, problem });
      const blob = blobOf(image.key);
      if (!blob) return failed(`${image.name} is not there any more.`);
      try {
        const answer = await sendImage(this.project, image.name, blob);
        if (answer.type !== "uploaded") return failed(problemIn(answer)?.[1] ?? "The server gave an unexpected answer.");
        tokens.push(answer.token);
        // The conversation will have this name, and `sortOut` compares it.
        named.push({ ...image, name: answer.name });
      } catch {
        return failed(`${image.name} could not be uploaded.`);
      }
    }
    // Stored before it is sent, or a page that is loaded again could say that it was not sent.
    this.change(key, { phase: "sending", images: named });
    return post(requestOf(this.project, text, tokens));
  }

  private keep() {
    const { text, images, told } = this;
    if (text || images.length > 0 || told.length > 0) keepDraft<Draft>(this.place, { text, images, told });
    else removeDraft(this.place);
    this.changed();
  }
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
