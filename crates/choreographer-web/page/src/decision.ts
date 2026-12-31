// What every sheet does that decides about something: it sends the decision once, says what went
// wrong, and closes when the decision is made.

import { useEffect, useRef, useState } from "preact/hooks";
import type { Decide } from "./decided";
import { carryOut } from "./sending";
import type { Frame } from "./sheet";
import type { About, FromPage, Project } from "./types";

const NO_ANSWER = "The server did not answer. What you wrote is still here. Try again.";

/** What a sheet needs from the page of its project. */
export type SheetProps = {
  frame: Frame;
  project: Project;
  isCurrent: boolean;
  decide: Decide;
};

type Words = {
  /** Why nothing can be decided while the project is stopped. */
  stopped: string;
  /** What to say when it was decided elsewhere. */
  over: string;
  /** What to say without an answer, if the user cannot have written anything. */
  noAnswer?: string;
};

export type Decision = {
  isSending: boolean;
  /** It does not wait for the user any more. */
  isOver: boolean;
  canSend: boolean;
  /** Why nothing can be decided. */
  notice: string;
  /** What went wrong when it was sent. */
  problem: string;
  /** Calls `onSent` and closes the sheet if it worked. The card then says `result`. */
  send: (about: About | undefined, result: string, request: FromPage, onSent: () => void) => Promise<void>;
};

export function useDecision(props: SheetProps, isWaiting: boolean, words: Words): Decision {
  const { frame, project, isCurrent, decide } = props;
  const [isSending, setSending] = useState(false);
  const [problem, setProblem] = useState("");
  const isShown = useRef(true);
  useEffect(() => () => void (isShown.current = false), []);

  const isStopped = project.state === "stopped";
  const isOver = isCurrent && !isStopped && !isWaiting && !isSending;
  const canSend = isCurrent && !isStopped && isWaiting && !isSending;
  const send: Decision["send"] = async (about, result, request, onSent) => {
    if (!canSend) return;
    setProblem("");
    setSending(true);
    const failed = await decide(about, result, () => carryOut(request, words.noAnswer ?? NO_ANSWER));
    if (failed === undefined) {
      onSent();
      // The user may have gone somewhere else meanwhile.
      if (isShown.current) frame.onLeave();
      return;
    }
    setProblem(failed);
    setSending(false);
  };
  const notice = isStopped ? words.stopped : isOver ? words.over : "";
  return { isSending, isOver, canSend, notice, problem, send };
}
