import { useRef, useState } from "preact/hooks";
import { type SheetProps, useDecision } from "./decision";
import { Text } from "./details";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { LastOutput } from "./output";
import { WorkTitle, wordsOf } from "./number";
import type { ViewName } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { About, AssignmentId, OpenFailure, Section } from "./types";

type Props = SheetProps & {
  /** The graph or the board is below it. */
  view: ViewName | undefined;
  work: AssignmentId;
  /** All that has failed now. Nothing until the server has said it. */
  failures: OpenFailure[] | undefined;
  sections: Section[] | undefined;
};

/** Failed work, which the user lets try again or cancels. */
export function FailedSheet(props: Props) {
  const { frame, project, view, work, failures, sections, isCurrent } = props;
  const [isCancelling, setCancelling] = useState(false);
  const open = failures?.find((one) => one.work === work);
  // It stays readable when it is over.
  const last = useRef<OpenFailure>(undefined);
  if (open) last.current = open;
  const failure = last.current;
  const now = wordsOf(work, sections);
  const { isSending, isOver, canSend, notice, problem, send } = useDecision(props, !!open, {
    stopped: "The project is stopped. Start it to decide about this work.",
    over: `This work does not wait for your decision any more.${now ? ` Its state now: ${now}.` : ""}`,
    noAnswer: "The server did not answer. Try again.",
  });
  if (!failure) {
    return (
      <Sheet frame={frame} icon="failed" name="Failed" actions={<p role="status">{notice}</p>}>
        {!notice && <p class={COLORS.quiet}>The failed work is not here yet.</p>}
      </Sheet>
    );
  }

  const about: About = { type: "work", id: work };
  const target = { project: project.id, work };
  const retry = () => send(about, "Trying again", { type: "retry_work", ...target }, () => {});
  const cancel = () => send(about, "Cancelled", { type: "cancel_work", ...target }, () => {});

  const isAsking = isCurrent && !notice && isCancelling;
  const why = !isCurrent
    ? "You can decide when the page is connected."
    : notice || (isCancelling ? `Cancel the work on ${nameOf(failure)}? Its branch is kept.` : "");
  // What a second tap would hit is never what cancels.
  const buttons = isCancelling ? (
    <>
      <button key="no" class={keys.key} type="button" disabled={isSending} onClick={() => setCancelling(false)}>
        No, keep it
      </button>
      <button key="yes" class={keys.bad} type="button" disabled={!canSend} onClick={cancel}>
        {isSending ? "Sending..." : "Yes, cancel it"}
      </button>
    </>
  ) : (
    <>
      <button key="cancel" class={keys.bad} type="button" disabled={!canSend} onClick={() => setCancelling(true)}>
        Cancel the work
      </button>
      <button key="retry" class={keys.go} type="button" disabled={!canSend} onClick={retry}>
        {isSending ? "Sending..." : "Try again"}
      </button>
    </>
  );
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={isAsking ? COLORS.bad : COLORS.quiet} role="status">{why}</p>
      {!isOver && buttons}
    </>
  );
  return (
    <Sheet frame={frame} icon="failed" name="Failed" actions={actions}>
      <h1 class={headings.title}><WorkTitle title={failure.from} tasks={failure.tasks} /></h1>
      {failure.reason.length > 0
        ? <Text name="Why it failed" blocks={failure.reason} />
        : (
          <section class={headings.part}>
            <h2 class={headings.section}>Why it failed</h2>
            <p class={COLORS.quiet}>The reason is not known.</p>
          </section>
        )}
      <LastOutput
        key={work}
        above={{ project: project.id, view, failure: work }}
        work={work}
        canRead={isCurrent && project.state !== "stopped" && !!open}
      />
    </Sheet>
  );
}

/** What the TUI calls this work in its question. */
function nameOf({ from, tasks }: OpenFailure): string {
  if (tasks.length === 0) return `"${from}"`;
  return `${tasks.length === 1 ? "task" : "tasks"} ${tasks.join(", ")}`;
}
