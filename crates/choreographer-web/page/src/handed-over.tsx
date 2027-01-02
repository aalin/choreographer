// Leaving a proposal or a question to the architect, and taking it back, in the words and with the
// rules of the TUI.

import { useEffect, useState } from "preact/hooks";
import type { Decision } from "./decision";
import { Dots } from "./dots";
import { ElapsedTime } from "./elapsed";
import * as styles from "./handed-over.module.css";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import { Markdown } from "./markdown";
import * as message from "./message.module.css";
import { Problem } from "./notice";
import type { Route } from "./route";
import * as shimmer from "./shimmer.module.css";
import { COLORS, startsRuns } from "./status";
import type { About, Handed, OpenQuestion, Project, WithArchitect } from "./types";

/** A second tap by accident must not reach the button that stops it. */
const TOO_SOON = 500;

/** What is kept on the device can be from before there was a state. */
type State = WithArchitect | null | undefined;

/** Since when it decides. Nothing if it does not. */
export const decidingSince = (state: State) => (state?.type === "deciding" ? state.since : undefined);

/** Without the project, nobody knows whether it has started. */
export const decidingWords = (project: Project | undefined) =>
  project && startsRuns(project) ? "The architect decides this" : "Waiting for the architect";

type Props = {
  project: Project;
  state: State;
  what: Handed;
  /** The card in the Inbox that is about it. */
  about: About;
  /** Whether there is an architect. */
  isThere: boolean;
  decision: Decision;
};

/**
 * What is above the other buttons, and what takes the place of all of them while the user is asked
 * whether to stop more than this.
 */
export function useArchitect({ project, state, what, about, isThere, decision }: Props) {
  const { canSend, isStaying, stay } = decision;
  const since = decidingSince(state);
  const [asked, setAsked] = useState<{ since: number; at: number }>();
  useEffect(() => setAsked(undefined), [since]);

  const takeBack = () => {
    setAsked(undefined);
    if (since !== undefined) void stay(undefined, { type: "take_back", project: project.id, what, since });
  };
  const isAsking = asked !== undefined && asked.since === since;
  const question = isAsking && (
    <>
      <p key="ask" class={COLORS.bad} role="alert">
        Take this back? The architect also has something else to decide or to answer here, and that stops, too.
      </p>
      <button key="wait" class={keys.key} type="button" onClick={() => setAsked(undefined)}>No, wait for it</button>
      <button
        key="stop"
        class={keys.bad}
        type="button"
        disabled={!canSend}
        onClick={() => Date.now() - asked.at > TOO_SOON && takeBack()}
      >
        Yes, stop all of it
      </button>
    </>
  );

  if (since === undefined) {
    const line = isThere && (
      <button
        key="architect"
        class={styles.handOver}
        type="button"
        disabled={!canSend}
        onClick={() => void stay(about, { type: "hand_over", project: project.id, what })}
      >
        {isStaying ? "Sending..." : "Let the architect decide"}
      </button>
    );
    return { line, question };
  }
  const stopsMore = state?.type === "deciding" && state.stops_more;
  const line = (
    <div key="architect" class={styles.line}>
      <Deciding project={project} since={since} />
      <button
        class={keys.key}
        type="button"
        disabled={!canSend}
        onClick={() => (stopsMore ? setAsked({ since, at: Date.now() }) : takeBack())}
      >
        {isStaying ? "Sending..." : "Take it back"}
      </button>
    </div>
  );
  return { line, question };
}

/** Says that it decides, and for how long. */
function Deciding({ project, since }: { project: Project; since: number }) {
  const thinks = startsRuns(project);
  return (
    <div class={`${styles.deciding} ${thinks ? `${shimmer.working} ${shimmer.architect}` : ""}`}>
      {thinks ? <Dots /> : <span aria-hidden="true">○</span>}
      <p>
        <span class={shimmer.text} role="status">{decidingWords(project)}</span>
        <ElapsedTime time={{ type: "since", at: since }} after=", " />
      </p>
    </div>
  );
}

/** Its advice, or why there is no decision. Nothing while it decides. */
export function Outcome({ state }: { state: State }) {
  switch (state?.type) {
    case "left_to_user":
      return (
        <section class={styles.advice}>
          <h2 class={headings.label}>The architect leaves this to you</h2>
          <Markdown blocks={state.advice} />
        </section>
      );
    case "failed":
      return <div class={styles.failed}><Problem isWarning>{state.why}</Problem></div>;
    default:
      return null;
  }
}

/** In the place of the buttons, if it was over while the architect had it. */
export function WhereDecided({ state, chat }: { state: State; chat: Route }) {
  if (decidingSince(state) === undefined) return null;
  return <PageLink class={`${keys.key} ${styles.chat}`} to={chat}>Read what was decided</PageLink>;
}

/** Below a question in a conversation. Its sheet has the rest, also if the architect has it now. */
export function AnswerLink({ to, question }: { to: Route; question: OpenQuestion | undefined }) {
  const isDeciding = decidingSince(question?.architect) !== undefined;
  return (
    <PageLink class={`${message.answer} ${isDeciding ? message.deciding : ""}`} to={to}>
      {isDeciding ? "The architect decides" : "Answer"}
    </PageLink>
  );
}
