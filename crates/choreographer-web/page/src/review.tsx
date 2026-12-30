import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { Files } from "./changes";
import { CommentBox, UnsentComment } from "./comment";
import { type SheetProps, useDecision } from "./decision";
import { Disc } from "./disc";
import { keepDraft, readDraft, removeDraft } from "./drafts";
import { Fold } from "./fold";
import * as folds from "./fold.module.css";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { useReading, type Version } from "./reading";
import * as styles from "./review.module.css";
import type { Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS, type Kind } from "./status";
import type { About, AssignmentId, Check, OpenReview, Section, Weight } from "./types";

/** With the name of the work, and the commit that the user saw while writing. Never any code. */
type Draft = { from: string; commit?: string; comment: string; reason: string };

/** What the lower part of the sheet is for. */
type Step = "look" | "comment" | "reject" | "sure";

type Props = SheetProps & {
  work: AssignmentId;
  /** All that wait now. Nothing until the server has said it. */
  reviews: OpenReview[] | undefined;
  sections: Section[] | undefined;
};

/** Finished work, which the user approves, sends back or rejects. */
export function ReviewSheet(props: Props) {
  const { project, work, reviews, sections, isCurrent } = props;
  const route: Route = { project: project.id, review: work };
  const [draft, setDraft] = useState(() => readDraft<Draft>(route));
  const [step, setStep] = useState<Step>("look");
  const open = reviews?.find((one) => one.work === work);
  const last = useRef<OpenReview>(undefined);
  if (open) last.current = open;
  const now = wordsOf(work, sections);
  const decision = useDecision(props, !!open, {
    stopped: "The project is stopped. Start it to decide about this work.",
    over: `This work does not wait for your review any more.${now ? ` Its state now: ${now}.` : ""}`,
  });
  const { isSending, isOver, canSend, notice, problem, send } = decision;

  const isReadable = isCurrent && project.state !== "stopped";
  const [reading, readAgain] = useReading(project.id, work, isReadable ? open : undefined);
  // It may be refused because there is another commit.
  useEffect(() => void (problem && readAgain()), [problem]);
  // Another version never takes the place of the one that the user reads.
  const [shown, setShown] = useState<Version>();
  const { newest } = reading;
  const isSame = shown && newest?.changes.commit === shown.changes.commit;
  const version = isSame || !shown ? newest : shown;
  useEffect(() => setShown(version), [version]);
  const isNewer = !isOver && version !== undefined && newest !== version;
  const about = version?.about ?? last.current;
  const changes = version?.changes;
  const top = useRef<HTMLHeadingElement>(null);
  const files = useMemo(
    () => changes && <Files key={changes.commit} total={changes.total} files={changes.files} />,
    [changes],
  );

  const { comment = "", reason = "" } = draft ?? {};
  const unsent = [comment, reason].filter((text) => text.trim()).join("\n\n");
  if (!about) {
    return (
      <Sheet
        frame={props.frame}
        symbol="◆"
        name="Review"
        actions={<><p role="status">{notice}</p>{isOver && <UnsentComment text={unsent} />}</>}
      >
        {draft && <h1>{draft.from}</h1>}
        {!notice && <p class={COLORS.quiet}>The review is not here yet.</p>}
      </Sheet>
    );
  }

  const write = (texts: { comment?: string; reason?: string }) => {
    const next = { from: about.from, commit: changes?.commit, comment, reason, ...texts };
    setDraft(next);
    if (next.comment || next.reason) keepDraft<Draft>(route, next);
    else removeDraft(route);
  };
  const what: About = { type: "review", id: work };
  const forget = () => removeDraft(route);
  const target = { project: project.id, work };
  const approve = () =>
    changes && send(what, "Approved", { type: "approve_work", ...target, commit: changes.commit }, forget);
  const requestChanges = () =>
    changes && send(what, "Sent", {
      type: "request_changes",
      ...target,
      commit: changes.commit,
      comment: comment.trim(),
    }, forget);
  const reject = () =>
    send(what, "Rejected", { type: "reject_work", ...target, reason: reason.trim() }, forget);
  const showNewest = () => {
    setShown(newest);
    setStep("look");
    top.current?.scrollIntoView();
  };

  const failed = changes?.checks.filter((check) => !check.passed).length ?? 0;
  const failure = failed === 1 ? "A check failed." : `${failed} checks failed.`;
  const hasComment = comment.trim() !== "";
  // The daemon refuses any other commit, so this is enough if reading them again has failed.
  const canDecide = canSend && !!changes && !isNewer && reading.state !== "reading";
  const isWriting = step === "comment" || step === "reject";
  const isOlder = hasComment && !!draft?.commit && !!changes && draft.commit !== changes.commit;

  const [kind, why] = ((): [Kind, string] => {
    if (!isCurrent) return ["quiet", "You can decide when the page is connected."];
    if (notice) return ["quiet", notice];
    if (isNewer) {
      return ["warning", `There is a new version of this work.${isWriting ? " Go back to read it." : ""}`];
    }
    if (step === "sure") return ["bad", `${failure} Approve this work anyway?`];
    if (step === "comment") {
      return ["warning", isOlder ? "You wrote this for an earlier version. Read it again." : ""];
    }
    if (step === "reject") return ["quiet", ""];
    if (!changes) {
      return reading.state === "failed"
        ? ["bad", `The changes could not be read. ${reading.problem} Until you have seen them, you can only reject the work.`]
        : ["quiet", "The changes are still being read. Until then, you can only reject the work."];
    }
    if (hasComment) {
      return ["warning", "You have an unsent comment. Send it, or empty its box to approve."];
    }
    return failed > 0 ? ["bad", failure] : ["quiet", ""];
  })();

  const back = (
    <button key="back" class={keys.key} type="button" disabled={isSending} onClick={() => setStep("look")}>
      Back
    </button>
  );
  // What a second tap would hit is never what decides.
  const buttons = () => {
    switch (step) {
      case "comment":
        return (
          <>
            <CommentBox
              key="comment"
              label="What has to change? The worker then goes on with this work."
              value={comment}
              isFixed={isSending}
              onChange={(comment) => write({ comment })}
            />
            {back}
            <button
              key="send"
              class={`${keys.go} ${styles.send}`}
              type="button"
              disabled={!canDecide || !hasComment}
              onClick={requestChanges}
            >
              {isSending ? "Sending..." : "Send"}
            </button>
          </>
        );
      case "reject":
        return (
          <>
            <CommentBox
              key="reason"
              label={`Why do you reject this work? ${onHold(about.tasks)}The reason may stay empty.`}
              value={reason}
              isFixed={isSending}
              onChange={(reason) => write({ reason })}
            />
            {back}
            <button key="no" class={keys.bad} type="button" disabled={!canSend || isNewer} onClick={reject}>
              {isSending ? "Sending..." : "Reject"}
            </button>
          </>
        );
      case "sure":
        return (
          <>
            <button
              key="anyway"
              class={keys.bad}
              type="button"
              disabled={!canDecide || hasComment}
              onClick={approve}
            >
              {isSending ? "Sending..." : "Approve anyway"}
            </button>
            {back}
          </>
        );
      case "look":
        return (
          <>
            <button
              key="reject"
              class={styles.reject}
              type="button"
              disabled={!canSend || isNewer}
              onClick={() => setStep("reject")}
            >
              Reject
            </button>
            {isNewer ? (
              <button key="newer" class={keys.key} type="button" onClick={showNewest}>
                Read the new version
              </button>
            ) : !changes && reading.state === "failed" ? (
              <button key="again" class={keys.key} type="button" onClick={readAgain}>Try again</button>
            ) : (
              <button
                key="request"
                class={failed > 0 || hasComment ? keys.go : keys.key}
                type="button"
                disabled={!canDecide}
                onClick={() => setStep("comment")}
              >
                Request changes
              </button>
            )}
            <button
              key="approve"
              class={failed > 0 ? keys.key : keys.go}
              type="button"
              disabled={!canDecide || hasComment}
              onClick={failed > 0 ? () => setStep("sure") : approve}
            >
              {isSending ? "Sending..." : failed > 0 ? "Approve anyway" : "Approve"}
            </button>
          </>
        );
    }
  };
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={COLORS[kind]} role="status">{why}</p>
      {isOver ? <UnsentComment key="unsent" text={unsent} /> : buttons()}
    </>
  );
  return (
    <Sheet frame={props.frame} symbol="◆" name="Review" actions={actions}>
      <h1 ref={top}>{about.from}</h1>
      <Summary about={about} />
      {changes && <Checks checks={changes.checks} />}
      {files}
      {!changes && !isOver && reading.state === "reading" && (
        <p class={`${styles.part} ${COLORS.quiet}`}>Reading the changes...</p>
      )}
    </Sheet>
  );
}

