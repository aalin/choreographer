import { useEffect, useMemo, useRef } from "preact/hooks";
import { ApproachSheet } from "./approach";
import { BoardPage } from "./board";
import { useCovered } from "./covered";
import { useDecided } from "./decided";
import { TaskSheet } from "./details";
import { FailedSheet } from "./failed";
import { FilesPage, type FilesPlace } from "./files";
import { GraphPage } from "./graph";
import { useKeptScroll } from "./kept";
import { LimitsButton, UsageSheet } from "./limits";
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
import { tidy } from "./tidy";
import { Tray } from "./tray";
import type { Project, ProjectId, TaskId } from "./types";
import { Graphs } from "./usage";
import { FileViewer, ImageViewer, SeenViewer, UnsentViewer } from "./viewer";
import { ViewSwitch } from "./views";

type Props = {
  id: ProjectId;
  /** Whether the list is not the current place. */
  isOpen: boolean;
  /** Whether the user has arrived. Otherwise it shows what was known last. */
  isShown: boolean;
  route: Route;
  /** What is open in the files, also while the user is elsewhere. */
  files: FilesPlace;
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
export function ProjectPage({ id, isOpen, isShown, route, files, onCount, onPlanning, onNotPaired }: Props) {
  const [connection, heard, conversation] = useLive(id, isShown, onNotPaired);
  const { project, overview } = heard;
  const now = status(connection, heard);
  const isCurrent = now[0] === "good";
  // The server does not open a stopped project, so nobody knows what is in it.
  const isRunning = project?.state !== "stopped";
  const [cards, decide] = useDecided(overview?.needs ?? []);
  const count = isRunning && overview ? cards.filter(({ result }) => !result).length : undefined;
  useEffect(() => onCount(count === undefined ? undefined : { number: count, isCurrent }), [count, isCurrent]);
  const newest = isCurrent && isRunning ? overview?.needs : undefined;
  useEffect(() => {
    tidy.show(id, newest);
    return () => tidy.show(id, undefined);
  }, [newest]);
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  const map = useRef<HTMLDivElement>(null);
  const low = useRef<HTMLDivElement>(null);
  useCovered({ page, list: map, title, low });
  useKeptScroll(map, `plan ${id}`);
  const isPlanning = isCurrent && !!project?.planning;
  useEffect(() => onPlanning(isPlanning), [isPlanning]);
  const { isPlanner, isFiles, folder, file, view } = route;
  /** What is below a sheet. */
  const place: Route = { project: id, isPlanner, isFiles, folder, file, view };
  /** Without the image of an agent, which can be above a sheet. */
  const below = useMemo((): Route => ({ ...route, seen: undefined }), [route]);
  const [sheet, frame] = useSheet(below, place, now);
  const [above, imageFrame] = useSheet(route, below, now);
  const isPlan = isOpen && !isPlanner && !isFiles;
  const limits = isRunning ? heard.limits : undefined;
  const hasTasks = heard.sections?.some(({ open, finished }) => [...open, ...finished].some(({ task }) => task !== null));
  // Nobody gets stuck in another view, and nothing jumps while it is not known.
  const hasSwitch = !!view || (isRunning && hasTasks !== false);
  const viewOf = (name: ViewName) => ({
    isOpen: view === name,
    isReplaced: !!view && view !== name,
    hasKeys: isPlan && view === name && !frame.isOpen,
    isActive: isPlan && view === name,
    project: id,
    isStopped: !isRunning,
    heard,
    isCurrent,
  });
  return (
    <>
      <Place isCurrent={isPlan}>
        <main ref={page} class={styles.page}>
          <header ref={title} class={`${styles.title} ${styles.withViews}`}>
            <h1>{project ? nameOf(project) : "Project"}</h1>
            <div class={styles.limits}>
              <LimitsButton windows={limits} place={{ project: id, view }} isCurrent={isCurrent} />
            </div>
            {project && now[0] !== "quiet"
              ? <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
              : <p class={`${styles.state} ${COLORS.quiet}`}>{now[1]}</p>}
            {project && <RunButton project={project} isCurrent={isCurrent} />}
            {hasSwitch && <div class={styles.views}><ViewSwitch project={id} view={view} /></div>}
            <div class={styles.notice}><Notice status={now} /></div>
          </header>
          <div class={styles.list} inert={!!view} data-view>
            <div class={styles.behind} />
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
            <div ref={low} class={styles.low}>
              <Tray
                project={id}
                cards={isRunning && overview ? cards : undefined}
                isEmpty={isRunning && isEmpty(heard)}
                isCurrent={isCurrent}
                onSwipe={({ about }) => about && map.current && showStop(map.current, about)}
              />
            </div>
          </div>
          <GraphPage {...viewOf("graph")} />
          <BoardPage {...viewOf("board")} />
        </main>
      </Place>
      <Place isCurrent={isOpen && !!isPlanner}>
        <PlannerPage
          {...{ id, project, conversation, limits }}
          isActive={isOpen && !!isPlanner}
          questions={heard.questions}
          status={now}
        />
      </Place>
      <Place isCurrent={isOpen && !!isFiles}>
        <FilesPage
          {...{ id, project, limits, view }}
          place={files}
          isActive={isOpen && !!isFiles}
          status={now}
          sections={heard.sections}
        />
      </Place>
      {project && sheet?.image !== undefined && (
        <ImageViewer key={sheet.image} {...{ frame, isCurrent, conversation }} project={id} image={sheet.image} />
      )}
      {project && isRunning && sheet?.picture !== undefined && (
        <FileViewer key={sheet.picture} {...{ frame, isCurrent }} project={id} path={sheet.picture} />
      )}
      {/* It is on this device, so nothing has to be known about the project. */}
      {sheet?.unsent !== undefined && (
        <UnsentViewer key={sheet.unsent} frame={frame} project={id} image={sheet.unsent} />
      )}
      {project && sheet?.usage && (
        <UsageSheet key="usage" {...{ frame, isCurrent }} windows={limits} isStopped={!isRunning}>
          <Graphs {...{ project, isCurrent, place }} sections={heard.sections} />
        </UsageSheet>
      )}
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
      {project && sheet?.failure !== undefined && (
        <FailedSheet
          key={addressOf(sheet)}
          {...{ frame, project, view, isCurrent, decide }}
          work={sheet.failure}
          failures={heard.failures}
          sections={heard.sections}
        />
      )}
      {/* The last one, so that it is above a sheet that opens at the same time. */}
      {project && above?.seen !== undefined && (
        <SeenViewer
          key={`seen ${above.seen}`}
          {...{ isCurrent, conversation }}
          frame={imageFrame}
          project={id}
          file={above.seen}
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
