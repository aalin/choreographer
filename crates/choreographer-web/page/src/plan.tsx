import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as boxes from "./boxes.module.css";
import { CommentBox, UnsentComment } from "./comment";
import { type SheetProps, useDecision } from "./decision";
import { keepDraft, readDraft, removeDraft } from "./drafts";
import { Disc } from "./disc";
import { Fold } from "./fold";
import { Outcome, useArchitect, WhereDecided } from "./handed-over";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { Problem } from "./notice";
import { TaskNumbers } from "./number";
import * as styles from "./plan.module.css";
import type { Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { Change, ChangeDetail, ChangeKind, OpenProposal, ProposalId } from "./types";

type Props = SheetProps & {
  id: ProposalId;
  /** All that wait now. Nothing until the server has said it. */
  proposals: OpenProposal[] | undefined;
  hasArchitect: boolean;
  /** The conversation with the planner. */
  chat: Route;
};

const WORDS = {
  stopped: texts.proposal.stopped.web,
  over: texts.notices.proposal_decided.web,
};

/** A change of the plan, which the user accepts or rejects. */
export function PlanSheet(props: Props) {
  const { project, id, proposals, isCurrent } = props;
  const place: Route = { project: project.id, proposal: id };
  // A comment is about the whole proposal, so it stays when the plan changes.
  const [comment, setComment] = useState(() => readDraft<string>(place) ?? "");
  const [isRejecting, setRejecting] = useState(false);
  const open = proposals?.find((one) => one.id === id);
  // It stays readable when it is over.
  const last = useRef<OpenProposal>(undefined);
  if (open) last.current = open;
  const proposal = last.current;
  const decision = useDecision(props, !!open, WORDS);
  const { isSending, isStaying, isOver, canSend, notice, problem, send } = decision;
  const architect = useArchitect({
    project,
    state: proposal?.architect,
    what: { type: "proposal", id, revision: proposal?.revision ?? 0 },
    about: { type: "proposal", id },
    isThere: props.hasArchitect,
    decision,
  });

  // The changes that the user has had the time to read. The number of the plan alone also changes
  // when something else in the plan does.
  const shown = proposal && contentOf(proposal);
  const [read, setRead] = useState(shown);
  useEffect(() => {
    if (read === undefined) setRead(shown);
  }, [shown]);
  const hasChanged = read !== undefined && read !== shown;
  const top = useRef<HTMLHeadingElement>(null);

  if (!proposal) {
    return (
      <Sheet frame={props.frame} icon="plan" name={texts.proposal.title.web} actions={<p role="status">{notice}</p>}>
        {isOver && <UnsentComment text={comment} />}
        {!notice && <p class={COLORS.quiet}>{texts.proposal.not_here.web}</p>}
      </Sheet>
    );
  }

  const write = (text: string) => {
    setComment(text);
    if (text) keepDraft(place, text);
    else removeDraft(place);
  };
  const forget = () => removeDraft(place);
  const accept = () =>
    send({ type: "proposal", id }, "Accepted", {
      type: "accept_proposal",
      project: project.id,
      proposal: id,
      revision: proposal.revision,
    }, forget);
  const reject = () =>
    send({ type: "proposal", id }, "Rejected", {
      type: "reject_proposal",
      project: project.id,
      proposal: id,
      comment: comment.trim(),
    }, forget);
  const readAgain = () => {
    setRead(shown);
    top.current?.scrollIntoView();
  };

  const fits = proposal.problem === null;
  const why = !isCurrent
    ? texts.deciding.not_connected.web
    : notice || (!fits
      ? texts.deciding.only_reject
      : hasChanged
        ? texts.proposal.plan_changed.web
        : "");
  // What a second tap would hit is never what decides: it is in the place of the other button.
  const buttons = architect.question || (isRejecting ? (
    <>
      <CommentBox
        key="comment"
        label={texts.text_boxes.title_rejection.web}
        value={comment}
        isFixed={isSending}
        onChange={write}
      />
      <button
        key="back"
        class={keys.key}
        type="button"
        disabled={isSending}
        onClick={() => setRejecting(false)}
      >
        {texts.buttons.back.web}
      </button>
      <button key="no" class={keys.bad} type="button" disabled={!canSend} onClick={reject}>
        {isSending && !isStaying ? texts.buttons.sending.web : texts.buttons.reject}
      </button>
    </>
  ) : (
    <>
      {architect.line}
      {hasChanged && fits ? (
        <button key="again" class={keys.key} type="button" onClick={readAgain}>
          {texts.buttons.read_again.web}
        </button>
      ) : (
        <button
          key="reject"
          class={keys.bad}
          type="button"
          disabled={!canSend}
          onClick={() => setRejecting(true)}
        >
          {texts.buttons.reject}
        </button>
      )}
      <button
        key="accept"
        class={keys.go}
        type="button"
        disabled={!canSend || !fits || hasChanged}
        onClick={accept}
      >
        {isSending && !isStaying ? texts.buttons.sending.web : texts.buttons.accept}
      </button>
    </>
  ));
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={hasChanged ? COLORS.warning : COLORS.quiet} role="status">{why}</p>
      {isOver ? <UnsentComment key="unsent" text={comment} /> : buttons}
      {isOver && <WhereDecided key="decided" state={proposal.architect} chat={props.chat} />}
    </>
  );
  return (
    <Sheet frame={props.frame} icon="plan" name={texts.proposal.title.web} actions={actions}>
      <h1 ref={top} class={headings.title}>{proposal.who} a change</h1>
      <Markdown blocks={proposal.reason} />
      {proposal.causes.map((cause) => <p key={cause} class={`can-select ${styles.cause} ${COLORS.quiet}`}>{cause}</p>)}
      <Outcome state={proposal.architect} />
      {fits ? (
        <Changes changes={proposal.changes} />
      ) : (
        <Problem>It does not fit the plan any more: {proposal.problem}</Problem>
      )}
    </Sheet>
  );
}