function onHold(tasks: number): string {
  if (tasks === 0) return "";
  return tasks === 1
    ? "Its task is put on hold until you release it in the TUI. "
    : "Its tasks are put on hold until you release them in the TUI. ";
}

/** What the state of this work is called now. */
function wordsOf(work: AssignmentId, sections: Section[] | undefined): string | undefined {
  const items = sections?.flatMap(({ open, finished }) => [...open, ...finished]);
  return items?.find((item) => item.work === work)?.words;
}

const WEIGHTS: Record<Weight, Kind> = { note: "quiet", warning: "warning", problem: "bad" };

/** Everything but the checks and the changes. */
function Summary({ about: { why, summary, results, told } }: { about: OpenReview }) {
  return (
    <>
      {why && <p class={`can-select ${styles.why} ${COLORS[WEIGHTS[why.weight]]}`}>{why.text}</p>}
      <Markdown blocks={summary} />
      {results.length > 0 && (
        <section class={styles.part}>
          <h2>Tasks</h2>
          <ul>
            {results.map(({ task, symbol, words, reason }) => (
              <li key={task} class={styles.result}>
                <Disc symbol={symbol} />
                <div>
                  <h3>{task}</h3>
                  <p class="can-select">{reason ? `${words}: ${reason}` : words}</p>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      {told.length > 0 && (
        <section class={styles.part}>
          <h2>Messages that the worker has read</h2>
          {told.map(({ who, text }, index) => <Fold key={index} title={who} blocks={text} />)}
        </section>
      )}
    </>
  );
}

function Checks({ checks }: { checks: Check[] }) {
  if (checks.length === 0) return null;
  return (
    <section class={styles.part}>
      <h2>Checks</h2>
      {checks.map(({ command, passed, output }, index) => {
        const color = passed ? COLORS.good : COLORS.bad;
        const name = <>{passed ? "✓ passed: " : "✗ failed: "}<code>{command}</code></>;
        if (passed || !output.trim()) {
          return <p key={index} class={`${styles.check} ${color}`}>{name}</p>;
        }
        return (
          <details key={index} class={folds.fold}>
            <summary><span class={`${folds.title} ${color}`}>{name}</span></summary>
            <div class={folds.text}><div class={styles.output}>{output}</div></div>
          </details>
        );
      })}
    </section>
  );
}
