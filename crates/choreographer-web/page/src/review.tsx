import type { RefObject } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as boxes from "./boxes.module.css";
import { Files } from "./changes";
import { CommentBox, OtherComments, UnsentComment } from "./comment";
import { type SheetProps, useDecision } from "./decision";
import { Suggestions, Text } from "./details";
import { Disc } from "./disc";
import { keepDraft, readDraft, removeDraft } from "./drafts";
import { Fold } from "./fold";
import * as folds from "./fold.module.css";
import * as headings from "./headings.module.css";
import { CrossIcon, TickIcon } from "./icons";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { Problem } from "./notice";
import { TaskNumber, WorkTitle, wordsOf } from "./number";
import { SeenPictures } from "./picture";
import {
  count,
  find,
  keyOf,
  nameOf,
  type Place,
  type Placed,
  placeIn,
  put,
  requested,
  sorted,
  spread,
  tooLongBy,
  type View,
} from "./placed";
import { useReading, useSince, type Version } from "./reading";
import * as styles from "./review.module.css";
import { AdviceNote, Reviewed } from "./reviewed";
import type { Route } from "./route";
import { ALL, Choice, NEW, NewPart } from "./since";
import { Sheet } from "./sheet";
import { COLORS, type Kind } from "./status";
import type { About, AssignmentId, Check, FromPage, OpenReview, ProjectId, Section, TaskId } from "./types";

/** With the name of the work, and the commit that the user saw while writing. Never any code. */
type Draft = {
  from: string;
  /** Older pages had their numbers in `from`. */
  tasks?: TaskId[];
  /** That of the general comment. The others have their own. */
  commit?: string;
  comment: string;
  reason: string;
  /** Older pages did not have them. */
  placed?: Placed[];
};

const NONE: Placed[] = [];

/** What the lower part of the sheet is for. `place` is a comment on a line or a file. */
type Step = "look" | "comment" | "place" | "reject" | "sure";

type Props = SheetProps & {
  work: AssignmentId;
  /** All that wait now. Nothing until the server has said it. */
  reviews: OpenReview[] | undefined;
  sections: Section[] | undefined;
};

