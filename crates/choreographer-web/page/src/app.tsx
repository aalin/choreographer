import { type JSX, render } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./fonts.css";
import "./base.css";
import { isPaired } from "./api";
import { useKeptState } from "./kept";
import { forgetAll, keepLastOpened, lastOpened } from "./known";
import { watchUser } from "./latest";
import { Pairing } from "./pairing";
import { CommentIcon, FolderIcon, ProjectsIcon, SIGNS } from "./icons";
import { type Count, Place, Places } from "./places";
import { ProjectPage } from "./project";
import { cardOf, Projects } from "./projects";
import { ProjectsSheet } from "./projects-sheet";
import { push, watchPermission } from "./push";
import { type FilesPlace, filesPlaceOf, type IdeaPlace, type Route, useRoute, type ViewName } from "./route";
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
  { name: "Projects", Icon: ProjectsIcon, routeIn: () => ({}) },
  { name: "Plan", Icon: SIGNS.plan[1], routeIn: (project, view) => ({ project, view }) },
  { name: "Planner", Icon: CommentIcon, routeIn: (project, view) => ({ project, isPlanner: true, view }) },
  { name: "Ideas", Icon: SIGNS.idea[1], routeIn: (project, view, { idea }) => ({ project, isIdeas: true, idea, view }) },
  { name: "Files", Icon: FolderIcon, routeIn: (project, view, { files }) => ({ project, isFiles: true, ...files, view }) },
];
const placeOf = ({ project, isPlanner, isIdeas, isFiles }: Route) =>
  project === undefined ? 0 : isPlanner ? 2 : isIdeas ? 3 : isFiles ? 4 : 1;

function App() {
  const [paired, setPaired] = useState(isPaired);
  useEffect(() => {
    if (paired) return push.check();
    forgetAll();
    push.forget();
    waiting.forget();
  }, [paired]);
  const route = useRoute();
  // The stops lead to the project that was opened last.
  const [last, setLast] = useState(() => route.project ?? (paired ? lastOpened() : undefined));
  useLayoutEffect(() => {
    if (!paired || route.project === undefined) return;
    setLast(route.project);
    keepLastOpened(route.project);
  }, [route.project, paired]);
  const current = placeOf(route);
  const project = route.project ?? last;
  // Only where the user has arrived is the page connected, because opening a project can start work.
  const [arrived, setArrived] = useState({ place: current, project });
  const shown = paired && arrived.place > 0 ? arrived.project : undefined;
  useLayoutEffect(() => colors.arrive(shown ?? null), [shown]);
  const [count, setCount] = useState<Count>();
  const [ideaCount, setIdeaCount] = useState<Count>();
  const [isPlanning, setPlanning] = useState(false);
  const lastView = useRef(route.view);
  /** What is open in the files of each project, also while the user is elsewhere. */
  const [allFiles] = useKeptState<Record<ProjectId, FilesPlace>>("files", () => ({}));
  /** The same for the ideas. */
  const [allIdeas] = useKeptState<Record<ProjectId, IdeaPlace | undefined>>("ideas", () => ({}));
  useStore(waiting);
  /** Without the sheet with the projects, which is above a project and not part of it. */
  const below = useMemo((): Route => ({ ...route, projects: undefined }), [route]);
  // It has a connection of its own, and says itself how that is.
  const [sheet, frame] = useSheet(route, below, ["good", ""]);
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;

  const onNotPaired = () => setPaired(false);
  const isOpen = current > 0;
  const onList = (projects: Project[]) => {
    if (!isOpen && !projects.some(({ id }) => id === last)) setLast(undefined);
  };
  // On the way to the list of projects, the board or the graph stays there.
  if (isOpen) lastView.current = route.view;
  const view = isOpen || arrived.place > 0 ? lastView.current : undefined;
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
    PLACES[current]!.routeIn(id, route.view, { files: allFiles[id] ?? {}, idea: allIdeas[id] });
  const stops = project === undefined
    ? []
    : PLACES.map(({ name, Icon, routeIn }, place) => ({
        name,
        Icon,
        route: routeIn(project, isOpen ? route.view : undefined, { files, idea }),
        again: again[place] && routeIn(project, place === 1 ? undefined : route.view, again[place]),
        // That of the project itself is at "Plan".
        count: place === 0 ? waiting.besides(project) : place === 1 ? count : place === 3 ? ideaCount : undefined,
        pulse: place === 0 ? waiting.pulse : 0,
        isWorking: place === 2 && isPlanning,
      }));
  return (
    <Places
      stops={stops}
      current={current}
      card={project === undefined ? undefined : cardOf(project)}
      onArrive={(place) => setArrived({ place, project })}
    >
      <Place isCurrent={!isOpen}>
        <Projects isShown={arrived.place === 0} onList={onList} onNotPaired={onNotPaired} />
      </Place>
      {project !== undefined && (
        <ProjectPage
          key={project}
          id={project}
          isOpen={isOpen}
          isShown={arrived.place > 0 && arrived.project === project}
          // A sheet closes with its project.
          route={isOpen ? below : { project, view }}
          isCovered={route.projects === true}
          files={files}
          idea={idea}
          onCount={setCount}
          onIdeaCount={setIdeaCount}
          onPlanning={setPlanning}
          onNotPaired={onNotPaired}
        />
      )}
      {project !== undefined && sheet?.projects && (
        <ProjectsSheet frame={frame} shown={project} routeTo={sameStopOf} onNotPaired={onNotPaired} />
      )}
    </Places>
  );
}

reactToTouches();
// Before anything is drawn. The copy only knows the global theme.
colors.arrive(null);
render(isCopy ? <Unreached /> : <App />, document.body);
followTaps();
if (!isCopy) {
  tidy.watch();
  watchUser();
  startWorker();
  watchPermission();
}
