// The details of one task: what it is about, how its work goes, and what its worker did last.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { send } from "./api";
import type { Card } from "./decided";
import * as styles from "./details.module.css";
import { Disc } from "./disc";
import { useFollowing } from "./following";
import { Fold } from "./fold";
import { SIGNS } from "./icons";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { sheetOf } from "./needs";
import { TaskLinks, TaskNumber, TaskNumbers } from "./number";
import { goOver } from "./route";
import { type Frame, Sheet } from "./sheet";
import { COLORS, colorOf, problemIn } from "./status";
import type {
  AssignmentId,
  Block,
  CallState,
  Entry,
  FromPage,
  Item,
  Need,
  Overview,
  Project,
  ProjectId,
  Section,
  TaskDetails,
  TaskId,
  ToPage,
} from "./types";

/** The time between an answer with the newest output and the next request. */
const PAUSE = 3_000;
const NO_ANSWER = "The server did not answer.";

type Props = {
  frame: Frame;
  project: Project;
  isCurrent: boolean;
  task: TaskId;
  sections: Section[] | undefined;
  overview: Overview | undefined;
  /** Those of NEEDS YOU. */
  cards: Card[];
};

/** Shows another task in the same sheet when the address changes, so it does not slide again. */
export function TaskSheet({ frame, project, isCurrent, task, sections, overview, cards }: Props) {
  const isStopped = project.state === "stopped";
  const items = new Map(sections?.flatMap(({ open, finished }) => [...open, ...finished])
    .map((item) => [item.task, item]));
  const now = items.get(task);
  const last = useRef<Item>(undefined);
  if (now) last.current = now;
  // A task that is gone stays readable.
  const item = now ?? (last.current?.task === task ? last.current : undefined);
  const isGone = isCurrent && !isStopped && !!sections && !now;
  const canRead = isCurrent && !isStopped && !!now;
  const [{ details, problem, isNewer }, readAgain] = useDetails(project.id, task, canRead, [now, overview]);
  const { entries, isLate } = useOutput(project.id, details?.work ?? null, canRead && !!details?.is_running);

  const title = useRef<HTMLHeadingElement>(null);
  const before = useRef(task);
  useLayoutEffect(() => {
    if (before.current === task) return;
    before.current = task;
    // What was tapped is gone, so the focus goes to where the new task begins.
    const content = title.current?.parentElement;
    content?.scrollTo(0, 0);
    content?.focus({ preventScroll: true });
  }, [task]);

  const show = (other: TaskId) => goOver({ project: project.id, task: other });
  const canShow = (other: TaskId) => other !== task && items.has(other);
  const list = (name: string, tasks: TaskId[]) => <Tasks {...{ name, tasks, items, canShow }} onShow={show} />;
  const need = cards.find(({ need, result }) => !result && need.about && need.tasks.includes(task))?.need;
  const notice = isGone
    ? `This task is not in the plan any more.${item ? " You see what was known last." : ""}`
    : isStopped
      ? "The project is stopped. Start it to see how this task goes."
      : isNewer
        ? "This task was changed while you were reading. You see its newest text."
        : "";
  const actions = (
    <>
      <p key="problem" class={COLORS.bad} role="alert">{problem && `The details could not be read. ${problem}`}</p>
      <p key="notice" class={COLORS.quiet} role="status">{notice}</p>
      {problem && canRead && <button key="again" class={keys.key} type="button" onClick={readAgain}>Try again</button>}
      {!isGone && need && <Decide project={project.id} need={need} />}
    </>
  );
  if (!item) {
    return (
      <Sheet frame={frame} icon="needs_instructions" name="Task" actions={actions}>
        <h1 ref={title}><TaskNumber task={task} /></h1>
        {!notice && <p class={COLORS.quiet}>The task is not here yet.</p>}
      </Sheet>
    );
  }
  const [, StateIcon] = SIGNS[item.icon];
  return (
    <Sheet frame={frame} icon={item.icon} name="Task" actions={actions}>
      <h1 ref={title}><TaskNumbers tasks={[task]} />{item.title}</h1>
      {details?.milestone && <p class={styles.milestone}>{details.milestone}</p>}
      <p class={`can-select ${styles.state} ${colorOf(item.icon)}`}>
        <StateIcon />{" "}
        {item.words.map((part) =>
          part.type === "text"
            ? part.text
            : <TaskLinks tasks={part.tasks} canShow={canShow} onShow={show} />)}
      </p>
      {!details && !problem && canRead && <p class={`${styles.part} ${COLORS.quiet}`}>Reading the details...</p>}
      {details && (
        // Another task has its own folds, and its output begins at the end.
        <div key={task}>
          {list("Waits for", details.waits_for)}
          {list("Wait for this task", details.needed_by)}
          {details.steps.length > 0 && <Steps names={details.steps} done={details.steps_done} />}
          {(details.is_running || !!entries?.length) && (
            <Output entries={entries} isLate={isLate} isRunning={details.is_running} />
          )}
          <Text
            name={details.has_failed ? "Why it failed" : "Summary"}
            blocks={details.summary}
            note={details.result}
          />
          <Text name="Description" blocks={details.description} />
          <Instructions blocks={details.specification} />
          <More details={details}>
            {details.group && list("One worker does these together", details.group.tasks)}
          </More>
        </div>
      )}
    </Sheet>
  );
}

