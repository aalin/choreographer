// What connected agents decided: the list in a sheet of its own, what leads to it, and the part of a
// task that says it. Nothing of this waits for the user.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ask } from "./api";
import * as boxes from "./boxes.module.css";
import { joined, type List, markRead, upTo } from "./decisions";
import { Fold } from "./fold";
import * as headings from "./headings.module.css";
import { AgentIcon } from "./icons";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import type { Decisions } from "./live";
import { Markdown } from "./markdown";
import { TaskLinks, TaskNumbers } from "./number";
import { goTo, type Route } from "./route";
import * as styles from "./settled.module.css";
import { type Frame, Sheet } from "./sheet";
import { COLORS, problemIn } from "./status";
import type { Block, Decision, FromPage, ProjectId, Section, SentBack, TaskDetails, TaskId } from "./types";
import { dayName, timeOf } from "./when";

const NO_ANSWER = texts.connection.no_answer.web;

/** In all views of the plan, while there is something new. */
export function NewDecisions({ place, unread }: { place: Route; unread: number }) {
  return (
    <PageLink class={styles.new} to={{ ...place, decisions: true }}>
      <AgentIcon />{unread === 1 ? "1 new decision" : `${unread} new decisions`}
    </PageLink>
  );
}

/** At the end of the list of tasks, while there is nothing new. */
export function AllDecisions({ place }: { place: Route }) {
  return (
    <PageLink class={styles.all} to={{ ...place, decisions: true }}>
      <AgentIcon />{texts.decisions.window.web}
    </PageLink>
  );
}

type Shown = {
  list?: List;
  /** The newest entry that the user has seen. Those that arrive later wait, so that nothing moves. */
  newest?: number;
};

/** What was in the sheet when something in it has led to a task, for when the user comes back. */
let left: { project: ProjectId; shown: Shown } | undefined;

function takeLeft(project: ProjectId): Shown {
  const shown = left?.project === project ? left.shown : {};
  left = undefined;
  return shown;
}

type Props = {
  frame: Frame;
  project: ProjectId;
  /** Where it is, without the sheet. */
  place: Route;
  isStopped: boolean;
  isCurrent: boolean;
  /** Nothing until the server has said it. */
  decisions: Decisions | undefined;
  sections: Section[] | undefined;
};

