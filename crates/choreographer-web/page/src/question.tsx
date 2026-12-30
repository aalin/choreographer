import { useEffect, useRef, useState } from "preact/hooks";
import type { Decide } from "./decided";
import { answerOf, EMPTY, keepDraft, type PartDraft, readDraft, removeDraft } from "./drafts";
import * as keys from "./keys.module.css";
import { Part } from "./question-part";
import type { QuestionPlace } from "./route";
import { carryOut } from "./sending";
import { type Frame, Sheet } from "./sheet";
import { COLORS } from "./status";
import type { About, FromPage, OpenQuestion, Project } from "./types";

const NO_ANSWER = "The server did not answer. What you wrote is still here. Try again.";

type Props = {
  frame: Frame;
  project: Project;
  place: QuestionPlace;
  /** All that are open now. Nothing until the server has said it. */
  questions: OpenQuestion[] | undefined;
  isCurrent: boolean;
  decide: Decide;
};

/** A question of the planner or of a worker, which the user answers here. */
export function QuestionSheet(props: Props) {
  const { frame, project, place, questions, isCurrent, decide } = props;
  const [kept] = useState(() => readDraft(project.id, place));
  const [drafts, setDrafts] = useState(kept?.parts);
  const [isSending, setSending] = useState(false);
  const [isDismissing, setDismissing] = useState(false);
  const [problem, setProblem] = useState("");
  const isShown = useRef(true);
  useEffect(() => () => void (isShown.current = false), []);

  // Another question of the same work has another ID, so it never takes the place of this one.
  const open = questions?.find((one) => one.id === place.id && one.work === place.work);
  // It stays readable when it is over.
  const last = useRef(kept?.question);
  if (open) last.current = open;
  const question = last.current;

  const isStopped = project.state === "stopped";
  const isOver = isCurrent && !isStopped && !open && !isSending;
  const canSend = isCurrent && !isStopped && !!open && !isSending;
  const notice = isStopped
    ? "The project is stopped. Start it to answer its questions."
    : isOver
      ? "This question does not wait for an answer any more."
      : "";
  if (!question) {
    return (
      <Sheet frame={frame} symbol="?" name="Question" actions={<p role="status">{notice}</p>}>
        {!notice && <p class={COLORS.quiet}>The question is not here yet.</p>}
      </Sheet>
    );
  }

  const parts = drafts ?? question.parts.map(() => EMPTY);
  const change = (index: number, draft: PartDraft) => {
    const changed = parts.map((one, at) => (at === index ? draft : one));
    setDrafts(changed);
    keepDraft(project.id, place, { question, parts: changed });
  };
  const send = async (request: FromPage, result: string) => {
    if (!canSend) return;
    setProblem("");
    setSending(true);
    const about: About = { type: "question", ...place };
    const failed = await decide(about, result, () => carryOut(request, NO_ANSWER));
    if (failed === undefined) {
      removeDraft(project.id, place);
      // The user may have gone somewhere else meanwhile.
      if (isShown.current) frame.onLeave();
      return;
    }
    setProblem(failed);
    setSending(false);
  };

  const answers = question.parts.map((part, index) => answerOf(parts[index] ?? EMPTY, part, index + 1));
  const given = answers.filter((answer) => answer !== undefined);
  const missing = missingIn(question, answers.map((answer) => answer !== undefined));
  const why = isCurrent ? notice || missing : "You can send it when the page is connected.";
  const isSeveral = question.parts.length > 1;

  const answer = () =>
    send({
      type: "answer_question",
      project: project.id,
      work: place.work,
      question: place.id,
      answers: given,
    }, "Sent");
  const dismiss = () => {
    setDismissing(false);
    void send({ type: "dismiss_question", project: project.id, question: place.id }, "Dismissed");
  };
  const buttons = isDismissing ? (
    <>
      <p key="ask" role="alert">Dismiss this question without an answer? The planner is told.</p>
      {/* In the place of the first button, so that a double tap changes nothing. */}
      <button key="no" class={keys.key} type="button" onClick={() => setDismissing(false)}>
        No, keep it
      </button>
      <button key="yes" class={keys.bad} type="button" disabled={!canSend} onClick={dismiss}>
        Yes, dismiss it
      </button>
    </>
  ) : (
    <>
      <p key="why" class={COLORS.quiet} role="status">{why}</p>
      {place.work === null && (
        <button
          key="dismiss"
          class={keys.key}
          type="button"
          disabled={!canSend}
          onClick={() => setDismissing(true)}
        >
          Dismiss
        </button>
      )}
      <button
        key="send"
        class={keys.go}
        type="button"
        disabled={!canSend || missing !== ""}
        onClick={answer}
      >
        {isSending ? "Sending..." : "Send"}
      </button>
    </>
  );
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      {isOver ? <p key="over" role="status">{notice}</p> : buttons}
    </>
  );
  return (
    <Sheet frame={frame} symbol="?" name="Question" actions={actions}>
      <h1>{question.from}</h1>
      {question.parts.map((part, index) => (
        <Part
          key={index}
          part={part}
          title={isSeveral ? `Question ${index + 1} of ${question.parts.length}` : ""}
          draft={parts[index] ?? EMPTY}
          isFixed={isOver || isSending}
          onChange={(draft) => change(index, draft)}
        />
      ))}
    </Sheet>
  );
}

/** What the user still has to do before the answers can be sent. */
function missingIn({ parts }: OpenQuestion, isAnswered: boolean[]): string {
  const open = isAnswered.flatMap((is, index) => (is ? [] : [index + 1]));
  if (open.length === 0) return "";
  if (parts.length === 1) {
    return parts[0]?.options.length ? "Choose an answer, or write your own." : "Write an answer.";
  }
  if (open.length === 1) return `Question ${open[0]} has no answer yet.`;
  return `The questions ${open.slice(0, -1).join(", ")} and ${open.at(-1)} have no answer yet.`;
}
