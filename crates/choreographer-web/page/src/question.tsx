import { useEffect, useRef, useState } from "preact/hooks";
import { Dismiss } from "./dismiss";
import { answerOf, EMPTY, keepDraft, type PartDraft, readDraft, removeDraft } from "./drafts";
import { Part } from "./question-part";
import * as styles from "./question.module.css";
import { goUpTo, type QuestionPlace } from "./route";
import { carryOut } from "./sending";
import { COLORS, colorOf } from "./status";
import type { FromPage, OpenQuestion, Project } from "./types";

const NO_ANSWER = "The server did not answer. What you wrote is still here. Try again.";

type Props = {
  project: Project;
  place: QuestionPlace;
  /** All that are open now. Nothing until the server has said it. */
  questions: OpenQuestion[] | undefined;
  isCurrent: boolean;
};

/** A question of the planner or of a worker, which the user answers here. */
export function QuestionPage({ project, place, questions, isCurrent }: Props) {
  const [kept] = useState(() => readDraft(project.id, place));
  const [drafts, setDrafts] = useState(kept?.parts);
  const [isSending, setSending] = useState(false);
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
      <>
        <h1>Question</h1>
        <p role="status">{notice}</p>
      </>
    );
  }

  const parts = drafts ?? question.parts.map(() => EMPTY);
  const change = (index: number, draft: PartDraft) => {
    const changed = parts.map((one, at) => (at === index ? draft : one));
    setDrafts(changed);
    keepDraft(project.id, place, { question, parts: changed });
  };
  const send = async (request: FromPage) => {
    if (!canSend) return;
    setProblem("");
    setSending(true);
    const failed = await carryOut(request, NO_ANSWER);
    if (failed === undefined) {
      removeDraft(project.id, place);
      // The user may have gone somewhere else meanwhile.
      if (isShown.current) goUpTo({ project: project.id });
      return;
    }
    setProblem(failed);
    setSending(false);
  };

  const answers = question.parts.map((part, index) => answerOf(parts[index] ?? EMPTY, part, index + 1));
  const given = answers.filter((answer) => answer !== undefined);
  const missing = missingIn(question, answers.map((answer) => answer !== undefined));
  // Also what the notice says, because that can be far above.
  const why = isCurrent ? notice || missing : "You can send it when the page is connected.";
  const hint = <p class={COLORS.quiet}>{why}</p>;
  const isSeveral = question.parts.length > 1;
  return (
    <>
      <p class={`${styles.kind} ${colorOf("?")}`}>? Question</p>
      <h1>{question.from}</h1>
      {notice && <p class={styles.notice} role="status">{notice}</p>}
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
      <p class={COLORS.bad} role="alert">{problem}</p>
      {isOver ? hint : (
        <>
          <button
            type="button"
            disabled={!canSend || missing !== ""}
            onClick={() =>
              send({
                type: "answer_question",
                project: project.id,
                work: place.work,
                question: place.id,
                answers: given,
              })}
          >
            {isSending ? "Sending..." : isSeveral ? "Send answers" : "Send answer"}
          </button>
          {hint}
          {place.work === null && (
            <Dismiss
              isDisabled={!canSend}
              onDismiss={() =>
                send({ type: "dismiss_question", project: project.id, question: place.id })}
            />
          )}
        </>
      )}
    </>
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
