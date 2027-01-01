// Messages of the user to the architect, which begin with `@architect`. The page needs the rule
// while the user types, so it is the same as in `to_architect.rs` of the core, and `tests/to-architect.mjs`
// has the same cases. The texts come from the server.

import type { ToPage } from "./types";

/** Whether there is an architect, and why it does not get a message. */
export type Architect = Extract<ToPage, { type: "architect" }>;

/** A whole word at the beginning. A punctuation mark can follow it. */
const PREFIX = /^@architect[,:;.!?]*(?!\S)\s*/i;

/** What the user asks the architect with this text. It can be empty. Nothing if the text is for somebody else. */
export function questionIn(text: string): string | undefined {
  const all = text.trim();
  const prefix = PREFIX.exec(all)?.[0];
  return prefix === undefined ? undefined : all.slice(prefix.length);
}

/** The text as the conversation will have it, without the prefix. */
export const saidIn = (text: string) => questionIn(text) ?? text;

/**
 * Why the architect cannot get this text now, as a sentence. Nothing if it can, if the text is for
 * somebody else, or if nobody knows whether there is an architect: then the daemon says it.
 */
export function refusalOf(text: string, architect: Architect | undefined, isAsked: boolean): string | undefined {
  const question = questionIn(text);
  if (question === undefined || !architect) return undefined;
  if (!architect.is_there) return sentence(architect.not_set_up);
  if (!question) return sentence(architect.no_question);
  return isAsked ? sentence(architect.still_asked) : undefined;
}

const sentence = (text: string) => `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
