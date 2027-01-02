// What every sheet does that decides about something: it sends the decision once, says what went
// wrong, and closes when the decision is made.

import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json" with { type: "json" };
import type { Decide } from "./decided";
import { carryOut } from "./sending";
import type { Frame } from "./sheet";
import type { About, FromPage, Project } from "./types";

const NO_ANSWER = texts.connection.no_answer_text_kept.web;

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
  /** What is sent leaves the sheet open, see `stay`. */
  isStaying: boolean;
  /** It does not wait for the user any more. */
  isOver: boolean;
  canSend: boolean;
  /** Why nothing can be decided. */
  notice: string;
  /** What went wrong when it was sent. */
  problem: string;
  /** Calls `onSent` and closes the sheet if it worked. The card then says `result`. */
  send: (about: About | undefined, result: string, request: FromPage, onSent: () => void) => Promise<void>;
  /** For what decides nothing: the sheet stays open. With `about`, the architect gets it. */
  stay: (about: About | undefined, request: FromPage) => Promise<void>;
};

export function useDecision(props: SheetProps, isWaiting: boolean, words: Words): Decision {
  const { frame, project, isCurrent, decide } = props;
  const [sending, setSending] = useState<"decision" | "other">();
  const isSending = sending !== undefined;
  const [problem, setProblem] = useState("");
  const isShown = useRef(true);
  useEffect(() => () => void (isShown.current = false), []);

  const isStopped = project.state === "stopped";
  const isOver = isCurrent && !isStopped && !isWaiting && !isSending;
  const canSend = isCurrent && !isStopped && isWaiting && !isSending;
  const send: Decision["send"] = async (about, result, request, onSent) => {
    if (!canSend) return;
    setProblem("");
    setSending("decision");
    const failed = await decide(about, result, () => carryOut(request, words.noAnswer ?? NO_ANSWER));
    if (failed === undefined) {
      onSent();
      // The user may have gone somewhere else meanwhile.
      if (isShown.current) frame.onLeave();
      return;
    }
    setProblem(failed);
    setSending(undefined);
  };
  const stay: Decision["stay"] = async (about, request) => {
    if (!canSend) return;
    setProblem("");
    setSending("other");
    const sent = () => carryOut(request, words.noAnswer ?? NO_ANSWER);
    setProblem((await decide(about, about ? null : "", sent)) ?? "");
    setSending(undefined);
  };
  const notice = isStopped ? words.stopped : isOver ? words.over : "";
  return { isSending, isStaying: sending === "other", isOver, canSend, notice, problem, send, stay };
}
