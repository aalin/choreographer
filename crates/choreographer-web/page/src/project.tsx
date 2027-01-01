import { useEffect, useMemo, useRef } from "preact/hooks";
import { ApproachSheet } from "./approach";
import { Bar } from "./bar";
import * as bars from "./bar.module.css";
import { BoardPage } from "./board";
import { useCovered } from "./covered";
import { useDecided } from "./decided";
import { TaskSheet } from "./details";
import { FailedSheet } from "./failed";
import { FilesPage } from "./files";
import { FreshSheet } from "./fresh";
import { GraphPage } from "./graph";
import { waitingIdeas } from "./answers";
import { IdeaSheet } from "./idea-sheet";
import { IdeasPage, useSeenIdeas } from "./ideas";
import { useKeptScroll } from "./kept";
import { LimitsButton, UsageSheet } from "./limits";
import { type Heard, useIdeaTalk, useLive } from "./live";
import { PlanMap } from "./map";
import { outboxAt } from "./outbox";
import { type Count, Place } from "./places";
import { Paths } from "./path-link";
import * as styles from "./project.module.css";
import { PlanSheet } from "./plan";
import { PlannerPage } from "./planner";
import { QuestionSheet } from "./question";
import { useFileList } from "./reading-files";
import { ReviewSheet } from "./review";
import { addressOf, type FilesPlace, filesPlaceOf, type IdeaPlace, reviewAbove, type Route, type ViewName } from "./route";
import { useSeenDraft } from "./seen-draft";
import { AllDecisions, DecisionsSheet, NewDecisions } from "./settled";
import { TasksShape } from "./shapes";
import { type Frame, useSheet } from "./sheet";
import * as states from "./states.module.css";
import { COLORS, isEmpty, nameOf, STATES, stateOf, status } from "./status";
import { showStop, showTask } from "./stops";
import { tidy } from "./tidy";
import { Tray } from "./tray";
import type { AssignmentId, Project, ProjectId, TaskId } from "./types";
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
  /** The idea that is open, the same way. */
  idea: IdeaPlace | undefined;
  /** How many decisions wait. Nothing if nobody knows it. */
  onCount: (count: Count | undefined) => void;
  /** The same for ideas. */
  onIdeaCount: (count: Count | undefined) => void;
  /** Whether the planner works now, as far as anybody knows. */
  onPlanning: (isPlanning: boolean) => void;
  onNotPaired: () => void;
};

/**
 * One project, and the sheet above it if the address names one: both share the live connection. The
 * server opens the project once the user has arrived, and keeps it open when this page is gone.
 */
