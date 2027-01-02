import { type JSX, render } from "preact";
import { useEffect, useLayoutEffect, useMemo, useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./fonts.css";
import "./base.css";
import texts from "../../../choreographer-texts/texts.json";
import { isPaired } from "./api";
import { useKeptState } from "./kept";
import { forgetAll, knownWaiting } from "./known";
import { lastProject } from "./last-project";
import { watchUser } from "./latest";
import { Pairing } from "./pairing";
import { SharedHeader } from "./header";
import { CommentIcon, FolderIcon, InboxIcon, SIGNS } from "./icons";
import { type Count, Place, Places } from "./places";
import { ProjectPage } from "./project";
import { useDecided, waitsForUser } from "./decided";
import { Inbox } from "./inbox";
import { ProjectsSheet } from "./projects-sheet";
import { push, watchPermission } from "./push";
import { addressOf, type FilesPlace, filesPlaceOf, goBeside, type IdeaPlace, type Route, useRoute, type ViewName } from "./route";
import { carryOut } from "./sending";
import { useSheet } from "./sheet";
import { useStore } from "./store";
import { followTaps } from "./tap";
import { colors } from "./theme";
import { tidy } from "./tidy";
import { parentOf } from "./tree.ts";
import { reactToTouches } from "./touched";
import { Unreached } from "./unreached";
import type { Project, ProjectId } from "./types";
import { waiting } from "./waiting";
import { isCopy, startWorker } from "./worker";

/** What is open in the places that have something below them. */
type Opened = { files: FilesPlace; idea: IdeaPlace | undefined };
type RouteIn = (project: ProjectId, view: ViewName | undefined, opened: Opened) => Route;
/** All places in their order. Each has a stop in the bar, and a `Place` in the page. */
const PLACES: { name: string; Icon: () => JSX.Element; routeIn: RouteIn }[] = [
  { name: texts.places.inbox.web, Icon: InboxIcon, routeIn: () => ({}) },
  { name: texts.places.plan.web, Icon: SIGNS.plan[1], routeIn: (project, view) => ({ project, view }) },
  { name: texts.places.chat.web, Icon: CommentIcon, routeIn: (project, view) => ({ project, isPlanner: true, view }) },
  { name: texts.ideas.title, Icon: SIGNS.idea[1], routeIn: (project, view, { idea }) => ({ project, isIdeas: true, idea, view }) },
  { name: texts.places.files.web, Icon: FolderIcon, routeIn: (project, view, { files }) => ({ project, isFiles: true, ...files, view }) },
];
const placeOf = ({ project, isInbox, isPlanner, isIdeas, isFiles }: Route) =>
  project === undefined || isInbox ? 0 : isPlanner ? 2 : isIdeas ? 3 : isFiles ? 4 : 1;

function App() {
  const [paired, setPaired] = useState(isPaired);
  useEffect(() => {
    if (paired) return push.check();
    forgetAll();
    push.forget();
    waiting.forget();
    lastProject.forget();
  }, [paired]);
  const route = useRoute();
  // The stops lead to the project that was opened last.
  useStore(lastProject);
  useLayoutEffect(() => {
    if (paired && route.project !== undefined) lastProject.set(route.project);
  }, [route.project, paired]);
  const current = placeOf(route);
  const project = route.project ?? lastProject.id;
  /** Without the sheet with the projects, which is above a project and not part of it. */
  const below = useMemo((): Route => ({ ...route, projects: undefined }), [route]);
  const isOpen = current > 0;
  const isAboveInbox = !isOpen && addressOf(below) !== addressOf({});
  // Only where the user has arrived is the page connected, because opening a project can start work.
  const [arrived, setArrived] = useState({ place: current, project });
  const shown = paired ? arrived.project : undefined;
  useLayoutEffect(() => colors.arrive(shown ?? null), [shown]);
  const [ideaCount, setIdeaCount] = useState<Count>();
  const [isPlanning, setPlanning] = useState(false);
  const [canFileCover, setFileCover] = useState(true);
  /** How the plan of each project is shown, also while the user is elsewhere. */
  const [views] = useKeptState<Record<ProjectId, ViewName | undefined>>("views", () => ({}));
  /** What is open in the files of each project, also while the user is elsewhere. */
  const [allFiles] = useKeptState<Record<ProjectId, FilesPlace>>("files", () => ({}));
  /** The same for the ideas. */
  const [allIdeas] = useKeptState<Record<ProjectId, IdeaPlace | undefined>>("ideas", () => ({}));
  useStore(waiting);
  const [cards, decideIn] = useDecided(waiting.projects ?? [], !isOpen);
  /** What the user has just opened at the Inbox, which connects to no project itself. */
  const [opening, setOpening] = useState<ProjectId>();
  const [problem, setProblem] = useState("");
  const hasOpened = opening !== undefined && !!waiting.known?.some((one) => one.project === opening);
  useEffect(() => {
    if (hasOpened) setOpening(undefined);
  }, [hasOpened]);
  // It has a connection of its own, and says itself how that is.
  const [sheet, frame] = useSheet(route, below, ["good", ""]);
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;

  const onNotPaired = () => setPaired(false);
  const onList = (projects: Project[]) => {
    if (route.project === undefined && !projects.some(({ id }) => id === project)) lastProject.forget();
    // Nothing opens it until the user starts it.
    if (projects.some(({ id, state }) => id === opening && state === "stopped")) setOpening(undefined);
  };
  const openProject = async (project: ProjectId) => {
    setProblem("");
    if (waiting.known?.some((one) => one.project === project)) return;
    setOpening(project);
    const failed = await carryOut({ type: "open_project", project }, texts.connection.no_answer_try_again.web);
    if (failed === undefined) return;
    setProblem(failed);
    setOpening(undefined);
  };
  const onSwitch = (to: Route, next: ProjectId) => {
    if (!isOpen) {
      // The address of the Inbox names no project.
      lastProject.set(next);
      void openProject(next);
    }
    if (next !== project) goBeside(to);
  };
  if (route.project !== undefined && isOpen) views[route.project] = route.view;
  const view = project === undefined ? undefined : views[project];
  if (route.project !== undefined && route.isFiles) {
    allFiles[route.project] = filesPlaceOf(route);
  }
  if (route.project !== undefined && route.isIdeas) allIdeas[route.project] = route.idea;
  const idea = project === undefined ? undefined : allIdeas[project];
  const files = (project !== undefined && allFiles[project]) || {};
  /** Where a tap on the stop of the current place leads. */
  const again: Record<number, Opened | undefined> = {
    // From the board or the graph to the list.
    1: { files, idea },
    // From an idea to the list.
    3: idea === undefined ? undefined : { files, idea: undefined },
    // From a file to the tree.
    4: files.file === undefined ? undefined : { files: { folder: parentOf(files.file) }, idea },
  };
  /** The same stop of any project, with what was open there last. */
  const sameStopOf = (id: ProjectId) =>
    PLACES[current]!.routeIn(id, view, { files: allFiles[id] ?? {}, idea: allIdeas[id] });
  const here: Route = project === undefined || !isOpen ? {} : PLACES[current]!.routeIn(project, view, { files, idea });
  /** The stops where something open has a bar of its own. */
  const own = PLACES.map((_, place) => (place === 3 ? idea !== undefined : place === 4 && files.file !== undefined && canFileCover));
  const number = cards.filter(waitsForUser).length;
  const stops = project === undefined
    ? []
    : PLACES.map(({ name, Icon, routeIn }, place) => ({
        name,
        Icon,
        route: routeIn(project, view, { files, idea }),
        again: again[place] && routeIn(project, place === 1 ? undefined : view, again[place]),
        count: place === 0 ? { number, isCurrent: waiting.isCurrent, isOld: waiting.isOld } : place === 3 ? ideaCount : undefined,
        pulse: place === 0 ? waiting.pulse : 0,
        isWorking: place === 2 && isPlanning,
      }));
  return (
    <Places
      stops={stops}
      current={current}
      project={project}
      onArrive={(place) => setArrived({ place, project })}
      own={own}
    >
      <SharedHeader
        // The one that is connected, so nothing changes before the user has arrived.
        source={arrived.place === 0 ? "inbox" : "project"}
        place={here}
        usageAt={project === undefined ? undefined : isOpen ? here : { project, isInbox: true, view }}
        isAtPlanner={current === 2}
        isAway={own[current]!}
      />
      <Place isCurrent={!isOpen}>
        <Inbox
          {...{ cards, opening, problem, onList, onNotPaired }}
          isShown={arrived.place === 0}
          current={project}
          viewOf={(id) => views[id]}
        />
      </Place>
      {project !== undefined && (
        <ProjectPage
          key={project}
          id={project}
          isOpen={isOpen}
          // The Inbox itself connects to no project, only what is opened above it.
          isShown={(arrived.place > 0 || isAboveInbox) && arrived.project === project}
          // A sheet closes with its place.
          route={isOpen || isAboveInbox ? below : { project, isInbox: true, view }}
          isCovered={route.projects === true}
          files={files}
          idea={idea}
          cards={cards.filter((card) => card.project === project)}
          decide={decideIn(project)}
          onIdeaCount={setIdeaCount}
          onPlanning={setPlanning}
          onCanCover={setFileCover}
          onNotPaired={onNotPaired}
        />
      )}
      {sheet?.projects && (
        <ProjectsSheet frame={frame} shown={project} routeTo={sameStopOf} onOpen={onSwitch} onNotPaired={onNotPaired} />
      )}
    </Places>
  );
}

reactToTouches();
// Before anything is drawn. The copy only knows the global theme.
colors.arrive(null);
waiting.remember(knownWaiting());
render(isCopy ? <Unreached /> : <App />, document.body);
followTaps();
if (!isCopy) {
  tidy.watch();
  watchUser();
  startWorker();
  watchPermission();
}
