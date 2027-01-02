// The ideas of a project, a place of its own beside the plan: their list, and above it the
// conversation of the one that is open.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { hasNew, seenWith } from "./answers";
import { Bar, projectTitle } from "./bar";
import { useCovered } from "./covered";
import { AnswerLink } from "./handed-over";
import { PartLinks } from "./idea-sheet";
import { PlusIcon } from "./icons";
import * as styles from "./ideas.module.css";
import * as keys from "./keys.module.css";
import { useKeptScroll } from "./kept";
import { keepSeen, knownSeen, type SeenIdeas } from "./known";
import { LimitsButton } from "./limits";
import { PageLink } from "./links";
import type { Heard, IdeaTalk } from "./live";
import { type Outbox, outboxOf } from "./outbox";
import { goOver, goUpTo, type IdeaPlace, isFromInbox, mayMove, type ViewName } from "./route";
import { carryOut } from "./sending";
import * as states from "./states.module.css";
import { COLORS, nameOf, startsRuns, type Status } from "./status";
import { useStore } from "./store";
import { Talk } from "./talk";
import * as talks from "./talk.module.css";
import type { IdeaId, ListedIdea, ProjectId } from "./types";
import { ageOf } from "./when";
import { waitingFor } from "./write";

type Props = {
  id: ProjectId;
  /** The one that is open, also while the user is elsewhere. */
  idea: IdeaPlace | undefined;
  heard: Heard;
  talk: IdeaTalk;
  /** Up to when the user has seen each idea. */
  seen: SeenIdeas;
  /** The user is here. */
  isActive: boolean;
  /** Something is above it, such as an image. */
  isCovered: boolean;
  /** How the plan is shown. */
  view: ViewName | undefined;
  status: Status;
  /** The user writes to the agent, so its draft is compared with what is there now. */
  onTell: () => void;
};

const AGENT = { name: "Agent", who: "the agent" };
const STOPPED = "This project is stopped. Start it to see its ideas.";