export function DecisionsSheet({ frame, project, place, isStopped, isCurrent, decisions, sections }: Props) {
  const canRead = isCurrent && !isStopped;
  const [{ list, newest }, setShown] = useState(() => takeLeft(project));
  const [problem, setProblem] = useState("");
  const [isMarking, setMarking] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const content = useRef<HTMLDivElement>(null);

  const last = useRef<{ isOpen: boolean; shown: Shown }>(undefined);
  last.current = { isOpen: frame.isOpen, shown: { list, newest } };
  useLayoutEffect(() => () => {
    if (last.current!.isOpen) left = { project, shown: last.current!.shown };
  }, []);

  const add = (portion: List) =>
    setShown((last) => {
      const list = joined(last.list, portion);
      return { list, newest: last.newest ?? list.entries[0]?.id };
    });

  // All that is here is read again, because the user can also mark entries in the TUI.
  useEffect(() => {
    if (!canRead) return;
    const oldest = last.current!.shown.list?.entries.at(-1)?.id;
    let stop = () => {};
    const read = (before: number | null, known: List | undefined) => {
      stop = ask({ type: "read_settled", project, before }, (answer) => {
        if (answer?.type !== "settled") {
          return setProblem(`The decisions could not be loaded. ${(answer && problemIn(answer)?.[1]) ?? NO_ANSWER}`);
        }
        const now = joined(known, answer);
        const end = now.entries.at(-1)?.id;
        if (now.has_more && end !== undefined && oldest !== undefined && end > oldest) return read(end, now);
        setProblem("");
        add(now);
      });
    };
    read(null, undefined);
    return () => stop();
  }, [project, canRead, decisions?.mark, attempt]);

  const mark = (decision: number, andOlder: boolean) => {
    setMarking(true);
    const request: FromPage = { type: "mark_settled_read", project, decision, and_older: andOlder };
    ask(request, (answer) => {
      setMarking(false);
      if (answer?.type !== "done") {
        return setProblem(`Nothing was marked. ${(answer && problemIn(answer)?.[1]) ?? NO_ANSWER}`);
      }
      setProblem("");
      setShown((last) => ({ ...last, list: last.list && markRead(last.list, decision, andOlder) }));
    });
  };

  const [entries, waiting] = list ? upTo(list, newest) : [[], 0];
  const first = entries[0];
  // Older ones that are not read yet may still be on the server.
  const hasUnread = entries.some(({ is_read }) => !is_read) || (!!list?.has_more && (decisions?.unread ?? 0) > waiting);
  const showNewer = () => {
    setShown((last) => ({ ...last, newest: last.list?.entries[0]?.id }));
    content.current?.scrollTo(0, 0);
    content.current?.focus({ preventScroll: true });
  };
  const inPlan = new Set(sections?.flatMap(({ open, finished }) => [...open, ...finished].map(({ task }) => task)));
  const notice = isStopped ? texts.decisions.stopped.web : "";
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="notice" class={COLORS.quiet} role="status">{notice}</p>
      {problem && canRead && (
        <button key="again" class={keys.key} type="button" onClick={() => setAttempt((last) => last + 1)}>{texts.buttons.try_again}</button>
      )}
      {waiting > 0 && (
        <button key="newer" class={keys.key} type="button" onClick={showNewer}>Show {waiting} newer</button>
      )}
      {first && hasUnread && (
        <button
          key="all"
          class={keys.key}
          type="button"
          disabled={!canRead || isMarking}
          onClick={() => mark(first.id, true)}
        >
          {texts.decisions.mark_all_as_read}
        </button>
      )}
    </>
  );
  return (
    <Sheet frame={frame} icon="decisions" name={texts.decisions.tab} actions={actions} content={content} isPlaceKept>
      <h1 class={headings.title}>{texts.decisions.window.web}</h1>
      {!list && canRead && !problem && <p class={COLORS.quiet}>{texts.decisions.reading}</p>}
      {list && !first && <p class={COLORS.quiet}>{texts.decisions.empty}</p>}
      <ul>
        {entries.map((one) => (
          <Entry
            key={one.id}
            decision={one}
            project={project}
            place={place}
            inPlan={inPlan}
            canMark={canRead && !isMarking}
            onRead={() => mark(one.id, false)}
          />
        ))}
      </ul>
      {list?.has_more && entries.length > 0 && (
        <Older key={entries.at(-1)!.id} {...{ project, canRead }} before={entries.at(-1)!.id} onRead={add} />
      )}
    </Sheet>
  );
}

type EntryProps = {
  project: ProjectId;
  decision: Decision;
  place: Route;
  /** The tasks that can be opened. */
  inPlan: Set<TaskId | null>;
  canMark: boolean;
  onRead: () => void;
};

function Entry({ project, decision, place, inPlan, canMark, onRead }: EntryProps) {
  const { who, at, tasks, idea, about, decided, comment, changes, question, answer, has_several, reason, is_read } = decision;
  const [task] = tasks;
  const isSingle = tasks.length === 1 && task !== undefined && inPlan.has(task);
  return (
    <li class={boxes.box}>
      <Who words={who} at={at}>{!is_read && <span class={styles.unread}>{texts.decisions.new.web}</span>}</Who>
      {isSingle || idea !== null
        ? (
          <PageLink
            class={`${styles.about} ${styles.opens}`}
            to={idea === null ? { ...place, task } : { project, isIdeas: true, idea }}
          >
            <span><TaskNumbers tasks={tasks} />{about}</span>
          </PageLink>
        )
        : (
          <p class={`can-select ${styles.about}`}>
            <TaskLinks tasks={tasks} canShow={(one) => inPlan.has(one)} onShow={(one) => goTo({ ...place, task: one })} />{" "}
            {about}
          </p>
        )}
      {decided && <p class={`can-select ${styles.decided}`}>{decided}</p>}
      <Texts
        named={[
          [texts.decisions.comment, comment],
          [texts.decisions.changes, changes],
          [has_several ? texts.decisions.questions : texts.decisions.question, question],
          [has_several ? texts.decisions.answers : texts.decisions.answer, answer],
          [texts.decisions.reason, reason],
        ]}
      />
      {!is_read && (
        <button class={`${keys.key} ${styles.read}`} type="button" disabled={!canMark} onClick={onRead}>{texts.decisions.mark_as_read}</button>
      )}
    </li>
  );
}

