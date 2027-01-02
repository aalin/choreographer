// The times that count up on the page, such as "12m" after the state of a task. One timer is enough
// for all of them, and it rests while the page is hidden.

import { useEffect, useRef, useState } from "preact/hooks";
import * as styles from "./elapsed.module.css";
import type { Elapsed, TaskTimes } from "./types";
import { durationWords, startOf } from "./when";

/** What looks whether the text of each time has changed. */
const counting = new Set<() => void>();
let timer: number | undefined;

function runOrRest() {
  const isNeeded = counting.size > 0 && document.visibilityState === "visible";
  if (isNeeded) timer ??= setInterval(lookAtAll, 1000);
  else {
    clearInterval(timer);
    timer = undefined;
  }
}

const lookAtAll = () => counting.forEach((look) => look());

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") lookAtAll();
  runOrRest();
});

/** A text that depends on the time. Only draws it again when it is different. */
export function useCounting(textNow: () => string, isCounting: boolean): string {
  const [, setText] = useState("");
  const latest = useRef(textNow);
  latest.current = textNow;
  useEffect(() => {
    if (!isCounting) return;
    const look = () => setText(latest.current());
    look();
    counting.add(look);
    runOrRest();
    return () => {
      counting.delete(look);
      runOrRest();
    };
  }, [isCounting]);
  return textNow();
}

const isSince = (time: Elapsed | null) => time?.type === "since";

const wordsNow = (time: Elapsed) => (time.type === "since" ? durationWords(Date.now() - time.at) : time.words);

/** Screen readers never say what has the role of a timer by themselves, only where the user reads. */
export const roleOf = (isCounting: boolean) => (isCounting ? "timer" : undefined);

type Props = {
  /** Nothing is shown if it is not known. */
  time: Elapsed | null;
  /** What is between it and the words before it, such as ", ". It goes with the time if that has no room. */
  after?: string;
};

export function ElapsedTime({ time, after = "" }: Props) {
  const text = useCounting(() => (time ? wordsNow(time) : ""), isSince(time));
  return time && <span class={styles.time} role={roleOf(isSince(time))}>{after}{text}</span>;
}

/** When the work on a task started and ended, and how long it took. */
export function Times({ of: { started, ending, total, agents } }: { of: TaskTimes }) {
  const isCounting = isSince(total) || isSince(agents);
  const sums = useCounting(() => {
    if (!total) return "";
    // An agent that has just started has not worked yet, and the clocks of two devices differ.
    const hasWorked = agents && (agents.type === "over" || agents.at < Date.now());
    return `${wordsNow(total)} in total${hasWorked ? `, agents worked ${wordsNow(agents)}` : ""}`;
  }, isCounting);
  return (
    <div class={`can-select ${styles.times}`}>
      <p>Started {startOf(started)}{ending && `, ${ending.words} ${startOf(ending.at)}`}</p>
      {sums && <p role={roleOf(isCounting)}>{sums}</p>}
    </div>
  );
}