/** Everything that the user reads before the decision. */
const contentOf = ({ reason, causes, problem, changes }: OpenProposal) =>
  JSON.stringify([reason, causes, problem, changes]);

const KINDS: Record<ChangeKind, [string, string]> = {
  added: [texts.proposal.added.web, styles.added],
  changed: [texts.proposal.changed.web, styles.changed],
  removed: [texts.proposal.removed.web, styles.removed],
};

function Changes({ changes }: { changes: Change[] }) {
  const counts = (Object.keys(KINDS) as ChangeKind[]).flatMap((kind) => {
    const count = changes.filter((change) => change.kind === kind).length;
    return count > 0 ? [`${count} ${kind}`] : [];
  });
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{counts.join(", ") || texts.proposal.no_changes.web}</h2>
      <ul>
        {changes.map((change, index) => (
          // With its name, so that an open text closes if something else takes its place.
          <ChangeCard key={`${index} ${change.task} ${change.title}`} change={change} />
        ))}
      </ul>
    </section>
  );
}

function ChangeCard({ change: { kind, task, title, details } }: { change: Change }) {
  const [word, color] = KINDS[kind];
  return (
    <li class={boxes.box}>
      <p class={`${styles.kind} ${color}`}><Disc icon={kind} />{word}</p>
      <h3 class={headings.item}><TaskNumbers tasks={task === null ? [] : [task]} />{title}</h3>
      {details.map((detail, index) => <Detail key={index} kind={kind} detail={detail} />)}
      {kind === "changed" && details.length === 0 && (
        <p class={COLORS.quiet}>{texts.proposal.only_removed}</p>
      )}
    </li>
  );
}

function Detail({ kind, detail }: { kind: ChangeKind; detail: ChangeDetail }) {
  if (detail.type === "line") return <p class={`can-select ${styles.line}`}>{detail.text}</p>;
  const { name, text, old } = detail;
  const isNew = kind === "changed" && old.length === 0;
  const title = name ?? texts.task.description;
  return (
    <div class={styles.text}>
      {name === null
        ? <Markdown blocks={text} />
        : <Fold title={old.length > 0 ? `${title}, changed` : isNew ? `${title}, new` : title} blocks={text} />}
      {old.length > 0 && <Fold title={`${title} until now`} blocks={old} />}
    </div>
  );
}
