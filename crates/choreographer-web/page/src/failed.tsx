import { useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { type SheetProps, useDecision } from "./decision";
import { Text } from "./details";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { LastOutput } from "./output";
import { WorkTitle, wordsOf } from "./number";
import type { Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { About, AssignmentId, OpenFailure, Section } from "./types";

type Props = SheetProps & {
  /** What is below the sheet. */
  place: Route;
  work: AssignmentId;
  /** All that has failed now. Nothing until the server has said it. */
  failures: OpenFailure[] | undefined;
  sections: Section[] | undefined;
};

/** Failed work, which the user lets try again or cancels. */
export function FailedSheet(props: Props) {
  const { frame, project, place, work, failures, sections, isCurrent } = props;
  const [isCancelling, setCancelling] = useState(false);
  const open = failures?.find((one) => one.work === work);
  // It stays readable when it is over.
  const last = useRef<OpenFailure>(undefined);
  if (open) last.current = open;
  const failure = last.current;
  const now = wordsOf(work, sections);
  const { isSending, isOver, canSend, notice, problem, send } = useDecision(props, !!open, {
    stopped: texts.deciding.stopped_work.web,
    over: `This work does not wait for your decision any more.${now ? ` Its state now: ${now}.` : ""}`,
    noAnswer: texts.connection.no_answer_try_again.web,
  });
  if (!failure) {
    return (
      <Sheet frame={frame} icon="failed" name={texts.failed.title.web} actions={<p role="status">{notice}</p>}>
        {!notice && <p class={COLORS.quiet}>{texts.failed.not_here.web}</p>}
      </Sheet>
    );
  }

  const about: About = { type: "work", id: work };
  const target = { project: project.id, work };
  const retry = () => send(about, "Trying again", { type: "retry_work", ...target }, () => {});
  const cancel = () => send(about, "Cancelled", { type: "cancel_work", ...target }, () => {});

  const isAsking = isCurrent && !notice && isCancelling;
  const why = !isCurrent
    ? texts.deciding.not_connected.web
    : notice || (isCancelling ? `Cancel the work on ${nameOf(failure)}? Its branch is kept.` : "");
  // What a second tap would hit is never what cancels.
  const buttons = isCancelling ? (
    <>
      <button key="no" class={keys.key} type="button" disabled={isSending} onClick={() => setCancelling(false)}>
        {texts.questions.no_keep}
      </button>
      <button key="yes" class={keys.bad} type="button" disabled={!canSend} onClick={cancel}>
        {isSending ? texts.buttons.sending.web : texts.questions.yes_cancel}
      </button>
    </>
  ) : (
    <>
      <button key="cancel" class={keys.bad} type="button" disabled={!canSend} onClick={() => setCancelling(true)}>
        {texts.buttons.cancel_work}
      </button>
      <button key="retry" class={keys.go} type="button" disabled={!canSend} onClick={retry}>
        {isSending ? texts.buttons.sending.web : texts.buttons.try_again}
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
    <Sheet frame={frame} icon="failed" name={texts.failed.title.web} actions={actions}>
      <h1 class={headings.title}><WorkTitle title={failure.from} tasks={failure.tasks} /></h1>
      {failure.reason.length > 0
        ? <Text name={texts.details.why_it_failed.web} blocks={failure.reason} />
        : (
          <section class={headings.part}>
            <h2 class={headings.section}>{texts.details.why_it_failed.web}</h2>
            <p class={COLORS.quiet}>{texts.failed.no_reason.web}</p>
          </section>
        )}
      <LastOutput
        key={work}
        above={{ ...place, project: project.id, failure: work }}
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
