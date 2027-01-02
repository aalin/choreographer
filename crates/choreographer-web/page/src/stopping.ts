// How far the user is with stopping the architect. It is always about the question that they saw, and
// never about a newer one.

import texts from "../../../choreographer-texts/texts.json" with { type: "json" };

export type Stopping = {
  /** When that question was asked. */
  since: number;
  step: "asks" | "sends" | "stops" | "failed";
  /** When the user was asked whether to stop it. */
  at?: number;
  problem?: string;
};

/** Without a full stop, as in the TUI. The server says the same. */
export const ENDED = texts.notices.architect_ended;

/** What to show, if the question that waits now was asked at `since`. */
export function stepOf(stopping: Stopping | undefined, since: number | null): Stopping["step"] | "ended" | undefined {
  if (!stopping || stopping.since === since) return stopping?.step;
  // The server has not said yet whether it was in time.
  if (stopping.step === "sends" || stopping.step === "stops") return undefined;
  return "ended";
}
