// Reads the changes of finished work. They are large, so they do not come with the live connection.

import { useEffect, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json" with { type: "json" };
import { send } from "./api";
import { problemIn } from "./status";
import type { AssignmentId, NewChanges, OpenReview, ProjectId, ToPage } from "./types";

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
const NO_ANSWER = texts.connection.no_answer.web;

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
  // Recommendations change nothing in the work, so the user can go on. But one about another
  // version says that there is one.
  const { advice, ...rest } = open ?? {};
  const known = reading.newest?.changes.commit;
  const isBehind = !!known && !!advice?.some(({ commit }) => commit !== known);
  useEffect(() => {
    if (isBehind) setAttempt((last) => last + 1);
  }, [isBehind]);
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
  }, [!!open, JSON.stringify(rest), attempt]);
  return [reading, () => setAttempt((last) => last + 1)];
}

export type Since = {
  /** `none` if there is nothing to compare. */
  state: "none" | "reading" | "read" | "failed";
  changes?: NewChanges;
  /** What went wrong. */
  problem: string;
};

/**
 * Reads what is new in a version since the last review, after its changes have arrived and only
 * once. Also returns what tries it again.
 */
export function useSince(
  project: ProjectId,
  work: AssignmentId,
  version: Changes | undefined,
  isReadable: boolean,
): [Since, () => void] {
  const commit = version?.was_reviewed ? version.commit : undefined;
  const [last, setLast] = useState<{ commit: string; since: Since }>();
  const [attempt, setAttempt] = useState(0);
  const known = last?.commit === commit ? last?.since : undefined;
  const isKnown = known?.state === "read" || known?.state === "none";
  useEffect(() => {
    if (!commit || !isReadable || isKnown) return;
    setLast(undefined);
    const leaving = new AbortController();
    const { signal } = leaving;
    const read = async (): Promise<Since> => {
      const answer = await send({ type: "read_since", project, work, commit }, { patience: PATIENCE, signal });
      if (answer.type !== "since") return { state: "failed", problem: problemIn(answer)?.[1] ?? NO_ANSWER };
      const { changes } = answer;
      return changes ? { state: "read", changes, problem: "" } : { state: "none", problem: "" };
    };
    void read()
      .catch((): Since => ({ state: "failed", problem: NO_ANSWER }))
      .then((since) => !signal.aborted && setLast({ commit, since }));
    return () => leaving.abort();
  }, [commit, isReadable, attempt]);
  const since: Since = commit ? known ?? { state: "reading", problem: "" } : { state: "none", problem: "" };
  return [since, () => setAttempt((last) => last + 1)];
}
