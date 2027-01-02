// The plan as a list: a card for each milestone, with its progress and a row for each task.

import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { Disc } from "./disc";
import { ElapsedTime } from "./elapsed";
import { decidingWords } from "./handed-over";
import { sheetOf } from "./history";
import { type Sign, SIGNS } from "./icons";
import { PageLink } from "./links";
import * as styles from "./map.module.css";
import { TaskLinks, TaskNumbers } from "./number";
import { afterOf } from "./shown";
import { COLORS, colorOf } from "./status";
import { holdPlace, keyOf, keyOfFinished, uncover, useChanges } from "./stops";
import type { Agent, Item, Need, Project, ProjectId, ProposalId, Section, Sketch, Steps, TaskId } from "./types";

type Props = {
  of: Project;
  /** Nothing until it is known. The same for the sections. */
  agents: Agent[] | undefined;
  /** What the architect decides now. */
  handed: Need[] | undefined;
  sections: Section[] | undefined;
  /** Otherwise nobody knows whether anything still runs, so nothing moves. */
  isCurrent: boolean;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
  /** Scrolls to a task that is not finished. */
  onShow: (task: TaskId) => void;
};

const NEW = texts.plan.proposed.web;

export function PlanMap({ of, agents: known, handed = [], sections, isCurrent, isOld, onShow }: Props) {
  const project = of.id;
  const agents = known ?? [];
  // The others are at their tasks, or in the conversation with the planner.
  const proposals = handed.filter(({ about, tasks }) =>
    about?.type === "proposal" || (about?.type === "question" && about.work !== null && tasks.length === 0));
  const map = useRef<HTMLDivElement>(null);
  useChanges(map, sections, isCurrent);
  const stops = new Set(sections?.flatMap(({ open }) => open.map(({ task }) => task)));
  const others = agents.filter(({ task }) => task === null || !stops.has(task));
  const link = (proposal: ProposalId) => ({ project, proposal });
  return (
    <div ref={map} class={isOld ? styles.old : ""}>
      {known?.length === 0 && <p class={`${styles.above} ${styles.nothing}`}>{texts.idle.nothing_runs}</p>}
      {others.length > 0 && (
        <ul class={styles.above}>
          {others.map((agent) => (
            <li key={agent.work ?? agent.name} class={styles.agent}>
              <Disc icon={agent.icon} />
              <p>
                <TaskNumbers tasks={agent.tasks} /><b>{agent.name}</b>{" "}
                <span class={colorOf(agent.icon)}>{agent.does}<ElapsedTime time={agent.time} after={afterOf(agent)} /></span>
              </p>
            </li>
          ))}
        </ul>
      )}
      {proposals.length > 0 && (
        <ul class={styles.above}>
          {proposals.map((need) => (
            <li key={`${need.about?.type} ${need.about?.id}`} class={styles.handed}>
              <PageLink class={styles.agent} to={sheetOf(project, need)!}>
                <Disc icon={need.icon} />
                <p>
                  <b>{need.title}</b>{" "}
                  <span class={styles.architect}>
                    {decidingWords(of)}
                    <ElapsedTime time={need.since === null ? null : { type: "since", at: need.since }} after=", " />
                  </span>
                </p>
              </PageLink>
            </li>
          ))}
        </ul>
      )}
      {sections?.length === 0 && <p class={`${styles.above} ${styles.nothing}`}>{texts.plan.empty.web}</p>}
      {sections?.map((section) => {
        const { key, title, open, finished, sketches, proposal } = section;
        const count = finished.length + open.length;
        const sketched = (place: TaskId | null) =>
          sketches.filter(({ after }) => after === place).map((sketch) => (
            <SketchRow key={`${sketch.proposal} ${sketch.task}`} sketch={sketch} to={link(sketch.proposal)} />
          ));
        return (
          <section key={key} class={`${styles.section} ${proposal === null ? "" : styles.sketched}`}>
            {proposal === null
              ? (
                <div class={styles.heading} data-heading>
                  <div class={styles.head}>
                    <h2 class={styles.milestone}>{title}</h2>
                    {(count > 0 || sketches.length === 0) && (
                      <Progress done={finished.length} count={count} />
                    )}
                  </div>
                </div>
              )
              : (
                <h2 class={styles.heading} data-heading>
                  <PageLink class={styles.head} to={link(proposal)}>
                    <span class={styles.milestone}>{title}</span> <span class={styles.note}>{NEW}</span>
                  </PageLink>
                </h2>
              )}
            {count + sketches.length > 0 && (
              <div class={styles.rows}>
                {finished.length > 0 && (
                  <Finished project={project} section={section} onClose={() => holdPlace(map.current!)} />
                )}
                <ul>
                  {sketched(null)}
                  {open.map((item) => [
                    <Row
                      key={keyOf(item)}
                      project={project}
                      item={item}
                      agent={agents.find(({ work, task }) => work !== null && work === item.work && task !== null)}
                      isCurrent={isCurrent}
                      canShow={(task) => stops.has(task)}
                      onShow={onShow}
                    />,
                    ...sketched(item.task),
                  ])}
                </ul>
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}

function Progress({ done, count }: { done: number; count: number }) {
  return (
    <div class={`${styles.note} ${styles.progress}`}>
      {done} of {count} done
      <div class={styles.bar} aria-hidden="true">
        <div style={{ width: `${count > 0 ? (done / count) * 100 : 0}%` }} />
      </div>
    </div>
  );
}

/** The sign of a state, which `stops.ts` marks and moves. */
function RowDisc({ icon, isSmall }: { icon: Sign; isSmall?: boolean }) {
  return <span class={styles.disc} data-disc><Disc icon={icon} isSmall={isSmall} /></span>;
}

type TitleProps = {
  task: TaskId | null;
  title: string;
  /** Its details open with a tap anywhere on the row. */
  project?: ProjectId;
};

function Title({ task, title, project }: TitleProps) {
  const content = <span class={styles.lines}>{task !== null && <TaskNumbers tasks={[task]} />}{title}</span>;
  return (
    <p class={styles.title}>
      {project !== undefined && task !== null
        ? <PageLink class={styles.whole} to={{ project, task }}>{content}</PageLink>
        : content}
    </p>
  );
}

type RowProps = {
  project: ProjectId;
  item: Item;
  /** Who works on it now. For a group, this is shown at the first of its tasks. */
  agent: Agent | undefined;
  isCurrent: boolean;
  canShow: (task: TaskId) => boolean;
  onShow: (task: TaskId) => void;
};

function Row({ project, item, agent, isCurrent, canShow, onShow }: RowProps) {
  const { icon, task, title, words, time } = item;
  const row = useRef<HTMLLIElement>(null);
  const [look] = SIGNS[icon];
  const isWorking = isCurrent && look === "working";
  const isMoving = useIsVisible(row, isWorking) && isWorking;
  const isFirst = agent?.task === task;
  // The same states as in the column "Needs you" of the board.
  const needsUser = look === "you" || icon === "failed";
  const looks = [look === "hold" && styles.hold, needsUser && styles.you, isMoving && styles.moving];
  const links = (tasks: TaskId[]) => <TaskLinks {...{ tasks, canShow, onShow }} />;
  return (
    <li
      ref={row}
      class={[styles.row, ...looks].filter(Boolean).join(" ")}
      data-stop={keyOf(item)}
    >
      <div class={styles.body}>
        <RowDisc icon={icon} />
        <Title task={task} title={title} project={project} />
        {agent && isFirst
          ? (
            <>
              <p class={`${styles.state} ${colorOf(agent.icon)}`}>
                <span class={styles.now}>{texts.status.now}</span> {agent.does}<ElapsedTime time={agent.time} after={afterOf(agent)} />
              </p>
              {agent.steps && <StepBar steps={agent.steps} />}
            </>
          )
          : (
            <p class={`${styles.state} ${colorOf(icon)}`}>
              {words.map((part) => (part.type === "text" ? part.text : links(part.tasks)))}
              {agent && agent.task !== null && <>, together with {links([agent.task])}</>}
              <ElapsedTime time={time} after=" " />
            </p>
          )}
      </div>
    </li>
  );
}

/** The text next to it says the same. */
function StepBar({ steps: { number, count } }: { steps: Steps }) {
  const lookOf = (step: number) => {
    if (step < number) return styles.full;
    return step === number ? styles.at : "";
  };
  return (
    <div class={styles.steps} aria-hidden="true">
      {Array.from({ length: count }, (_, index) => <i key={index} class={lookOf(index + 1)} />)}
    </div>
  );
}

type FinishedProps = {
  project: ProjectId;
  section: Section;
  /** Just before it closes. */
  onClose: () => void;
};

/** Nothing here sets `open`, so what the user has opened stays open. */
function Finished({ project, section, onClose }: FinishedProps) {
  const { finished } = section;
  const summary = useRef<HTMLElement>(null);
  const details = useRef<HTMLDetailsElement>(null);
  return (
    <div class={styles.row}>
      {/* With the keyboard, it can be closed while only its tasks are in view. */}
      <details ref={details} onToggle={() => uncover(summary.current!)}>
        <summary
          ref={summary}
          class={`${styles.body} ${styles.summary}`}
          data-stop={keyOfFinished(section)}
          onClick={() => details.current!.open && onClose()}
        >
          <RowDisc icon="done" />
          {finished.length} finished
        </summary>
        <ul>
          {finished.map((item) => (
            <li key={keyOf(item)} class={`${styles.row} ${styles.body} ${styles.small}`}>
              <RowDisc icon={item.icon} isSmall />
              <Title task={item.task} title={item.title} project={project} />
              <ElapsedTime time={item.time} />
            </li>
          ))}
        </ul>
      </details>
    </div>
  );
}

/** A task that does not exist yet. */
function SketchRow({ sketch, to }: { sketch: Sketch; to: { project: ProjectId; proposal: ProposalId } }) {
  return (
    <li class={`${styles.row} ${styles.sketch}`}>
      <PageLink class={styles.body} to={to}>
        <RowDisc icon="added" />
        <Title task={sketch.task} title={sketch.title} />
        <p class={`${styles.state} ${COLORS.warning}`}>{NEW}</p>
      </PageLink>
    </li>
  );
}

/** Whether the user can see it. Only watches it if `isWanted`. */
function useIsVisible(element: { current: Element | null }, isWanted: boolean): boolean {
  const [isVisible, setVisible] = useState(false);
  useEffect(() => {
    if (!isWanted) return;
    const observer = new IntersectionObserver((entries) => setVisible(entries.at(-1)!.isIntersecting));
    observer.observe(element.current!);
    return () => {
      observer.disconnect();
      setVisible(false);
    };
  }, [isWanted]);
  return isVisible;
}
