import { useRef } from "preact/hooks";
import type { Conversation } from "./conversation";
import { type SheetProps, useDecision } from "./decision";
import * as keys from "./keys.module.css";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import { useStore } from "./store";
import type { Project, SessionState } from "./types";

/** Asks before the planner writes notes and goes on with them in a new session. */
export function FreshSheet(props: SheetProps & { conversation: Conversation }) {
  const { frame, project, conversation } = props;
  useStore(conversation);
  const { messages, session } = conversation;
  // The session comes with the messages.
  const isCurrent = props.isCurrent && !!messages;
  const question = session?.type === "goes_on" ? session.question : undefined;
  // It stays readable when it is over.
  const last = useRef<string>(undefined);
  if (question) last.current = question;
  const canStart = !!question && project.state !== "paused";
  const { isSending, isOver, canSend, notice, problem, send } = useDecision({ ...props, isCurrent }, canStart, {
    stopped: "The project is stopped. Start it to let the planner start fresh.",
    over: whyNot(project, session),
    noAnswer: "The server did not answer. Look at the conversation, and try again.",
  });
  const start = () => send(undefined, "", { type: "start_fresh", project: project.id }, () => {});
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={COLORS.quiet} role="status">
        {isCurrent ? notice : "You can decide when the page is connected."}
      </p>
      {!isOver && (
        <>
          <button key="no" class={keys.key} type="button" disabled={isSending} onClick={frame.onLeave}>
            No, go on
          </button>
          <button key="yes" class={keys.go} type="button" disabled={!canSend} onClick={start}>
            {isSending ? "Sending..." : "Yes, start fresh"}
          </button>
        </>
      )}
    </>
  );
  return (
    <Sheet frame={frame} icon="fresh" name="Start fresh" actions={actions}>
      <p>{last.current}</p>
    </Sheet>
  );
}

/** Why the planner cannot start fresh any more. */
function whyNot({ state }: Project, session: SessionState | null): string {
  if (state === "paused") return "The project is paused. Resume it to let the planner start fresh.";
  if (session?.type === "waits") return `${session.words}.`;
  if (session?.type === "starts_fresh") return "The planner starts fresh now.";
  return "The planner cannot start fresh now.";
}
