// The line at the end of a conversation while the architect is asked: for how long, and the button to
// stop it, which asks first.

import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./architect.module.css";
import { Dots } from "./dots";
import * as keys from "./keys.module.css";
import { carryOut } from "./sending";
import * as shimmer from "./shimmer.module.css";
import { COLORS } from "./status";
import { ENDED, type Stopping, stepOf } from "./stopping";
import type { TalkPlace } from "./talk";
import { durationOf } from "./when";

/** A second tap by accident must not reach the button that stops it. */
const TOO_SOON = 500;
/** How long it is said that there was nothing to stop. */
const LONG_ENOUGH = 10_000;

type Props = {
  place: TalkPlace;
  /** Which agent has asked, such as "the planner". Nothing if it was the user. */
  who: string | undefined;
  /** When, or nothing if the architect is not asked. */
  architectSince: number | null;
  /** Otherwise, the question can wait until the project goes on. */
  thinks: boolean;
};

export function ArchitectLine({ place, who, architectSince: since, thinks }: Props) {
  const [stopping, setStopping] = useState<Stopping>();
  const step = stepOf(stopping, since);
  const hasEnded = step === "ended";
  useEffect(() => {
    if (!hasEnded) return;
    const timer = setTimeout(() => setStopping(undefined), LONG_ENOUGH);
    return () => clearTimeout(timer);
  }, [hasEnded]);
  const question = useRef<HTMLDivElement>(null);
  // The line can be at the lower edge.
  useLayoutEffect(() => {
    if (step === "asks") question.current?.scrollIntoView({ block: "nearest" });
  }, [step]);

  const stop = async (asked: Stopping) => {
    const sent: Stopping = { since: asked.since, step: "sends" };
    setStopping(sent);
    const idea = typeof place.idea === "number" ? place.idea : null;
    const request = { type: "stop_architect", project: place.project, idea, since: asked.since } as const;
    const problem = await carryOut(request, texts.connection.no_answer_try_again.web);
    // The user can have asked about a newer question meanwhile.
    setStopping((now) => {
      if (now !== sent) return now;
      return problem === undefined ? { ...sent, step: "stops" } : { ...sent, step: "failed", problem };
    });
  };
  const isBusy = step === "sends" || step === "stops";
  return (
    <>
      {since !== null && (
        <div class={`${styles.line} ${thinks ? `${shimmer.working} ${shimmer.architect}` : ""}`}>
          {thinks ? <Dots /> : <span aria-hidden="true">○</span>}
          <p>
            <span class={shimmer.text} role="status">
              {thinks ? texts.architect.thinking : texts.architect.waiting}
            </span>
            <Time key={since} since={since} />
          </p>
          {step !== "asks" && (
            <button
              class={styles.stop}
              type="button"
              aria-label={texts.architect.stop_label.web}
              disabled={isBusy}
              onClick={() => setStopping({ since, step: "asks", at: Date.now() })}
            >
              {isBusy ? texts.architect.stopping.web : texts.conversation.stop_button}
            </button>
          )}
        </div>
      )}
      {stopping && step === "asks" && (
        <div ref={question} class={styles.question}>
          <p class={COLORS.bad} role="alert">
            Stop the architect? Its answer is lost{who && `, and ${who} goes on without the advice`}.
          </p>
          <button class={keys.key} type="button" onClick={() => setStopping(undefined)}>{texts.questions.no_wait}</button>
          <button
            class={keys.bad}
            type="button"
            onClick={() => Date.now() - (stopping.at ?? 0) > TOO_SOON && void stop(stopping)}
          >
            {texts.questions.yes_stop_architect}
          </button>
        </div>
      )}
      {hasEnded && <p class={styles.ended} role="status">{ENDED}</p>}
      {step === "failed" && <p class={`can-select ${styles.ended} ${COLORS.bad}`} role="alert">{stopping?.problem}</p>}
    </>
  );
}

/** On its own, because it changes each second. Screen readers do not say it each time. */
function Time({ since }: { since: number }) {
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => tick((count) => count + 1), 1000);
    return () => clearInterval(timer);
  }, []);
  return <span class={styles.time}>{durationOf(since)}</span>;
}
