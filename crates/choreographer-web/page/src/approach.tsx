import { useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { AboutWhole } from "./advice";
import * as styles from "./approach.module.css";
import { CommentBox, UnsentComment } from "./comment";
import { type SheetProps, useDecision } from "./decision";
import { answerOf, EMPTY, keepDraft, type PartDraft, readDraft, removeDraft } from "./drafts";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { WorkTitle } from "./number";
import { missingIn, Part } from "./question-part";
import { type ApproachPlace, goOver, type Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { About, DecidedApproach, OpenApproach } from "./types";

/** With the approach, so that it can still be read when it is over. */
type Draft = { approach: OpenApproach; parts: PartDraft[]; comment: string };

type Props = SheetProps & {
  place: ApproachPlace;
  /** All that wait now. Nothing until the server has said it. */
  approaches: OpenApproach[] | undefined;
  /** Those that a connected agent decided about. */
  decided: DecidedApproach[] | undefined;
};

/** One version of what a worker wants to do, which the user approves or comments on. */
export function ApproachSheet(props: Props) {
  const { project, place, approaches, decided, isCurrent } = props;
  const { work, version } = place;
  const route: Route = { project: project.id, approach: place };
  const [kept] = useState(() => readDraft<Draft>(route));
  const [drafts, setDrafts] = useState(kept?.parts);
  const [comment, setComment] = useState(kept?.comment ?? "");
  const [isCommenting, setCommenting] = useState(false);
  const ofWork = approaches?.find((one) => one.work === work);
  const newer = ofWork && ofWork.version > version ? ofWork.version : undefined;
  // Another version never takes the place of the one that the user reads.
  const open = ofWork?.version === version ? ofWork : undefined;
  const last = useRef(kept?.approach);
  if (open) last.current = open;
  const approach = last.current;
  const byAgent = decided?.find((one) => one.work === work && one.version === version);
  const decision = useDecision(props, !!open, {
    stopped: texts.approach.stopped.web,
    over: newer
      ? texts.notices.newer_approach.web
      : byAgent?.words ?? texts.notices.approach_decided.web,
  });
  const { isSending, isOver, canSend, notice, problem, send } = decision;

  // In the place of the button that only opens a box, so that a second tap decides nothing.
  const toNewer = isOver && newer !== undefined && (
    <>
      <button
        key="newer"
        class={keys.key}
        type="button"
        onClick={() => goOver({ project: project.id, approach: { work, version: newer } })}
      >
        Show version {newer}
      </button>
      <button key="approve" class={keys.go} type="button" disabled>{texts.buttons.approve}</button>
    </>
  );
  if (!approach) {
    return (
      <Sheet
        frame={props.frame}
        icon="approach"
        name={texts.approach.title.web}
        actions={<><p key="why" role="status">{notice}</p>{toNewer}</>}
      >
        {!notice && <p class={COLORS.quiet}>{texts.approach.not_here.web}</p>}
      </Sheet>
    );
  }

  const parts = drafts ?? approach.parts.map(() => EMPTY);
  const change = (parts: PartDraft[], comment: string) => {
    setDrafts(parts);
    setComment(comment);
    keepDraft<Draft>(route, { approach, parts, comment });
  };
  const answers = approach.parts.map((part, index) => answerOf(parts[index] ?? EMPTY, part, index + 1));
  const given = answers.filter((answer) => answer !== undefined);
  const missing = missingIn(approach.parts, answers.map((answer) => answer !== undefined));
  const hasComment = comment.trim() !== "";
  const lonely = isCommenting ? lonelyIn(parts) : "";

  const about: About = { type: "approach", id: work, version };
  const forget = () => removeDraft(route);
  const approve = () =>
    send(about, "Approved", {
      type: "approve_approach",
      project: project.id,
      work,
      version,
      answers: given,
    }, forget);
  const sendComment = () =>
    send(about, "Sent", {
      type: "comment_approach",
      project: project.id,
      work,
      version,
      comment: comment.trim(),
      answers: given,
    }, forget);

  const why = !isCurrent
    ? texts.deciding.not_connected.web
    : notice || (isCommenting
      ? lonely || (given.length > 0 ? texts.approach.answers_are_sent.web : "")
      : hasComment
        ? texts.deciding.unsent_comment
        : missing);
  const buttons = isCommenting ? (
    <>
      <CommentBox
        key="comment"
        label={texts.approach.what_has_to_differ.web}
        value={comment}
        isFixed={isSending}
        onChange={(text) => change(parts, text)}
      />
      <button
        key="back"
        class={keys.key}
        type="button"
        disabled={isSending}
        onClick={() => setCommenting(false)}
      >
        {texts.buttons.back.web}
      </button>
      <button
        key="send"
        class={keys.go}
        type="button"
        disabled={!canSend || !hasComment || lonely !== ""}
        onClick={sendComment}
      >
        {isSending ? texts.buttons.sending.web : texts.buttons.send.web}
      </button>
    </>
  ) : (
    <>
      <button
        key="comment"
        class={keys.key}
        type="button"
        disabled={!canSend}
        onClick={() => setCommenting(true)}
      >
        {texts.buttons.comment}
      </button>
      <button
        key="approve"
        class={keys.go}
        type="button"
        disabled={!canSend || hasComment || missing !== ""}
        onClick={approve}
      >
        {isSending ? texts.buttons.sending.web : texts.buttons.approve}
      </button>
    </>
  );
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={newer ? COLORS.warning : COLORS.quiet} role="status">{why}</p>
      {isOver && <UnsentComment key="unsent" text={comment} />}
      {isOver ? toNewer : buttons}
    </>
  );
  const isSeveral = approach.parts.length > 1;
  return (
    <Sheet frame={props.frame} icon="approach" name={texts.approach.title.web} actions={actions}>
      <h1 class={headings.title}><WorkTitle title={approach.from} tasks={approach.tasks} /></h1>
      <p class={`${styles.version} ${COLORS.quiet}`}>
        Version {version}{isOver ? "" : ". Nothing has changed yet."}
      </p>
      <AboutWhole all={approach.advice} isOver={isOver} />
      <Markdown blocks={approach.text} />
      {approach.parts.length > 0 && (
        <div class={styles.questions}>
          {approach.parts.map((part, index) => (
            <Part
              key={index}
              part={part}
              title={isSeveral ? `Question ${index + 1} of ${approach.parts.length}` : texts.question_pane.title.web}
              draft={parts[index] ?? EMPTY}
              isFixed={isOver || isSending}
              onChange={(draft) =>
                change(parts.map((one, at) => (at === index ? draft : one)), comment)}
            />
          ))}
        </div>
      )}
    </Sheet>
  );
}

/** Why a comment cannot be sent now: something that the user wrote for a question would be lost. */
function lonelyIn(parts: PartDraft[]): string {
  const name = (index: number) => (parts.length === 1 ? "the question" : `question ${index + 1}`);
  const isEmpty = (one: PartDraft) => one.options.length === 0 && !one.own.trim();
  const unfinished = parts.findIndex((one) => one.hasOwn && isEmpty(one));
  if (unfinished >= 0) return `First finish your answer to ${name(unfinished)}.`;
  const lonely = parts.findIndex((one) => one.comment.trim() !== "" && isEmpty(one));
  if (lonely < 0) return "";
  return `You commented on ${name(lonely)} without an answer. Choose one, or empty that comment.`;
}