/** Finished work, which the user approves, sends back or rejects. */
export function ReviewSheet(props: Props) {
  const { project, work, reviews, sections, isCurrent } = props;
  const route = { project: project.id, review: work };
  const [draft, setDraft] = useState(() => readDraft<Draft>(route));
  const [chosen, setStep] = useState<Step>("look");
  /** The comment on a line or a file in the box. The changes only show it when it is kept. */
  const [writing, setWriting] = useState<Placed>();
  /** What the user has left in the box, by its place. */
  const [left] = useKeptState(`left ${work}`, (): Record<string, string> => ({}));
  const step = writing ? "place" : chosen;
  const open = reviews?.find((one) => one.work === work);
  const last = useRef<OpenReview>(undefined);
  if (open) last.current = open;
  const now = wordsOf(work, sections);
  const decision = useDecision(props, !!open, {
    stopped: texts.deciding.stopped_work.web,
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
  // They arrive later than the version. Without its changes, all is about the newest one.
  const advice = (last.current?.advice ?? [])
    .filter(({ commit }) => !changes || commit === changes.commit)
    .map(({ advice }) => advice);
  const [seesAdvice, setSeesAdvice] = useState(true);
  const top = useRef<HTMLHeadingElement>(null);
  const { comment = "", reason = "", placed = NONE } = draft ?? {};
  const marked = writing && keyOf(writing);
  useInView(top, marked);
  const onComment = useRef<(place: Place) => void>(() => {});

  const [since, readSinceAgain] = useSince(project.id, work, changes, isReadable && !!open);
  const { changes: fresh } = since;
  const [wantsNew, setWantsNew] = useKeptState(`new ${work}`, () => false);
  const isNew = wantsNew && since.state !== "none";
  // From then on both are there, and what the user has opened in each stays open.
  const [hasSeenNew, setSeenNew] = useState(wantsNew);
  const choose = (isNew: boolean) => {
    setWantsNew(isNew);
    if (isNew) setSeenNew(true);
  };
  const views = useMemo(() => {
    if (!changes) return undefined;
    const { commit } = changes;
    const all: View = { commit, isNew: false, files: changes.files };
    const now: View | undefined = fresh && { commit, isNew: true, files: fresh.files };
    return { all, now };
  }, [changes, fresh]);
  const inAll = useMemo(() => views && spread(placed, views.all, views.now), [placed, views]);
  const inNew = useMemo(() => views?.now && spread(placed, views.now, views.all), [placed, views]);
  /** The one that the user sees, and the other. */
  const [view, other] = isNew ? [views?.now, views?.all] : [views?.all, views?.now];
  const shownAt = writing && view && writing.commit === view.commit ? placeIn(view, other, writing) : undefined;
  const markedHere = shownAt && keyOf(shownAt);
  // The same elements while the user writes, because there can be thousands of lines.
  const markedInAll = isNew ? undefined : markedHere;
  const files = useMemo(
    () => changes && inAll && (
      <Files
        key={changes.commit}
        commit={changes.commit}
        isNew={false}
        total={changes.total}
        files={changes.files}
        comments={inAll.shown}
        marked={markedInAll}
        onComment={(place) => onComment.current(place)}
      />
    ),
    [changes, inAll, markedInAll],
  );
  // Until the new changes are there, they show no comment.
  const unseen = (isNew ? inNew?.hidden : inAll?.hidden) ??
    placed.filter((one) => one.commit === changes?.commit);
  const markedInNew = isNew ? markedHere : undefined;
  const newFiles = useMemo(
    () => changes && fresh && inNew && hasSeenNew && (
      <Files
        key={changes.commit}
        commit={changes.commit}
        isNew
        total={fresh.total}
        files={fresh.files}
        comments={inNew.shown}
        marked={markedInNew}
        onComment={(place) => onComment.current(place)}
      />
    ),
    [changes, fresh, inNew, markedInNew, hasSeenNew],
  );

  const all = writing ? put(placed, writing) : placed;
  const unsentTexts = [
    comment.trim(),
    ...sorted(all).map((one) => `${nameOf(one)}\n${one.text}`),
    reason.trim(),
  ].filter(Boolean);
  const unsent = <UnsentComment key="unsent" text={unsentTexts.join("\n\n")} count={unsentTexts.length} />;
  if (!about) {
    return (
      <Sheet
        frame={props.frame}
        icon="review"
        name={texts.review.title.web}
        actions={<><p role="status">{notice}</p>{isOver && unsent}</>}
      >
        {draft && <h1 class={headings.title}><WorkTitle title={draft.from} tasks={draft.tasks} /></h1>}
        {!notice && <p class={COLORS.quiet}>{texts.review.not_here.web}</p>}
      </Sheet>
    );
  }

  const keep = (next: Draft) => {
    if (next.comment || next.reason || next.placed?.length) keepDraft<Draft>(route, next);
    else removeDraft(route);
  };
  const write = (changed: Partial<Draft>) => {
    const next = { from: about.from, tasks: about.tasks, commit: draft?.commit, comment, reason, placed, ...changed };
    setDraft(next);
    keep(next);
    return next;
  };
  const writePlaced = (next: Placed) => {
    setWriting(next);
    const { from, tasks } = about;
    // A reload must not lose it.
    keep({ from, tasks, commit: draft?.commit, comment, reason, placed: put(placed, next) });
  };
  /** Goes back to the changes. Nothing keeps what is in the box. */
  const close = (comments: Placed[]) => {
    setWriting(undefined);
    setStep("look");
    write({ placed: comments });
  };
  const add = (written: Placed) => {
    delete left[keyOf(written)];
    close(put(placed, written));
  };
  const leave = (written: Placed) => {
    const isChanged = written.text !== (find(placed, written)?.text ?? "");
    if (isChanged) left[keyOf(written)] = written.text;
    close(placed);
  };
  onComment.current = (tapped) => {
    // The next line keeps the comment on the last one.
    const comments = writing ? put(placed, writing) : placed;
    // It can be a comment that was written in the other view.
    const place = (view && spread(comments, view, other).originals.get(keyOf(tapped))) ?? tapped;
    if (isOver || isSending || marked === keyOf(place)) return;
    if (writing) write({ placed: comments });
    const { commit, isNew, file, line, name, number, isRemoved } = place;
    const text = left[keyOf(place)] ?? find(comments, place)?.text ?? "";
    setWriting({ commit, isNew, file, line, name, number, isRemoved, text });
  };
  const what: About = { type: "review", id: work };
  const forget = () => removeDraft(route);
  const target = { project: project.id, work };
  const approve = () =>
    changes && send(what, "Approved", { type: "approve_work", ...target, commit: changes.commit }, forget);
  const request: FromPage | undefined = changes && {
    type: "request_changes",
    ...target,
    commit: changes.commit,
    comment: comment.trim(),
    ...requested(placed, changes.commit),
  };
  const requestChanges = () => request && send(what, "Sent", request, forget);
  const reject = () =>
    send(what, "Rejected", { type: "reject_work", ...target, reason: reason.trim() }, forget);
  const showNewest = () => {
    setShown(newest);
    setStep("look");
    top.current?.scrollIntoView();
  };
  const showTop = () => {
    top.current?.scrollIntoView();
    // What was tapped goes away.
    top.current?.parentElement?.focus({ preventScroll: true });
  };

  const failed = changes?.checks.filter((check) => !check.passed).length ?? 0;
  const failure = failed === 1 ? "A check failed." : `${failed} checks failed.`;
  const hasGeneral = comment.trim() !== "";
  const comments = placed.length + Number(hasGeneral);
  const hasComment = comments > 0;
  const tooLong = step === "comment" && request ? tooLongBy(request) : 0;
  // The daemon refuses any other commit, so this is enough if reading them again has failed.
  const canDecide = canSend && !!changes && !isNewer && reading.state !== "reading";
  const isWriting = step === "comment" || step === "reject" || step === "place";
  const isOlder = hasGeneral && !!draft?.commit && !!changes && draft.commit !== changes.commit;

  const [kind, why] = ((): [Kind, string] => {
    if (!isCurrent) return ["quiet", texts.deciding.not_connected.web];
    if (notice) return ["quiet", notice];
    if (isNewer) {
      return ["warning", `There is a new version of this work.${isWriting ? " Go back to read it." : ""}`];
    }
    if (step === "sure") return ["bad", `${failure} Approve this work anyway?`];
    if (step === "comment") {
      if (tooLong > 0) {
        return ["bad", `Your comments are too long to be sent together, by about ${tooLong.toLocaleString("en")} characters. Make them shorter.`];
      }
      const older = isOlder ? texts.review.older_comment.web : "";
      if (placed.length === 0) return ["warning", older];
      const others = `Your ${count(placed.length)} on lines and files ${placed.length === 1 ? "is" : "are"} sent, too.`;
      return [isOlder ? "warning" : "quiet", `${older} ${others}`.trim()];
    }
    if (step === "place" || step === "reject") return ["quiet", ""];
    if (!changes) {
      return reading.state === "failed"
        ? ["bad", `The changes could not be loaded. ${reading.problem} ${texts.deciding.changes_not_seen}`]
        : ["quiet", `${texts.deciding.changes_being_read} ${texts.deciding.changes_not_seen}`];
    }
    if (hasComment) {
      return ["warning", comments === 1
        ? texts.review.unsent_comment.web
        : `You have ${comments} unsent comments. Send them, or remove them to approve.`];
    }
    const whole = isNew ? texts.review.approve_all.web : "";
    return failed > 0 ? ["bad", `${failure} ${whole}`.trim()] : ["quiet", whole];
  })();

  const back = (
    <button key="back" class={keys.key} type="button" disabled={isSending} onClick={() => setStep("look")}>
      {texts.buttons.back.web}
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
              label={`What has to change? ${placed.length > 0 ? "You can leave it empty." : "The worker then goes on with this work."}`}
              value={comment}
              isFixed={isSending}
              onChange={(comment) => write({ comment, commit: changes?.commit })}
            />
            {back}
            <button
              key="send"
              class={`${keys.go} ${styles.send}`}
              type="button"
              disabled={!canDecide || !hasComment || tooLong > 0}
              onClick={requestChanges}
            >
              {isSending ? texts.buttons.sending.web : texts.buttons.send.web}
            </button>
          </>
        );
      case "place": {
        const written = writing!;
        const isNew = !find(placed, written);
        const place = nameOf(written).slice(written.name.lastIndexOf("/") + 1);
        const isEarlier = written.commit !== changes?.commit;
        return (
          <>
            <CommentBox
              key={`place ${marked}`}
              label={`Your comment on ${place}${isEarlier ? " in the previous version" : ""}`}
              value={written.text}
              isFixed={false}
              onChange={(text) => writePlaced({ ...written, text })}
            />
            <button key="leave" class={keys.key} type="button" onClick={() => leave(written)}>{texts.buttons.back.web}</button>
            {!isNew && (
              <button key="remove" class={keys.bad} type="button" onClick={() => add({ ...written, text: "" })}>
                {texts.buttons.remove.web}
              </button>
            )}
            <button key="add" class={keys.go} type="button" onClick={() => add(written)}>
              {isNew ? texts.review.add_comment_button.web : texts.review.change_comment_button.web}
            </button>
          </>
        );
      }
      case "reject":
        return (
          <>
            <CommentBox
              key="reason"
              label={`Why do you reject this work? ${onHold(about.tasks.length)}You can leave the reason empty.`}
              value={reason}
              isFixed={isSending}
              onChange={(reason) => write({ reason })}
            />
            {back}
            <button key="no" class={keys.bad} type="button" disabled={!canSend || isNewer} onClick={reject}>
              {isSending ? texts.buttons.sending.web : texts.buttons.reject}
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
              {isSending ? texts.buttons.sending.web : texts.buttons.approve_anyway}
            </button>
            {back}
          </>
        );
      case "look":
        return (
          <>
            <button
              key="reject"
              class={`${keys.bad} ${styles.reject}`}
              type="button"
              disabled={!canSend || isNewer}
              onClick={() => setStep("reject")}
            >
              {texts.buttons.reject}
            </button>
            {isNewer ? (
              <button key="newer" class={keys.key} type="button" onClick={showNewest}>
                {texts.review.read_new_version_button.web}
              </button>
            ) : !changes && reading.state === "failed" ? (
              <button key="again" class={keys.key} type="button" onClick={readAgain}>{texts.buttons.try_again}</button>
            ) : (
              <button
                key="request"
                class={failed > 0 || hasComment ? keys.go : keys.key}
                type="button"
                disabled={!canDecide}
                onClick={() => setStep("comment")}
              >
                {texts.buttons.request_changes}
              </button>
            )}
            <button
              key="approve"
              class={failed > 0 ? keys.key : keys.go}
              type="button"
              disabled={!canDecide || hasComment}
              onClick={failed > 0 ? () => setStep("sure") : approve}
            >
              {isSending ? texts.buttons.sending.web : failed > 0 ? texts.buttons.approve_anyway : texts.buttons.approve}
            </button>
          </>
        );
    }
  };
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      {advice.length > 0 && !seesAdvice && !isOver && !isWriting && (
        <AdviceNote key="advice" count={advice.length} onShow={showTop} />
      )}
      <p key="why" class={COLORS[kind]} role="status">{why}</p>
      {isOver ? unsent : buttons()}
    </>
  );
  return (
    <Sheet frame={props.frame} icon="review" name={texts.review.title.web} actions={actions}>
      <h1 ref={top} class={headings.title}><WorkTitle title={about.from} tasks={about.tasks} /></h1>
      <Reviewed
        advice={advice}
        sentBack={about.sent_back}
        commit={changes?.commit}
        isOver={isOver}
        onSeen={setSeesAdvice}
      />
      <Summary about={about} />
      {changes && <Checks checks={changes.checks} />}
      {changes && <Images above={route} files={changes.images} />}
      {changes && since.state !== "none" && (
        <Choice isNew={isNew} files={changes.files.length} since={since} onChoose={choose} />
      )}
      <OtherComments
        title={texts.review.comments_on_last_version.web}
        about={texts.review.comments_are_sent.web}
        where=" in the previous version"
        comments={changes ? placed.filter((one) => one.commit !== changes.commit) : NONE}
        marked={marked}
        onOpen={(place) => onComment.current(place)}
      />
      <OtherComments
        title={`Comments in "${isNew ? ALL : NEW}"`}
        about={texts.review.comments_not_shown.web}
        comments={unseen}
        marked={marked}
        onOpen={(place) => onComment.current(place)}
      />
      {/* When it is over, the lines do not react any more. */}
      <div role="group" aria-label={texts.review.changes.web} aria-disabled={isOver} hidden={isNew}>{files}</div>
      {hasSeenNew && (
        <div role="group" aria-label={NEW} aria-disabled={isOver} hidden={!isNew}>
          <NewPart since={since} onRetry={readSinceAgain}>{newFiles}</NewPart>
        </div>
      )}
      {!changes && !isOver && reading.state === "reading" && (
        <p class={`${headings.part} ${COLORS.quiet}`}>{texts.details.reading_changes.web}</p>
      )}
    </Sheet>
  );
}

