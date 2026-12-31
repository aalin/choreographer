// Reads the output of a worker: the newest entries again and again, and older ones and everything
// about one of them only when the user wants to see that.

import { useEffect, useRef, useState } from "preact/hooks";
import { ask } from "./api";
import { joined, type Log, runningIn } from "./log";
import type { AssignmentId, ProjectId, Whole } from "./types";

/** The time between an answer with the newest output and the next request. */
const PAUSE = 3_000;

/** Does it again and again until it returns nothing, but only while the page is visible. */
function repeat(read: (goOn: () => void) => () => void): () => void {
  let timer: number | undefined;
  let stop = () => {};
  const next = () => {
    clearTimeout(timer);
    stop();
    // Also when the phone is locked.
    if (document.visibilityState !== "visible") return;
    stop = read(() => (timer = setTimeout(next, PAUSE)));
  };
  const onVisible = () => next();
  next();
  document.addEventListener("visibilitychange", onVisible);
  return () => {
    document.removeEventListener("visibilitychange", onVisible);
    clearTimeout(timer);
    stop();
  };
}

export type Reading = {
  project: ProjectId;
  work: AssignmentId;
  canRead: boolean;
  /** Nothing until it is read. */
  log: Log | undefined;
  /** It could not be read the last time. */
  isLate: boolean;
  /** Reads what is before this entry until that has worked. Returns what ends it. */
  readBefore: (entry: string) => () => void;
};

/**
 * The output of this work, while `canRead`. It is read again and again while `isRunning`, and
 * otherwise until that has worked once. What was read stays.
 */
export function useOutput(
  project: ProjectId,
  work: AssignmentId | null,
  isRunning: boolean,
  canRead: boolean,
): Reading | undefined {
  const [read, setRead] = useState<{ work: AssignmentId | null; log?: Log; isLate: boolean }>({ work, isLate: false });
  const log = read.work === work ? read.log : undefined;
  const newest = useRef(log);
  newest.current = log;
  useEffect(() => {
    if (work === null || !canRead) return;
    return repeat((goOn) =>
      ask({ type: "read_output", project, work, running: runningIn(newest.current) }, (answer) => {
        const isRead = answer?.type === "output";
        setRead((last) => {
          const log = last.work === work ? last.log : undefined;
          return { work, log: isRead ? joined(log, answer) : log, isLate: !isRead };
        });
        if (isRunning || !isRead) goOn();
      }));
  }, [project, work, isRunning, canRead]);
  if (work === null) return undefined;
  const readBefore = (before: string) =>
    repeat((goOn) =>
      ask({ type: "read_older_output", project, work, before }, (answer) => {
        if (answer?.type !== "output") return goOn();
        setRead((last) => (last.work === work && last.log ? { ...last, log: joined(last.log, answer, before) } : last));
      }));
  return { project, work, canRead, log, isLate: read.work === work && read.isLate, readBefore };
}

/** What was read about entries, by their ID. It is also there when an entry is opened again. */
export type Wholes = Map<string, { whole: Whole | null; version: number | null }>;

export type Source = Pick<Reading, "project" | "work" | "canRead"> & { wholes: Wholes };

/**
 * Everything about an entry, which is read as soon as it is open, and again when the version
 * changes. Until then, the last one stays. Nothing if it is not read, and `null` if it is gone.
 */
export function useWhole(source: Source, entry: string, isOpen: boolean, version: number | undefined) {
  const { project, work, canRead, wholes } = source;
  const [, setCount] = useState(0);
  const wanted = useRef(version);
  wanted.current = version;
  const start = useRef(() => {});
  useEffect(() => {
    if (!isOpen || !canRead) return;
    let stop: (() => void) | undefined;
    // An answer that is on its way is never given up for a newer one, or a slow connection would
    // show nothing as long as the entry changes.
    start.current = () => {
      if (stop || wholes.get(entry)?.version === wanted.current) return;
      stop = repeat((goOn) => {
        const asked = wanted.current;
        return ask({ type: "read_entry", project, work, entry }, (answer) => {
          if (answer?.type !== "entry") return goOn();
          const { whole, version } = answer;
          // What was read stays when the daemon has dropped it.
          if (whole || !wholes.has(entry)) wholes.set(entry, { whole, version });
          stop?.();
          stop = undefined;
          setCount((last) => last + 1);
          if (whole && wanted.current !== asked) start.current();
        });
      });
    };
    start.current();
    return () => {
      start.current = () => {};
      stop?.();
    };
  }, [project, work, entry, isOpen, canRead]);
  useEffect(() => start.current(), [version]);
  return wholes.get(entry)?.whole;
}
