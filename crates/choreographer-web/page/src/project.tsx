import { useEffect, useRef } from "preact/hooks";
import { ApproachSheet } from "./approach";
import { BoardPage } from "./board";
import { useCovered } from "./covered";
import { useDecided } from "./decided";
import { TaskSheet } from "./details";
import { GraphPage } from "./graph";
import { useKeptScroll } from "./kept";
import { type Heard, useLive } from "./live";
import { PlanMap } from "./map";
import { Notice } from "./notice";
import { type Count, Place } from "./places";
import * as styles from "./project.module.css";
import { PlanSheet } from "./plan";
import { PlannerPage } from "./planner";
import { QuestionSheet } from "./question";
import { ReviewSheet } from "./review";
import { addressOf, type Route, type ViewName } from "./route";
import { RunButton } from "./run-button";
import { TasksShape } from "./shapes";
import { useSheet } from "./sheet";
import * as states from "./states.module.css";
import { COLORS, isEmpty, nameOf, STATES, stateOf, status } from "./status";
import { showStop, showTask } from "./stops";
import { Tray } from "./tray";
import type { Project, ProjectId, TaskId } from "./types";
import { ImageViewer } from "./viewer";
import { ViewLinks } from "./views";

type Props = {
  id: ProjectId;
  /** Whether the list is not the current place. */
  isOpen: boolean;
  /** Whether the user has arrived. Otherwise it shows what was known last. */
  isShown: boolean;
  route: Route;
  /** How many decisions wait. Nothing if nobody knows it. */
  onCount: (count: Count | undefined) => void;
  /** Whether the planner works now, as far as anybody knows. */
  onPlanning: (isPlanning: boolean) => void;
  onNotPaired: () => void;
};

/**
 * One project, and the sheet above it if the address names one: both share the live connection. The
 * server opens the project once the user has arrived, and keeps it open when this page is gone.
 */
export function ProjectPage({ id, isOpen, isShown, route, onCount, onPlanning, onNotPaired }: Props) {
  const [connection, heard, conversation] = useLive(id, isShown, onNotPaired);
  const { project, overview } = heard;
  const now = status(connection, heard);
  const isCurrent = now[0] === "good";
  // The server does not open a stopped project, so nobody knows what is in it.
  const isRunning = project?.state !== "stopped";
  const [cards, decide] = useDecided(overview?.needs ?? []);
  const count = isRunning && overview ? cards.filter(({ result }) => !result).length : undefined;
  useEffect(() => onCount(count === undefined ? undefined : { number: count, isCurrent }), [count, isCurrent]);
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  const map = useRef<HTMLDivElement>(null);
  const low = useRef<HTMLDivElement>(null);
  useCovered({ page, list: map, title, low });
  useKeptScroll(map, `plan ${id}`);
  const isPlanning = isCurrent && !!project?.planning;
  useEffect(() => onPlanning(isPlanning), [isPlanning]);
  const { isPlanner, view } = route;
  const [sheet, frame] = useSheet(route, { project: id, isPlanner, view }, now);
  const viewOf = (name: ViewName) => {
    const isOpen = view === name;
    return { isOpen, isReplaced: !!view && !isOpen, project: project!, heard, isCurrent, status: now };
  };
  return (
    <>
      <Place isCurrent={isOpen && !isPlanner}>
        <main ref={page} class={styles.page}>
          <header ref={title} class={styles.title}>
            <h1>{project ? nameOf(project) : "Project"}</h1>
            {project && now[0] !== "quiet"
              ? <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
              : <p class={`${styles.state} ${COLORS.quiet}`}>{now[1]}</p>}
            {project && <RunButton project={project} isCurrent={isCurrent} />}
            <div class={styles.notice}><Notice status={now} /></div>
          </header>
          <div ref={map} class={`${styles.tasks} ${isCurrent ? "" : states.old}`}>
            {project && (
              <Content
                project={project}
                heard={heard}
                isCurrent={isCurrent}
                onShow={(task) => map.current && showTask(map.current, task)}
              />
            )}
            {isRunning && isEmpty(heard) && <TasksShape />}
          </div>
          {isRunning && <ViewLinks project={id} sections={heard.sections} />}
          <div ref={low} class={styles.low}>
            <Tray
              project={id}
              cards={isRunning && overview ? cards : undefined}
              isEmpty={isRunning && isEmpty(heard)}
              isCurrent={isCurrent}
              onSwipe={({ about }) => about && map.current && showStop(map.current, about)}
            />
          </div>
        </main>
      </Place>
      <Place isCurrent={isOpen && !!isPlanner}>
        <PlannerPage {...{ id, project, conversation }} questions={heard.questions} status={now} />
      </Place>
      {project && sheet?.image !== undefined && (
        <ImageViewer key={sheet.image} {...{ frame, isCurrent, conversation }} project={id} image={sheet.image} />
      )}
      {project && <GraphPage {...viewOf("graph")} />}
      {project && <BoardPage {...viewOf("board")} />}
      {project && sheet?.question && (
        <QuestionSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          place={sheet.question}
          questions={heard.questions}
        />
      )}
      {project && sheet?.proposal !== undefined && (
        <PlanSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          id={sheet.proposal}
          proposals={heard.proposals}
        />
      )}
      {project && sheet?.approach && (
        <ApproachSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          place={sheet.approach}
          approaches={heard.approaches}
        />
      )}
      {project && sheet?.task !== undefined && (
        // The same for all tasks, because one leads to another.
        <TaskSheet
          key="task"
          {...{ frame, project, view, isCurrent, cards }}
          task={sheet.task}
          sections={heard.sections}
          overview={overview}
        />
      )}
      {project && sheet?.review !== undefined && (
        <ReviewSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          work={sheet.review}
          reviews={heard.reviews}
          sections={heard.sections}
        />
      )}
    </>
  );
}

type ContentProps = {
  project: Project;
  heard: Heard;
  isCurrent: boolean;
  onShow: (task: TaskId) => void;
};

function Content({ project, heard, isCurrent, onShow }: ContentProps) {
  const { overview, sections } = heard;
  if (project.state === "stopped") {
    return (
      <div class={styles.stopped}>
        <p>This project is stopped. Start it to see its tasks.</p>
        {/* Otherwise it is in NEEDS YOU. */}
        {project.problem && <p class={`can-select ${COLORS.bad}`}>{project.problem}</p>}
      </div>
    );
  }
  const { agents } = overview ?? {};
  return <PlanMap project={project.id} {...{ agents, sections, isCurrent, onShow }} />;
}