/**
 * Keeps what the user writes about above the box and the keyboard, whenever these take more room.
 * After that, it gets the focus back. `inside` is any child of what scrolls.
 */
function useInView(inside: RefObject<HTMLElement | null>, marked: string | undefined) {
  useEffect(() => {
    const content = inside.current?.parentElement;
    const element = content?.querySelector<HTMLElement>("[data-marked]");
    if (!marked || !content || !element) return;
    // When the whole sheet comes back, it is where the user has left it.
    let wasShown = true;
    const watcher = new ResizeObserver(() => {
      const isShown = content.offsetHeight > 0;
      if (isShown && wasShown) element.scrollIntoView({ block: "nearest" });
      wasShown = isShown;
    });
    watcher.observe(content);
    return () => {
      watcher.disconnect();
      // The box of the next comment may have it already.
      if (document.activeElement?.matches("textarea")) return;
      const target = element.querySelector<HTMLElement>("[data-at]") ?? element;
      if (target.isConnected) target.focus({ preventScroll: true });
    };
  }, [marked]);
}

function onHold(tasks: number): string {
  if (tasks === 0) return "";
  return tasks === 1
    ? "Its task is put on hold until you release it in the TUI. "
    : "Its tasks are put on hold until you release them in the TUI. ";
}

/** Everything but the checks and the changes. */
function Summary({ about: { why, decision, summary, suggestions, results, told } }: { about: OpenReview }) {
  return (
    <>
      {why && (why.weight === "note"
        ? <p class={`can-select ${styles.why} ${COLORS.quiet}`}>{why.text}</p>
        : <div class={styles.why}><Problem isWarning={why.weight === "warning"}>{why.text}</Problem></div>)}
      <Text name={texts.details.decision_of_worker} blocks={decision} />
      {/* Without its heading, it would look like a part of the decision. */}
      {decision.length > 0 ? <Text name={texts.details.summary.web} blocks={summary} /> : <Markdown blocks={summary} />}
      <Suggestions of={suggestions} />
      {results.length > 0 && (
        <section class={headings.part}>
          <h2 class={headings.section}>{texts.review.tasks.web}</h2>
          <ul>
            {results.map(({ task, title, icon, words, reason }) => (
              <li key={task} class={`${boxes.box} ${styles.result}`}>
                <Disc icon={icon} />
                <div>
                  <h3 class={headings.item}><TaskNumber task={task} /> {title}</h3>
                  <p class="can-select">{reason ? `${words}: ${reason}` : words}</p>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      {told.length > 0 && (
        <section class={headings.part}>
          <h2 class={headings.section}>{texts.review.messages_to_worker.web}</h2>
          {told.map(({ who, text }, index) => <Fold key={index} title={who} blocks={text} />)}
        </section>
      )}
    </>
  );
}

function Checks({ checks }: { checks: Check[] }) {
  if (checks.length === 0) return null;
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{texts.review.checks.web}</h2>
      {checks.map(({ command, passed, output }, index) => {
        const color = passed ? COLORS.good : COLORS.bad;
        const name = <>{passed ? <TickIcon /> : <CrossIcon />} {passed ? "passed" : "failed"}: <code>{command}</code></>;
        if (passed || !output.trim()) {
          return <p key={index} class={`${styles.check} ${passed ? "" : styles.failed} ${color}`}>{name}</p>;
        }
        return (
          <details key={index} class={`${folds.fold} ${styles.check} ${styles.failed} ${color}`}>
            <summary><span>{name}</span></summary>
            <div class={folds.text}><div class={styles.output}>{output}</div></div>
          </details>
        );
      })}
    </section>
  );
}

/** Those that agents opened for this work. At first one row, so that the changes stay close. */
function Images({ above, files }: { above: Route & { project: ProjectId; review: AssignmentId }; files: string[] }) {
  const [showsAll, setShowsAll] = useKeptState(`images ${above.review}`, () => false);
  /** How many fit side by side. */
  const [fitting, setFitting] = useState(1);
  const row = useRef<HTMLDivElement>(null);
  const isEmpty = files.length === 0;
  useLayoutEffect(() => {
    const element = row.current;
    if (!element) return;
    const measure = () => {
      const list = element.querySelector("ul")!;
      const width = list.querySelector("li")!.offsetWidth;
      // Nothing has a width while the sheet is closed.
      if (width === 0) return;
      const gap = parseFloat(getComputedStyle(list).columnGap);
      setFitting(Math.max(1, Math.floor((list.clientWidth + gap) / (width + gap))));
    };
    measure();
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [isEmpty]);
  if (isEmpty) return null;
  const shown = showsAll ? files : files.slice(0, fitting);
  return (
    <section class={headings.part}>
      <div class={headings.row}>
        <h2 class={headings.section}>{texts.output.images}</h2>
        {files.length > fitting && (
          <button class={styles.more} type="button" onClick={() => setShowsAll(!showsAll)}>
            {showsAll ? texts.review.fewer_images_button.web : `Show all ${files.length}`}
          </button>
        )}
      </div>
      <div ref={row}>
        <SeenPictures above={above} images={shown.map((file) => ({ key: file, file }))} all={files} by="the agents" />
      </div>
    </section>
  );
}