export function ProjectPage(props: Props) {
  const { id, isOpen, isShown, route, files, idea, onCount, onIdeaCount, onPlanning, onNotPaired } = props;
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
  const { isPlanner, isIdeas, isFiles, view } = route;
  const { ideas } = heard;
  const isIdea = isShown && isOpen && !!isIdeas && isCurrent && !!ideas?.some((one) => one.id === idea);
  const openIdea = typeof idea === "number" ? idea : undefined;
  const talk = useIdeaTalk(id, openIdea, isIdea);
  const [seenDraft, compareFromNow] = useSeenDraft(id, openIdea, talk.drafted);
  const seenIdeas = useSeenIdeas(id, ideas, isIdea ? openIdea : undefined);
  const ideaCount = ideas && waitingIdeas(ideas, seenIdeas);
  useEffect(
    () => onIdeaCount(ideaCount === undefined ? undefined : { number: ideaCount, isCurrent }),
    [ideaCount, isCurrent],
  );
  /** The one whose images a viewer shows. */
  const imagesOf = isIdeas ? talk.conversation : conversation;
  /** What is below a sheet. */
  const place: Route = { project: id, isPlanner, isIdeas, idea: route.idea, isFiles, ...filesPlaceOf(route), view };
  /** Without the image of an agent, which can be above a sheet. */
  const below = useMemo((): Route => ({ ...route, seen: undefined }), [route]);
  const [sheet, frame] = useSheet(below, place, now);
  const [above, imageFrame] = useSheet(route, below, now);
  // While the user reads a file that a review has led to, the review stays as it is, but closed.
  const review = useRef<AssignmentId>(undefined);
  if (sheet?.review !== undefined) review.current = sheet.review;
  else if (reviewAbove() !== review.current) review.current = undefined;
  const reviewFrame: Frame = sheet?.review !== undefined
    ? frame
    : { isOpen: false, onLeave: () => {}, onGone: () => {}, status: now };
  const readsPaths = isPlanner || route.idea !== undefined || isFiles || review.current !== undefined;
  const [list, listAgain] = useFileList(id, heard.sections, isOpen && isCurrent && isRunning && !!readsPaths);
  const known = list.files?.known;
  const inMessages = useMemo(() => ({ project: id, known }), [id, known]);
  const inReview = useMemo(() => ({ project: id, known, isFromReview: true as const }), [id, known]);
  const isPlan = isOpen && !isPlanner && !isIdeas && !isFiles;
  const limits = isRunning ? heard.limits : undefined;
  const hasTasks = heard.sections?.some(({ open, finished }) => [...open, ...finished].some(({ task }) => task !== null));
  // Nobody gets stuck in another view, and nothing jumps while it is not known.
  const hasSwitch = !!view || (isRunning && hasTasks !== false);
  const decisions = isRunning ? heard.decisions : undefined;
  const hasNew = !!decisions && decisions.unread > 0;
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
          <Bar
            bar={title}
            title={project ? nameOf(project) : "Project"}
            state={project ? stateOf(project) : now[1]}
            stateColor={COLORS[project ? STATES[project.state][0] : "quiet"]}
            status={now}
            runs={project}
            limits={<LimitsButton windows={limits} place={{ project: id, view }} isCurrent={isCurrent} />}
            behind="own"
          >
            {(hasSwitch || hasNew) && (
              <>
                {hasSwitch && <ViewSwitch project={id} view={view} />}
                {hasNew && <NewDecisions place={{ project: id, view }} unread={decisions.unread} />}
              </>
            )}
          </Bar>
          <div class={styles.list} inert={!!view} data-view>
            <div class={`${bars.ground} ${bars.rising} ${styles.behind}`} />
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
              {decisions?.has_any && !hasNew && <AllDecisions place={{ project: id }} />}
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
        <Paths.Provider value={inMessages}>
          <PlannerPage
            {...{ id, project, conversation, limits }}
            isActive={isOpen && !!isPlanner}
            questions={heard.questions}
            architect={heard.architect}
            status={now}
          />
        </Paths.Provider>
      </Place>
      <Place isCurrent={isOpen && !!isIdeas}>
        <Paths.Provider value={inMessages}>
          <IdeasPage
            {...{ id, idea, heard, talk, view }}
            seen={seenIdeas}
            onTell={compareFromNow}
            isActive={isOpen && !!isIdeas}
            isCovered={!!sheet || !!above}
            status={now}
          />
        </Paths.Provider>
      </Place>
      <Place isCurrent={isOpen && !!isFiles}>
        <FilesPage
          {...{ id, project, limits, view, list }}
          place={files}
          isActive={isOpen && !!isFiles}
          status={now}
          onListAgain={listAgain}
        />
      </Place>
      {project && sheet?.image !== undefined && (
        <ImageViewer key={sheet.image} {...{ frame, isCurrent }} conversation={imagesOf} project={id} image={sheet.image} />
      )}
      {project && isRunning && sheet?.picture !== undefined && (
        <FileViewer key={sheet.picture} {...{ frame, isCurrent }} project={id} path={sheet.picture} />
      )}
      {/* It is on this device, so nothing has to be known about the project. */}
      {sheet?.unsent !== undefined && (
        <UnsentViewer key={sheet.unsent} frame={frame} outbox={outboxAt(id, route)} image={sheet.unsent} />
      )}
      {project && sheet?.usage && (
        <UsageSheet key="usage" {...{ frame, isCurrent }} windows={limits} isStopped={!isRunning}>
          <Graphs {...{ project, isCurrent, place }} sections={heard.sections} />
        </UsageSheet>
      )}
      {project && sheet?.decisions && (
        <DecisionsSheet
          key="decisions"
          {...{ frame, place, isCurrent, decisions }}
          project={id}
          isStopped={!isRunning}
          sections={heard.sections}
        />
      )}
      {project && sheet?.fresh && <FreshSheet key="fresh" {...{ frame, project, isCurrent, decide, conversation }} />}
      {project && typeof sheet?.idea === "number" && sheet.part && (
        <IdeaSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide, talk }}
          place={{ project: id, isIdeas: true, idea: sheet.idea, view }}
          part={sheet.part}
          idea={ideas?.find((one) => one.id === sheet.idea)}
          seen={seenDraft}
          onTold={compareFromNow}
        />
      )}
      {project && typeof sheet?.idea === "number" && sheet.question && (
        <QuestionSheet
          key={addressOf(sheet)}
          {...{ frame, project, decide }}
          isCurrent={isCurrent && !!talk.questions}
          place={sheet.question}
          questions={talk.questions}
          idea={sheet.idea}
          onAnswer={compareFromNow}
        />
      )}
      {project && sheet?.question && sheet.idea === undefined && (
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
          decided={heard.decisions?.approaches}
        />
      )}
      {project && sheet?.task !== undefined && (
        // The same for all tasks, because one leads to another.
        <TaskSheet
          key="task"
          {...{ frame, project, place, view, isCurrent, cards }}
          task={sheet.task}
          sections={heard.sections}
          overview={overview}
        />
      )}
      {project && review.current !== undefined && (
        <Paths.Provider key={`review ${review.current}`} value={inReview}>
          <ReviewSheet
            {...{ project, isCurrent, decide }}
            frame={reviewFrame}
            work={review.current}
            reviews={heard.reviews}
            sections={heard.sections}
          />
        </Paths.Provider>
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
          isCurrent={isCurrent}
          conversation={imagesOf}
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
