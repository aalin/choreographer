// The details of one task: what it is about, and how its work goes.

import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ask } from "./api";
import * as boxes from "./boxes.module.css";
import type { Card } from "./decided";
import * as styles from "./details.module.css";
import { Disc } from "./disc";
import { Times } from "./elapsed";
import * as headings from "./headings.module.css";
import { sheetOf } from "./history";
import { SIGNS } from "./icons";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import { Output } from "./output";
import { useOutput } from "./reading-output";
import { TaskLinks, TaskNumber, TaskNumbers } from "./number";
import { goOver, type Route, type ViewName } from "./route";
import { DecidedByAgents } from "./settled";
import { type Frame, Sheet } from "./sheet";
import { Steps } from "./steps";
import { COLORS, colorOf, problemIn } from "./status";
import { type Tab, Tabs } from "./tabs";
import type {
  Block,
  Item,
  Need,
  Overview,
  Project,
  ProjectId,
  Section,
  Suggested,
  TaskDetails,
  TaskId,
} from "./types";

const NO_ANSWER = texts.connection.no_answer.web;

type Props = {
  frame: Frame;
  project: Project;
  /** What is below it, and stays there, such as the graph or an idea. */
  place: Route;
  view: ViewName | undefined;
  isCurrent: boolean;
  task: TaskId;
  sections: Section[] | undefined;
  overview: Overview | undefined;
  /** Those of the project in the Inbox. */
  cards: Card[];
};

/** Shows another task in the same sheet when the address changes, so it does not slide again. */
export function TaskSheet({ frame, project, place, view, isCurrent, task, sections, overview, cards }: Props) {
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
  const reading = useOutput(project.id, details?.work ?? null, !!details?.is_running, canRead);

  const content = useRef<HTMLDivElement>(null);
  const output = useRef<HTMLDivElement>(null);
  const [title, isCut] = useIsCut(item?.title);
  const before = useRef(task);
  useLayoutEffect(() => {
    if (before.current === task) return;
    before.current = task;
    // What was tapped is gone, so the focus goes to where the new task begins.
    content.current?.scrollTo(0, 0);
    content.current?.focus({ preventScroll: true });
  }, [task]);

  const show = (other: TaskId) => goOver({ ...place, task: other });
  const canShow = (other: TaskId) => other !== task && items.has(other);
  const list = (name: string, tasks: TaskId[]) => <Tasks {...{ name, tasks, items, canShow }} onShow={show} />;
  const isHere = (need: Need) => !!need.about && need.tasks.includes(task);
  // The user can also decide while the architect has it, or take it back.
  const handed = overview?.with_architect.find(isHere);
  const need = handed ?? cards.find(({ need, result }) => !result && isHere(need))?.need;
  const notice = isGone
    ? `This task is not in the plan any more.${item ? " You see what was known last." : ""}`
    : isStopped
      ? texts.details.stopped.web
      : isNewer
        ? texts.details.task_changed.web
        : "";
  const actions = (
    <>
      <p key="problem" class={COLORS.bad} role="alert">{problem && `The details could not be loaded. ${problem}`}</p>
      <p key="notice" class={COLORS.quiet} role="status">{notice}</p>
      {problem && canRead && <button key="again" class={keys.key} type="button" onClick={readAgain}>{texts.buttons.try_again}</button>}
      {!isGone && need && <Decide project={project.id} view={view} need={need} isHanded={!!handed} />}
    </>
  );
  if (!item) {
    return (
      <Sheet frame={frame} icon="needs_instructions" name={texts.details.title.web} actions={actions} content={content}>
        <h1 class={headings.title}><TaskNumber task={task} /></h1>
        {!notice && <p class={COLORS.quiet}>{texts.details.not_here.web}</p>}
      </Sheet>
    );
  }
  const [, StateIcon] = SIGNS[item.icon];
  const top = (
    <>
      <h1 ref={title} class={`${headings.title} ${styles.title}`}><TaskNumbers tasks={[task]} />{item.title}</h1>
      {details?.milestone && <p class={styles.milestone}>{details.milestone}</p>}
      <p class={`can-select ${styles.state} ${colorOf(item.icon)}`}>
        <StateIcon />{" "}
        {item.words.map((part) =>
          part.type === "text"
            ? part.text
            : <TaskLinks tasks={part.tasks} canShow={canShow} onShow={show} />)}
      </p>
      {details?.times && <Times of={details.times} />}
    </>
  );
  const tabsOf = (details: TaskDetails): [Tab, ...Tab[]] => {
    const tabs: [Tab, ...Tab[]] = [{
      key: "overview",
      name: texts.details.overview_tab.web,
      content: (
        <>
          <Text name={texts.details.decision_of_worker} blocks={details.decision} />
          <Text
            name={details.has_failed ? texts.details.why_it_failed.web : texts.details.summary.web}
            blocks={details.summary}
            note={details.result}
          />
          <Suggestions of={details.suggestions} />
          <DecidedByAgents details={details} />
          {isCut && (
            <section class={headings.part}>
              <h2 class={headings.section}>{texts.details.task_title.web}</h2>
              <p class="can-select">{item.title}</p>
            </section>
          )}
          <Text name={texts.task.description} blocks={details.description} />
          {list(texts.task_links.needs, details.waits_for)}
          {list(texts.task_links.needed_by, details.needed_by)}
          <More details={details}>
            {details.group && list(texts.task_links.together.web, details.group.tasks)}
          </More>
        </>
      ),
    }];
    if (reading) {
      tabs.push({
        key: "work",
        name: texts.details.work_tab.web,
        panel: output,
        content: (
          <>
            {details.steps.length > 0 && (
              <section class={headings.part}>
                <h2 class={headings.section}>{texts.output.steps}</h2>
                <Steps
                  steps={details.steps.map((text, index) => ({ text, state: stateOf(index, details.steps_done) }))}
                />
              </section>
            )}
            <Output
              key={reading.work}
              above={{ ...place, project: project.id, task }}
              panel={output}
              reading={reading}
              isRunning={details.is_running}
            />
          </>
        ),
      });
    }
    if (details.specification.length > 0) {
      tabs.push({
        key: "instructions",
        name: texts.task.instructions,
        content: <Markdown blocks={details.specification} />,
      });
    }
    return tabs;
  };
  return (
    <Sheet frame={frame} icon={item.icon} name={texts.details.title.web} actions={actions} top={top} isFilled={!!details} content={content}>
      {!details && !problem && canRead && <p class={COLORS.quiet}>{texts.details.reading.web}</p>}
      {details && (
        // Another task begins with its own tab, at the top, and its output at the end.
        <Tabs
          key={task}
          label={texts.details.label.web}
          name={`task ${project.id} ${task}`}
          tabs={tabsOf(details)}
          first={details.is_running ? "work" : "overview"}
        />
      )}
    </Sheet>
  );
}

