import { useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { type SheetProps, useDecision } from "./decision";
import { answerOf, EMPTY, keepDraft, type PartDraft, readDraft, removeDraft } from "./drafts";
import { Outcome, useArchitect, WhereDecided } from "./handed-over";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { WorkTitle } from "./number";
import { missingIn, Part } from "./question-part";
import type { QuestionPlace, Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { About, FromPage, IdeaId, OpenQuestion } from "./types";

/** With the question, so that the texts can still be read when it is over. */
type Draft = { question: OpenQuestion; parts: PartDraft[] };

const WORDS = {
  stopped: texts.question_pane.stopped.web,
  over: texts.notices.question_over.web,
};

type Props = SheetProps & {
  place: QuestionPlace;
  /** All that are open now. Nothing until the server has said it. */
  questions: OpenQuestion[] | undefined;
  /** The idea whose agent asks. */
  idea?: IdeaId;
  hasArchitect: boolean;
  /** The conversation that will have the decision of the architect. */
  chat: Route;
  /** The user sends an answer. */
  onAnswer?: () => void;
};

/** A question of the planner, of a worker or of the agent of an idea, which the user answers here. */
export function QuestionSheet(props: Props) {
  const { frame, project, place, questions, isCurrent, idea, onAnswer } = props;
  const route: Route = { project: project.id, ...(idea !== undefined && { isIdeas: true, idea }), question: place };
  const [kept] = useState(() => readDraft<Draft>(route));
  const [drafts, setDrafts] = useState(kept?.parts);
  const [isDismissing, setDismissing] = useState(false);

  // Another question of the same work has another ID, so it never takes the place of this one.
  const open = questions?.find((one) => one.id === place.id && one.work === place.work);
  // It stays readable when it is over.
  const last = useRef(kept?.question);
  if (open) last.current = open;
  const question = last.current;

  const decision = useDecision(props, !!open, WORDS);
  const { isSending, isStaying, isOver, canSend, notice, problem, send } = decision;
  const about: About = idea === undefined ? { type: "question", ...place } : { type: "idea", id: idea, has_draft: false };
  const architect = useArchitect({
    project,
    state: question?.architect,
    what: idea === undefined ? { type: "question", ...place } : { type: "idea_question", idea, id: place.id },
    about,
    isThere: props.hasArchitect,
    decision,
  });
  const icon = place.work === null ? "planner" : "answer";
  if (!question) {
    return (
      <Sheet frame={frame} icon={icon} name={texts.question_pane.title.web} actions={<p role="status">{notice}</p>}>
        {!notice && <p class={COLORS.quiet}>{texts.question_pane.not_here.web}</p>}
      </Sheet>
    );
  }

  const parts = drafts ?? question.parts.map(() => EMPTY);
  const change = (index: number, draft: PartDraft) => {
    const changed = parts.map((one, at) => (at === index ? draft : one));
    setDrafts(changed);
    keepDraft<Draft>(route, { question, parts: changed });
  };
  const forget = () => removeDraft(route);

  const answers = question.parts.map((part, index) => answerOf(parts[index] ?? EMPTY, part, index + 1));
  const given = answers.filter((answer) => answer !== undefined);
  const missing = missingIn(question.parts, answers.map((answer) => answer !== undefined));
  const why = isCurrent ? notice || missing : texts.connection.cannot_send.web;
  const isSeveral = question.parts.length > 1;

  const asked = { project: project.id, question: place.id };
  const answer = () => {
    onAnswer?.();
    void send(
      about,
      "Sent",
      idea === undefined
        ? { type: "answer_question", ...asked, work: place.work, answers: given }
        : { type: "answer_idea", ...asked, idea, answers: given },
      forget,
    );
  };
  const dismiss = () => {
    setDismissing(false);
    const request: FromPage = idea === undefined
      ? { type: "dismiss_question", ...asked }
      : { type: "dismiss_idea_question", ...asked, idea };
    void send(about, "Dismissed", request, forget);
  };
  const buttons = architect.question || (isDismissing ? (
    <>
      <p key="ask" role="alert">{idea === undefined ? texts.questions.dismiss : texts.questions.dismiss_in_idea}</p>
      {/* In the place of the first button, so that a double tap changes nothing. */}
      <button key="no" class={keys.key} type="button" onClick={() => setDismissing(false)}>
        {texts.questions.no_keep}
      </button>
      <button key="yes" class={keys.bad} type="button" disabled={!canSend} onClick={dismiss}>
        {texts.questions.yes_dismiss}
      </button>
    </>
  ) : (
    <>
      <p key="why" class={COLORS.quiet} role="status">{why}</p>
      {architect.line}
      {place.work === null && (
        <button
          key="dismiss"
          class={keys.key}
          type="button"
          disabled={!canSend}
          onClick={() => setDismissing(true)}
        >
          {texts.buttons.dismiss}
        </button>
      )}
      <button
        key="send"
        class={keys.go}
        type="button"
        disabled={!canSend || missing !== ""}
        onClick={answer}
      >
        {isSending && !isStaying ? texts.buttons.sending.web : texts.answering.send_button}
      </button>
    </>
  ));
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      {isOver ? <p key="over" role="status">{notice}</p> : buttons}
      {isOver && <WhereDecided key="decided" state={question.architect} chat={props.chat} />}
    </>
  );
  return (
    <Sheet frame={frame} icon={icon} name={texts.question_pane.title.web} actions={actions}>
      <h1 class={headings.title}><WorkTitle title={question.from} tasks={question.tasks} /></h1>
      {isSeveral && <Outcome state={question.architect} />}
      {question.parts.map((part, index) => (
        <Part
          key={index}
          part={part}
          title={isSeveral ? `Question ${index + 1} of ${question.parts.length}` : ""}
          draft={parts[index] ?? EMPTY}
          isFixed={isOver || isSending}
          above={!isSeveral && <Outcome state={question.architect} />}
          onChange={(draft) => change(index, draft)}
        />
      ))}
    </Sheet>
  );
}
