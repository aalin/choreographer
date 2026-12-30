// Reads the changes of finished work. They are large, so they do not come with the live connection.

import { useEffect, useState } from "preact/hooks";
import { send } from "./api";
import { problemIn } from "./status";
import type { AssignmentId, OpenReview, ProjectId, ToPage } from "./types";

export type Changes = Extract<ToPage, { type: "review" }>;

/** What belongs together: a commit, and what the worker says about it. */
export type Version = { about: OpenReview; changes: Changes };

export type Reading = {
  /** While it is `reading`, nobody knows whether `newest` still is the newest. */
  state: "reading" | "read" | "failed";
  newest?: Version;
  /** What went wrong. */
  problem: string;
};

/** Git may have to compare many files before anything arrives. */
const PATIENCE = 30_000;
const NO_ANSWER = "The server did not answer.";

/**
 * Reads them as soon as the work waits and the page is connected, and again when `open` changes:
 * the work can have another commit then. Also returns what reads them once more.
 */
export function useReading(
  project: ProjectId,
  work: AssignmentId,
  open: OpenReview | undefined,
): [Reading, () => void] {
  const [reading, setReading] = useState<Reading>({ state: "reading", problem: "" });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    setReading((last) => ({ ...last, state: "reading", problem: "" }));
    if (!open) return;
    const leaving = new AbortController();
    const { signal } = leaving;
    const read = async (): Promise<Reading> => {
      const answer = await send({ type: "read_review", project, work }, { patience: PATIENCE, signal });
      if (answer.type === "review") {
        return { state: "read", newest: { about: open, changes: answer }, problem: "" };
      }
      return { state: "failed", problem: problemIn(answer)?.[1] ?? NO_ANSWER };
    };
    void read()
      .catch((): Reading => ({ state: "failed", problem: NO_ANSWER }))
      .then((now) => !signal.aborted && setReading((last) => ({ ...last, ...now })));
    return () => leaving.abort();
    // The server sends all reviews again when one of them changes.
  }, [JSON.stringify(open), attempt]);
  return [reading, () => setAttempt((last) => last + 1)];
}