const DECIDE: Partial<Record<NonNullable<Need["about"]>["type"], string>> = {
  question: "Answer",
  approach: "Look at the approach",
  review: "Review",
};

/** Where the user decides about it, one tap away. */
function Decide({ project, need }: { project: ProjectId; need: Need }) {
  const to = sheetOf(project, need);
  const name = need.about && DECIDE[need.about.type];
  if (!to || !name) return <p class={COLORS.warning}>You decide about this in the TUI.</p>;
  const [, KindIcon] = SIGNS[need.icon];
  return (
    <button class={`${keys.key} ${styles.decide}`} type="button" onClick={() => goOver(to)}>
      <KindIcon />{name}
    </button>
  );
}

type TasksProps = {
  name: string;
  tasks: TaskId[];
  items: Map<TaskId | null, Item>;
  canShow: (task: TaskId) => boolean;
  onShow: (task: TaskId) => void;
};

function Tasks({ name, tasks, items, canShow, onShow }: TasksProps) {
  if (tasks.length === 0) return null;
  return (
    <section class={styles.part}>
      <h2>{name}</h2>
      <ul>
        {tasks.map((task) => {
          const item = items.get(task);
          const content = (
            <>
              {item && <Disc icon={item.icon} isSmall />}
              <span><TaskNumber task={task} /> {item?.title}</span>
            </>
          );
          return (
            <li key={task}>
              {canShow(task)
                ? <button class={`${styles.task} ${styles.other}`} type="button" onClick={() => onShow(task)}>{content}</button>
                : <p class={styles.task}>{content}</p>}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Steps({ names, done }: { names: string[]; done: number }) {
  return (
    <section class={styles.part}>
      <h2>Steps</h2>
      <ol>
        {names.map((name, index) => {
          const [look, words] = index < done
            ? [styles.done, "done"]
            : index === done ? [styles.at, "now"] : ["", "open"];
          return (
            <li key={index} class={`${styles.step} ${look}`} aria-current={index === done ? "step" : undefined}>
              <span class="can-select">{name}</span> <span class={styles.word}>{words}</span>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

type OutputProps = {
  /** Nothing until it is read. */
  entries: Entry[] | undefined;
  /** It could not be read the last time. */
  isLate: boolean;
  isRunning: boolean;
};

/** Scrolls on its own, and follows the newest entry if the user is at the end. */
function Output({ entries, isLate, isRunning }: OutputProps) {
  const list = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLUListElement>(null);
  const [isAtEnd, toEnd] = useFollowing(list, content);
  return (
    <section class={styles.part}>
      <h2>{isRunning ? "Newest output" : "Last output"}</h2>
      <div ref={list} class={styles.output} role="region" aria-label="Output of the worker" tabIndex={0}>
        <ul ref={content}>
          {entries?.map((entry) => <Line key={entry.id} entry={entry} />)}
          {!entries?.length && (
            <li class={COLORS.quiet}>
              {entries
                ? "There is no output yet. It appears here as soon as the agent does something."
                : "Reading the output..."}
            </li>
          )}
        </ul>
      </div>
      {!isAtEnd && isRunning && <button class={styles.newest} type="button" onClick={toEnd}>↓ Newest</button>}
      {isLate && isRunning && <p class={COLORS.quiet}>The output could not be read. Trying again...</p>}
    </section>
  );
}

const CALLS: Record<CallState, [look: string, words: string | undefined]> = {
  running: [styles.running, undefined],
  worked: [styles.worked, undefined],
  failed: [styles.failed, "failed"],
  unfinished: [styles.unfinished, "not finished"],
};

function Line({ entry: { said } }: { entry: Entry }) {
  if (said.type === "text") return <li class={styles.said}><Markdown blocks={said.text} /></li>;
  const [look, words] = said.state ? CALLS[said.state] : ["", undefined];
  const result = [words, said.result].filter(Boolean).join(": ");
  return (
    <li class={`can-select ${styles.call} ${look}`}>
      <span class={styles.what}>{said.words}</span>
      {result && <span class={styles.result}>{result}</span>}
    </li>
  );
}

function Text({ name, blocks, note }: { name: string; blocks: Block[]; note?: string | null }) {
  if (blocks.length === 0 && !note) return null;
  return (
    <section class={styles.part}>
      <h2>{name}</h2>
      {note && <p class={`can-select ${styles.note}`}>{note}</p>}
      <Markdown blocks={blocks} />
    </section>
  );
}

/** About a screen on a phone. The marks around the texts count, too. */
const LONG = 2_000;

function Instructions({ blocks }: { blocks: Block[] }) {
  if (JSON.stringify(blocks).length < LONG) return <Text name="Instructions" blocks={blocks} />;
  return <div class={styles.part}><Fold title="Instructions" blocks={blocks} /></div>;
}

type MoreProps = {
  details: TaskDetails;
  /** The tasks of the group. */
  children: ComponentChildren;
};

function More({ details: { images, model, group }, children }: MoreProps) {
  return (
    <>
      {images.length > 0 && (
        <section class={styles.part}>
          <h2>{images.length === 1 ? "Image" : "Images"}</h2>
          <ul>{images.map((name, index) => <li key={index} class="can-select">{name}</li>)}</ul>
        </section>
      )}
      {model && (
        <section class={styles.part}>
          <h2>Model</h2>
          <p class="can-select">{model}</p>
        </section>
      )}
      {children}
      {group?.text && <p class={`can-select ${COLORS.quiet}`}>{group.text}</p>}
    </>
  );
}

type Read = {
  details?: TaskDetails;
  /** Why they could not be read. The last ones stay. */
  problem?: string;
  /** Its texts are different from those that the user saw first. */
  isNewer?: boolean;
};

const textsOf = ({ description, specification }: TaskDetails) => JSON.stringify([description, specification]);

/**
 * Reads the details as soon as `canRead`, and again when something that the live connection says
 * changes. Also returns what reads them once more.
 */
function useDetails(project: ProjectId, task: TaskId, canRead: boolean, changing: unknown): [Read, () => void] {
  const [read, setRead] = useState<Read & { task: TaskId }>({ task });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!canRead) return;
    return ask({ type: "read_task", project, task }, (answer) =>
      setRead((last) => {
        const { details, isNewer } = last.task === task ? last : {};
        if (answer?.type !== "task") {
          return { task, details, isNewer, problem: (answer && problemIn(answer)?.[1]) ?? NO_ANSWER };
        }
        const isChanged = !!details && textsOf(details) !== textsOf(answer.details);
        return { task, details: answer.details, isNewer: isNewer || isChanged };
      }));
  }, [project, task, canRead, JSON.stringify(changing), attempt]);
  return [read.task === task ? read : {}, () => setAttempt((last) => last + 1)];
}

/** Sends a request. The result makes sure that nobody hears the answer any more. */
function ask(message: FromPage, onAnswer: (answer: ToPage | undefined) => void): () => void {
  const leaving = new AbortController();
  const { signal } = leaving;
  void send(message, { signal })
    .catch(() => undefined)
    .then((answer) => !signal.aborted && onAnswer(answer));
  return () => leaving.abort();
}

/**
 * The newest output of this work. It is read again and again while `isRunning` and the page is
 * visible, and once more when the work has ended. What was read stays.
 */
function useOutput(project: ProjectId, work: AssignmentId | null, isRunning: boolean): { entries?: Entry[]; isLate: boolean } {
  const [read, setRead] = useState<{ work: AssignmentId | null; entries?: Entry[]; isLate: boolean }>({ work, isLate: false });
  const wasRunning = useRef<AssignmentId | null>(null);
  useEffect(() => {
    if (work === null || (!isRunning && wasRunning.current !== work)) return;
    wasRunning.current = isRunning ? work : null;
    let timer: number | undefined;
    let stop = () => {};
    const next = () => {
      clearTimeout(timer);
      stop();
      // Also when the phone is locked.
      if (document.visibilityState !== "visible") return;
      stop = ask({ type: "read_output", project, work }, (answer) => {
        const entries = answer?.type === "output" ? answer.entries : undefined;
        setRead((last) => ({
          work,
          entries: entries ?? (last.work === work ? last.entries : undefined),
          isLate: !entries,
        }));
        if (isRunning) timer = setTimeout(next, PAUSE);
      });
    };
    next();
    document.addEventListener("visibilitychange", next);
    return () => {
      document.removeEventListener("visibilitychange", next);
      clearTimeout(timer);
      stop();
    };
  }, [project, work, isRunning]);
  return read.work === work ? read : { isLate: false };
}