const stateOf = (index: number, done: number) => (index < done ? "done" : index === done ? "now" : "open");

const DECIDE: Partial<Record<NonNullable<Need["about"]>["type"], string>> = {
  question: texts.buttons.answer,
  approach: texts.details.look_at_approach_button.web,
  review: texts.details.review_button.web,
  work: texts.details.try_again_or_cancel_button.web,
};

/** Where the user decides about it, one tap away. */
function Decide({ project, view, need, isHanded }: {
  project: ProjectId;
  view: ViewName | undefined;
  need: Need;
  /** The architect has it now. */
  isHanded: boolean;
}) {
  const to = sheetOf(project, need);
  const name = need.about && DECIDE[need.about.type];
  if (!to || !name) return <p class={COLORS.warning}>{texts.details.decide_in_tui.web}</p>;
  const [, KindIcon] = SIGNS[need.icon];
  return (
    <button class={`${keys.key} ${isHanded ? "" : styles.decide}`} type="button" onClick={() => goOver({ ...to, view })}>
      <KindIcon />{isHanded ? texts.architect.decides_button.web : name}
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
    <section class={headings.part}>
      <h2 class={headings.section}>{name}</h2>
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
                ? <button class={`${boxes.row} ${boxes.opens} ${styles.task}`} type="button" onClick={() => onShow(task)}>{content}</button>
                : <p class={`${boxes.row} ${styles.task}`}>{content}</p>}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function Text({ name, blocks, note }: { name: string; blocks: Block[]; note?: string | null }) {
  if (blocks.length === 0 && !note) return null;
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{name}</h2>
      {note && <p class={`can-select ${styles.note}`}>{note}</p>}
      <Markdown blocks={blocks} />
    </section>
  );
}

/** What the worker suggests for the documentation. */
export function Suggestions({ of }: { of: Suggested[] }) {
  if (of.length === 0) return null;
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{texts.details.suggestions}</h2>
      {of.map(({ title, details }, index) => (
        <div key={index} class={boxes.box}>
          <h3 class={`can-select ${headings.item}`}>{title}</h3>
          <Markdown blocks={details} />
        </div>
      ))}
    </section>
  );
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
        <section class={headings.part}>
          <h2 class={headings.section}>{images.length === 1 ? texts.task.image.web : texts.task.images}</h2>
          <ul>{images.map((name, index) => <li key={index} class="can-select">{name}</li>)}</ul>
        </section>
      )}
      {model && (
        <section class={headings.part}>
          <h2 class={headings.section}>{texts.details.model.web}</h2>
          <p class="can-select">{model}</p>
        </section>
      )}
      {children}
      {group?.text && <p class={`can-select ${COLORS.quiet}`}>{group.text}</p>}
    </>
  );
}

/** For a title that shows only its first lines. Returns whether some of it is missing. */
function useIsCut(text: string | undefined): [RefObject<HTMLHeadingElement | null>, boolean] {
  const title = useRef<HTMLHeadingElement>(null);
  const [isCut, setCut] = useState(false);
  useLayoutEffect(() => {
    const element = title.current;
    if (!element) return;
    // Letters can reach a little beyond their line, but not by half of one.
    const measure = () =>
      setCut(element.scrollHeight - element.clientHeight > parseFloat(getComputedStyle(element).lineHeight) / 2);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [text]);
  return [title, isCut];
}

type Read = {
  details?: TaskDetails;
  /** Why they could not be loaded. The last ones stay. */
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