/** Who decided, and when. */
function Who({ words, at, children }: { words: string; at?: number; children?: ComponentChildren }) {
  return (
    <p class={`can-select ${styles.who}`}>
      {words} {at !== undefined && <time>{dayName(at)}, {timeOf(at)}</time>} {children}
    </p>
  );
}

/** Those that are not empty, each below its name. */
function Texts({ named }: { named: [string, Block[]][] }) {
  return named.map(([name, blocks]) =>
    blocks.length > 0 && (
      <div key={name} class={styles.text}>
        <h2 class={headings.label}>{name}</h2>
        <Markdown blocks={blocks} />
      </div>
    ));
}

/** Begins to read before the user is there. */
const AHEAD = "600px";

type OlderProps = {
  project: ProjectId;
  canRead: boolean;
  before: number;
  onRead: (portion: List) => void;
};

/** At the end of the list, while there is more. */
function Older({ project, canRead, before, onRead }: OlderProps) {
  const place = useRef<HTMLDivElement>(null);
  const [isNear, setNear] = useState(false);
  const [hasFailed, setFailed] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver(
      (entries) => setNear(entries.at(-1)!.isIntersecting),
      { scrollMargin: AHEAD } as IntersectionObserverInit,
    );
    observer.observe(place.current!);
    return () => observer.disconnect();
  }, []);
  const isWanted = isNear && canRead && !hasFailed;
  useEffect(() => {
    if (!isWanted) return;
    return ask({ type: "read_settled", project, before }, (answer) =>
      answer?.type === "settled" ? onRead(answer) : setFailed(true));
  }, [isWanted]);
  return (
    <div ref={place} class={styles.older}>
      {hasFailed
        ? <button class={keys.key} type="button" disabled={!canRead} onClick={() => setFailed(false)}>{texts.decisions.show_older_button.web}</button>
        : <p class={COLORS.quiet}>{texts.decisions.loading_older}</p>}
    </div>
  );
}

/** What connected agents decided about the work on a task. */
export function DecidedByAgents({ details: { approach, answered, reviewed } }: { details: TaskDetails }) {
  if (!approach && answered.length === 0 && reviewed.length === 0) return null;
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{texts.decisions.window.web}</h2>
      <ul>
        {approach && (
          <li key="approach" class={boxes.box}>
            <Who words={approach.words} />
            <Texts named={[[texts.decisions.comment, approach.comment], [texts.decisions.answers, approach.answers]]} />
            <Fold title={`The approach, version ${approach.version}`} blocks={approach.text} />
          </li>
        )}
        {answered.map(({ words, at, question, answer, reason }, index) => (
          <li key={index} class={boxes.box}>
            <Who words={words} at={at} />
            <Texts named={[[texts.decisions.question, question], [texts.decisions.answer, answer], [texts.decisions.reason, reason]]} />
          </li>
        ))}
        {reviewed.map(({ words, at, changes, reason }, index) => (
          <li key={`review ${index}`} class={boxes.box}>
            <Who words={words} at={at} />
            <Texts named={[[texts.decisions.changes, changes], [texts.decisions.reason, reason]]} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** In a review: what connected agents asked for when they sent the work back. */
export function SentBackBefore({ all }: { all: SentBack[] }) {
  if (all.length === 0) return null;
  return (
    <div class={styles.before}>
      {all.map(({ words, changes, is_long }, index) =>
        is_long ? <Fold key={index} title={words} blocks={changes} /> : (
          <div key={index} class={styles.short}>
            <p class={`can-select ${styles.who}`}>{words}:</p>
            <Markdown blocks={changes} />
          </div>
        )
      )}
    </div>
  );
}
