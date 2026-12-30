// The conversation with the planner, as far as the page has heard it. It is not a part of `Heard`,
// because the text that the planner writes grows several times each second, and the tasks would be
// drawn again each time.

import { Store } from "./store";
import type { Block, Message, ToPage } from "./types";

/** The server sends 200 at first. The oldest ones go only now and then, because that moves the others. */
const MOST = 400;
const FEWEST = 200;

export class Conversation extends Store {
  /** Nothing until the server has sent them. */
  messages?: Message[];
  /** The planner has started a turn with all messages up to this one. */
  read = 0;
  /** What the planner does, if it works and writes nothing. */
  does: string | null = null;
  /** What it writes now. */
  writing: Block[] = [];

  hear({ messages, is_all, read, does, writing }: Extract<ToPage, { type: "conversation" }>) {
    if (is_all || !this.messages) {
      this.messages = messages;
    } else if (messages.length > 0) {
      const all = new Map([...this.messages, ...messages].map((message) => [message.id, message]));
      const sorted = [...all.values()].sort((a, b) => a.id - b.id);
      this.messages = sorted.length > MOST ? sorted.slice(-FEWEST) : sorted;
    }
    this.read = read;
    this.does = does;
    this.writing = [...this.writing.slice(0, writing.keep), ...writing.blocks];
    this.changed();
  }
}
