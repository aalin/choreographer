// The plan as a line with stops: milestones are plates, and tasks are stops with their state.

import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { Disc } from "./disc";
import { ElapsedTime } from "./elapsed";
import { type Look, SIGNS } from "./icons";
import { PageLink } from "./links";
import * as styles from "./map.module.css";
import { TaskLinks, TaskNumbers } from "./number";
import { afterOf } from "./shown";
import { COLORS, colorOf } from "./status";
import { holdPlace, keyOf, keyOfFinished, uncover, useChanges } from "./stops";
import type { Agent, Item, ProjectId, ProposalId, Section, Sketch, Steps, TaskId } from "./types";

type Props = {
  project: ProjectId;
  /** Nothing until it is known. The same for the sections. */
  agents: Agent[] | undefined;
  sections: Section[] | undefined;
  /** Otherwise nobody knows whether anything still runs, so nothing moves. */
  isCurrent: boolean;
  /** Scrolls to a task that is not finished. */
  onShow: (task: TaskId) => void;
};

const NEW = "New in a plan";

export function PlanMap({ project, agents: known, sections, isCurrent, onShow }: Props) {
  const agents = known ?? [];
  const map = useRef<HTMLDivElement>(null);
  useChanges(map, sections, isCurrent);
  const stops = new Set(sections?.flatMap(({ open }) => open.map(({ task }) => task)));
  const others = agents.filter(({ task }) => task === null || !stops.has(task));
  const link = (proposal: ProposalId) => ({ project, proposal });
  return (
    <div ref={map}>
      {known?.length === 0 && <p class={`${styles.agent} ${COLORS.quiet}`}>Nothing runs.</p>}
      {others.length > 0 && (
        <ul>
          {others.map((agent) => (
            <li key={agent.work ?? agent.name} class={styles.agent}>
              <Disc icon={agent.icon} isSmall />
              <p>
                <TaskNumbers tasks={agent.tasks} /><b>{agent.name}</b>{" "}
                <span class={colorOf(agent.icon)}>{agent.does}<ElapsedTime time={agent.time} after={afterOf(agent)} /></span>
              </p>
            </li>
          ))}
        </ul>
      )}
      {sections?.length === 0 && <p class={`${styles.none} ${COLORS.quiet}`}>There are no tasks yet.</p>}
      {sections?.map((section) => {
        const { key, title, open, finished, sketches, proposal } = section;
        const count = finished.length + open.length;
        const sketched = (place: TaskId | null) =>
          sketches.filter(({ after }) => after === place).map((sketch) => (
            <SketchStop key={`${sketch.proposal} ${sketch.task}`} sketch={sketch} to={link(sketch.proposal)} />
          ));
        return (
          <section key={key} class={styles.section}>
            {proposal === null
              ? (
                <div class={styles.heading} data-heading>
                  <div class={styles.plate}>
                    <h2 class={styles.milestone}>{title}</h2>
                    {(count > 0 || sketches.length === 0) && (
                      <span class={styles.note}>{finished.length} of {count} done</span>
                    )}
                  </div>
                </div>
              )
              : (
                <h2 class={styles.heading} data-heading data-proposal={proposal}>
                  <PageLink class={`${styles.plate} ${styles.sketchedPlate}`} to={link(proposal)}>
                    <span class={styles.milestone}>{title}</span> <span class={styles.note}>{NEW}</span>
                  </PageLink>
                </h2>
              )}
            {finished.length > 0 && (
              <Finished project={project} section={section} onClose={() => holdPlace(map.current!)} />
            )}
            <ul>
              {sketched(null)}
              {open.map((item) => [
                <Stop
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
          </section>
        );
      })}
    </div>
  );
}

const TRACKS: Record<Look, string> = {
  good: styles.good,
  bad: styles.bad,
  working: styles.working,
  you: styles.you,
  rest: styles.rest,
  hold: styles.rest,
};

/** The part of the line behind a stop. */
function Track({ look, isMoving }: { look: Look; isMoving?: boolean }) {
  return <span class={`${styles.track} ${TRACKS[look]} ${isMoving ? styles.moving : ""}`} aria-hidden="true" />;
}

function StopDisc({ children }: { children: ComponentChildren }) {
  return <span class={styles.disc} data-disc>{children}</span>;
}

type TitleProps = {
  task: TaskId | null;
  title: string;
  /** Its details open with a tap anywhere on the stop. */
  project?: ProjectId;
};

function Title({ task, title, project }: TitleProps) {
  const content = <>{task !== null && <TaskNumbers tasks={[task]} />}{title}</>;
  return (
    <p class={styles.title}>
      {project !== undefined && task !== null
        ? <PageLink class={styles.whole} to={{ project, task }}>{content}</PageLink>
        : content}
    </p>
  );
}

type StopProps = {
  project: ProjectId;
  item: Item;
  /** Who works on it now. For a group, this is shown at the first of its tasks. */
  agent: Agent | undefined;
  isCurrent: boolean;
  canShow: (task: TaskId) => boolean;
  onShow: (task: TaskId) => void;
};

function Stop({ project, item, agent, isCurrent, canShow, onShow }: StopProps) {
  const { icon, work, task, title, words, time } = item;
  const stop = useRef<HTMLLIElement>(null);
  const [look] = SIGNS[icon];
  const isWorking = isCurrent && look === "working";
  const isMoving = useIsVisible(stop, isWorking) && isWorking;
  const isFirst = agent?.task === task;
  const links = (tasks: TaskId[]) => <TaskLinks {...{ tasks, canShow, onShow }} />;
  return (
    <li
      ref={stop}
      class={`${styles.stop} ${look === "hold" ? styles.hold : ""}`}
      data-stop={keyOf(item)}
      data-work={work ?? undefined}
    >
      <Track look={look} isMoving={isMoving} />
      <div class={styles.body}>
        <StopDisc><Disc icon={icon} /></StopDisc>
        <Title task={task} title={title} project={project} />
        {agent && isFirst
          ? (
            <>
              <p class={`${styles.state} ${colorOf(agent.icon)}`}>
                <span class={styles.now}>NOW</span> {agent.does}<ElapsedTime time={agent.time} after={afterOf(agent)} />
              </p>
              {agent.steps && <StepBar steps={agent.steps} isMoving={isMoving} />}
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
function StepBar({ steps: { number, count }, isMoving }: { steps: Steps; isMoving: boolean }) {
  const lookOf = (step: number) => {
    if (step < number) return styles.full;
    return step === number ? `${styles.at} ${isMoving ? styles.moving : ""}` : "";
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
    <div class={styles.stop}>
      <Track look="good" />
      {/* With the keyboard, it can be closed while only its tasks are in view. */}
      <details ref={details} onToggle={() => uncover(summary.current!)}>
        <summary
          ref={summary}
          class={`${styles.body} ${styles.summary}`}
          data-stop={keyOfFinished(section)}
          onClick={() => details.current!.open && onClose()}
        >
          <StopDisc><Disc icon="done" /></StopDisc>
          {finished.length} finished
        </summary>
        <ul>
          {finished.map((item) => (
            <li key={keyOf(item)} class={`${styles.body} ${styles.small}`} data-work={item.work ?? undefined}>
              <StopDisc><Disc icon={item.icon} isSmall /></StopDisc>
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
function SketchStop({ sketch, to }: { sketch: Sketch; to: { project: ProjectId; proposal: ProposalId } }) {
  return (
    <li class={`${styles.stop} ${styles.sketch}`} data-proposal={sketch.proposal}>
      <span class={styles.track} aria-hidden="true" />
      <PageLink class={styles.body} to={to}>
        <StopDisc><Disc icon="added" /></StopDisc>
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
