// Answers and comments that were not sent yet. They survive a reload, because phones drop pages in the
// background.

import { addressOf, type Route } from "./route";
import type { Answer, QuestionPart } from "./types";

/** What the user has chosen and written for one part of a question. */
export type PartDraft = {
  /** Count from 1, like those of `Answer`. */
  options: number[];
  /** The own answer counts. Its text stays when the user chooses something else. */
  hasOwn: boolean;
  own: string;
  comment: string;
};

export const EMPTY: PartDraft = { options: [], hasOwn: false, own: "", comment: "" };

/** What each sheet keeps is its own matter. Its address says what it is about. */
const keyOf = (place: Route) => `draft ${addressOf(place)}`;

export function readDraft<Draft>(place: Route): Draft | undefined {
  const text = sessionStorage.getItem(keyOf(place));
  return text === null ? undefined : JSON.parse(text);
}

export function keepDraft<Draft>(place: Route, draft: Draft) {
  try {
    sessionStorage.setItem(keyOf(place), JSON.stringify(draft));
  } catch {
    // The storage is full. The page still has everything until it is loaded again.
  }
}

export function removeDraft(place: Route) {
  sessionStorage.removeItem(keyOf(place));
}

/** Nothing if this part has no answer yet. */
export function answerOf(draft: PartDraft, part: QuestionPart, number: number): Answer | undefined {
  // Without options, there is nothing else to choose.
  const own = draft.hasOwn || part.options.length === 0 ? draft.own.trim() : "";
  if (draft.options.length === 0 && !own) return undefined;
  if (draft.hasOwn && !own) return undefined;
  // The box for it is only there with an option.
  const comment = draft.options.length > 0 ? draft.comment.trim() : "";
  return { question: number, options: draft.options, own, comment };
}