/** Keeps what the user has seen on this device. `shown` is the idea in front of them. */
export function useSeenIdeas(project: ProjectId, ideas: ListedIdea[] | undefined, shown: IdeaId | undefined): SeenIdeas {
  const [seen, setSeen] = useState(() => knownSeen(project));
  const [isVisible, setVisible] = useState(() => document.visibilityState === "visible");
  useEffect(() => {
    const update = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  const now = useMemo(
    () => (ideas ? seenWith(ideas, seen, isVisible ? shown : undefined) : seen),
    [ideas, seen, isVisible, shown],
  );
  useEffect(() => {
    if (now === seen) return;
    keepSeen(project, now);
    setSeen(now);
  }, [now]);
  return now;
}

export function IdeasPage(props: Props) {
  const { id, idea, heard, seen, isActive, isCovered, view, status } = props;
  const { project, ideas } = heard;
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  const list = useRef<HTMLDivElement>(null);
  useCovered({ page, title });
  useKeptScroll(list, `ideas ${id}`, undefined, true);
  const isCurrent = status[0] === "good";
  const isStopped = project?.state === "stopped";
  const here = { project: id, isIdeas: true, view } as const;

  const fresh = outboxOf(id, "new");
  useStore(fresh);
  useEffect(() => fresh.find(ideas ?? []), [ideas, fresh.told]);
  /** The idea that has begun here, so its conversation goes on in the same field. */
  const begunHere = useRef<IdeaId>(undefined);
  const { begun } = fresh;
  useLayoutEffect(() => {
    if (begun === undefined || !isActive || isCovered) return;
    fresh.begun = undefined;
    if (idea !== "new") return;
    begunHere.current = begun;
    goOver({ ...here, idea: begun });
  }, [begun, isActive, isCovered]);
  if (idea !== "new" && idea !== begunHere.current) begunHere.current = undefined;

  const isDone = ({ status }: ListedIdea) => status === "planned" || status === "closed";
  const open = ideas?.filter((idea) => !isDone(idea)) ?? [];
  const others = ideas?.filter(isDone) ?? [];
  const rows = (some: ListedIdea[]) => (
    <ul class={styles.rows}>
      {some.map((one) => (
        <Row
          key={one.id}
          project={id}
          idea={one}
          isNew={hasNew(one, seen)}
          words={heard.ideaWork?.find(({ id }) => id === one.id)?.words}
        />
      ))}
    </ul>
  );
  return (
    <>
      <main ref={page} class={styles.page} inert={idea !== undefined}>
        <Bar
          bar={title}
          {...projectTitle(project, status, here)}
          status={status}
          runs={isStopped || project?.state === "paused" ? project : undefined}
          limits={<LimitsButton windows={isStopped ? undefined : heard.limits} place={here} isCurrent={isCurrent} />}
        />
        <div class={styles.middle}>
          <div ref={list} class={`${styles.list} ${isCurrent ? "" : states.old}`}>
            {ideas && (
              <div class={styles.top}>
                <h2 class={styles.heading}>IDEAS</h2>
                <PageLink class={styles.new} to={{ ...here, idea: "new" }} onOpen={() => (fresh.wantsFocus = true)}>
                  <PlusIcon /> New idea <Unsent outbox={fresh} />
                </PageLink>
              </div>
            )}
            {!ideas && isStopped && <p class={styles.hint}>{STOPPED}</p>}
            {ideas?.length === 0 && (
              <p class={styles.hint}>
                Discuss an idea with an agent before there are any tasks. Nothing changes in the plan.
              </p>
            )}
            {open.length > 0 && rows(open)}
            {others.length > 0 && <h2 class={`${styles.heading} ${styles.others}`}>PLANNED AND CLOSED</h2>}
            {others.length > 0 && rows(others)}
          </div>
        </div>
      </main>
      {idea !== undefined && (
        <IdeaPage
          key={begunHere.current !== undefined ? "new" : idea}
          {...props}
          idea={idea}
          isBegunHere={begunHere.current !== undefined}
        />
      )}
    </>
  );
}

/** Whether something for it was not sent yet. */
function Unsent({ outbox }: { outbox: Outbox }) {
  useStore(outbox);
  return outbox.hasUnsent ? <span class={`${styles.unsent} ${COLORS.warning}`}>✎ Not sent</span> : null;
}

/** What happens with an idea, in the words and colors of the TUI. */
function stateOf({ status }: ListedIdea, isNew: boolean, words = "works"): [string, string] {
  switch (status) {
    case "works":
      return [`● ${words}`, styles.works];
    case "asks_architect":
      return ["● asks architect", styles.architect];
    case "failed":
      return ["✗ failed", styles.bad];
    case "asks":
      return ["? asks you", styles.you];
    case "planned":
      return ["✓ planned", styles.good];
    case "closed":
      return ["– closed", ""];
    default:
      if (isNew) return ["● new answer", styles.answered];
      return status === "draft" ? ["○ draft", styles.answered] : ["○ open", ""];
  }
}

type RowProps = { project: ProjectId; idea: ListedIdea; isNew: boolean; words: string | undefined };

function Row({ project, idea, isNew, words }: RowProps) {
  const [state, color] = stateOf(idea, isNew, words);
  return (
    <li>
      <PageLink
        class={`${styles.row} ${idea.waits ? styles.waits : ""} ${idea.status === "works" ? styles.working : ""}`}
        to={{ project, isIdeas: true, idea: idea.id }}
      >
        <span class={styles.name}>{idea.title}</span>{" "}
        <span class={`${styles.label} ${styles.state} ${color}`}>{state}</span>{" "}
        <span class={styles.line}>
          {/* What it has, in the words of `PartLinks`. */}
          {idea.questions > 0 && <span class={`${styles.label} ${styles.you}`}>Questions {idea.questions}</span>}{" "}
          {idea.decisions > 0 && <span class={styles.label}>Decisions {idea.decisions}</span>}{" "}
          {idea.planned > 0 && <span class={`${styles.label} ${styles.planned}`}>In the plan {idea.planned}</span>}{" "}
          <Unsent outbox={outboxOf(project, idea.id)} />{" "}
          <span class={styles.age}>{ageOf(idea.changed_at)}</span>
        </span>
      </PageLink>
    </li>
  );
}

function IdeaPage(props: Props & { idea: IdeaPlace; isBegunHere: boolean }) {
  const { id, idea, heard, talk, isActive, isBegunHere, view, status, onTell } = props;
  const { project, ideas } = heard;
  const [comes] = useState(() => isActive && mayMove());
  const place = { project: id, isIdeas: true, idea, view } as const;
  const isNew = idea === "new";
  const one = ideas?.find((one) => one.id === idea);
  const { messages } = talk.conversation;
  useStore(talk.conversation);
  const isStopped = project?.state === "stopped";
  const missing = !ideas
    ? isStopped && STOPPED
    // One that has just begun comes with the next list.
    : !isNew && !one && !isBegunHere && "This idea is not in the project.";
  const isUnread = !!talk.problem && !messages;
  const closed = one?.status === "closed"
    ? "This idea is closed."
    : one?.status === "planned" && "Its tasks are in the plan.";
  const { questions } = talk;
  const open = useMemo(() => new Set(questions?.map(({ id }) => id)), [questions]);
  const isWorking = one?.status === "works";
  return (
    <div class={`${styles.above} ${comes ? styles.coming : ""}`}>
      <Talk
        {...{ place, isActive, status }}
        name={`idea ${id} ${idea}`}
        speaker={AGENT}
        thinks={!!project && startsRuns(project)}
        conversation={talk.conversation}
        architect={heard.architect}
        open={open}
        outbox={outboxOf(id, idea)}
        bar={(bar) => (
          <Bar
            bar={bar}
            title={isNew ? "New idea" : one?.title ?? "Idea"}
            canSelect={!!one}
            state={project ? nameOf(project) : status[1]}
            status={status}
            back={{ label: isFromInbox() ? "Back to the Inbox" : "Back to all ideas", onBack: () => goUpTo({ project: id, isIdeas: true, view }) }}
            runs={isStopped || project?.state === "paused" ? project : undefined}
            limits={
              <LimitsButton
                windows={isStopped ? undefined : heard.limits}
                place={place}
                isCurrent={status[0] === "good"}
              />
            }
          >
            {one && !isUnread && <PartLinks place={place} talk={talk} />}
          </Bar>
        )}
        missing={missing
          ? <p class={talks.hint}>{missing}</p>
          : isUnread && <p class={`can-select ${talks.hint} ${COLORS.bad}`} role="alert">{talk.problem}</p>}
        isNew={isNew || (isBegunHere && !messages)}
        isReady={isNew ? !!ideas : undefined}
        hint="What do you have in mind? Describe it, and an agent looks at the code and asks what is still open. Nothing changes in the plan."
        answer={(question) => (
          <AnswerLink
            to={{ ...place, question: { work: null, id: question } }}
            question={questions?.find(({ id }) => id === question)}
          />
        )}
        onTell={onTell}
        isReadUnknown
        unknown={isNew ? "Nobody knows whether it has arrived. If it has, the idea is in the list." : undefined}
        end={one?.problem && one.status === "failed" && (
          <div class={styles.failed}>
            <p class={`can-select ${COLORS.bad}`} role="alert">✗ The agent failed: {one.problem}</p>
            <p>Write a message, and it tries once more.</p>
          </div>
        )}
        invitation={isNew ? "Describe your idea or ask @architect" : "Write about this idea or to @architect"}
        why={(isForArchitect) => (
          project ? waitingFor(project, isForArchitect ? "architect" : { id: one?.id, isWorking }) : ""
        )}
        closed={closed && one
          ? <Reopen project={id} idea={one.id} text={closed} isCurrent={status[0] === "good" && !isStopped} />
          : undefined}
        newest={isNew ? Math.max(0, ...(ideas ?? []).map(({ id }) => id)) : undefined}
      />
    </div>
  );
}

/** In the place of the text field: why nobody can write here, and how to go on with the idea. */
function Reopen({ project, idea, text, isCurrent }: {
  project: ProjectId;
  idea: IdeaId;
  text: string;
  isCurrent: boolean;
}) {
  const [isSending, setSending] = useState(false);
  const [problem, setProblem] = useState<string>();
  const open = async () => {
    setSending(true);
    setProblem(undefined);
    const noAnswer = "The server did not answer. Try again.";
    setProblem(await carryOut({ type: "reopen_idea", project, idea }, noAnswer));
    setSending(false);
  };
  return (
    <div class={styles.closed}>
      <p>{text}</p>
      <button class={keys.key} type="button" disabled={!isCurrent || isSending} onClick={open}>
        {isSending ? "Sending..." : "Open again"}
      </button>
      {problem && <p class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>}
    </div>
  );
}
