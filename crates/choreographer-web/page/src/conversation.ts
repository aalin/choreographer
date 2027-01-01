// The conversation with the planner, as far as the page has heard it. It is not a part of `Heard`,
// because the text that the planner writes grows several times each second, and the tasks would be
// drawn again each time.

import { Store } from "./store";
import type { Block, Message, SeenPicture, SessionState, ToPage } from "./types";

/** The server sends 200 at first. The oldest ones go only now and then, because that moves the others. */
const MOST = 400;
const FEWEST = 200;

export class Conversation extends Store {
  /** Nothing until the server has sent them. */
  messages?: Message[];
  /** Those that the planner opened, in this order. */
  images: SeenPicture[] = [];
  /** The planner has started a turn with all messages up to this one. */
  read = 0;
  /** What the planner does, if it works and writes nothing. */
  does: string | null = null;
  /** What it writes now. */
  writing: Block[] = [];
  /** Whether it can start fresh. Nothing if it has no session. */
  session: SessionState | null = null;
  /** When the question was asked that the architect has not answered yet. */
  architectSince: number | null = null;

  hear({ messages, seen, is_all, read, does, writing, session, architect_since }: Extract<ToPage, { type: "conversation" }>) {
    if (is_all || !this.messages) {
      this.messages = messages;
      this.images = [];
    } else if (messages.length > 0) {
      const all = new Map([...this.messages, ...messages].map((message) => [message.id, message]));
      const sorted = [...all.values()].sort((a, b) => a.id - b.id);
      this.messages = sorted.length > MOST ? sorted.slice(-FEWEST) : sorted;
      if (sorted.length > MOST) {
        const oldest = this.messages[0]!.id;
        this.images = this.images.filter(({ after }) => after >= oldest);
      }
    }
    if (seen.length > 0) this.images = [...this.images, ...seen];
    this.read = read;
    this.does = does;
    this.session = session;
    this.architectSince = architect_since;
    this.writing = [...this.writing.slice(0, writing.keep), ...writing.blocks];
    this.changed();
  }
}
