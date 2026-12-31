import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./base.css";
import { isPaired } from "./api";
import { forgetAll, keepLastOpened, lastOpened } from "./known";
import { watchUser } from "./latest";
import { Pairing } from "./pairing";
import { type Count, Place, Places } from "./places";
import { ProjectPage } from "./project";
import { cardOf, Projects } from "./projects";
import { push, watchPermission } from "./push";
import { type Route, useRoute, type ViewName } from "./route";
import { useStore } from "./store";
import { followTaps } from "./tap";
import { colors } from "./theme";
import { tidy } from "./tidy";
import { reactToTouches } from "./touched";
import { Unreached } from "./unreached";
import type { Project, ProjectId } from "./types";
import { waiting } from "./waiting";
import { isCopy, startWorker } from "./worker";

/** All places in their order. Each has a stop in the bar, and a `Place` in the page. */
const PLACES: { name: string; routeIn: (project: ProjectId, view: ViewName | undefined) => Route }[] = [
  { name: "Projects", routeIn: () => ({}) },
  { name: "Plan", routeIn: (project, view) => ({ project, view }) },
  { name: "Planner", routeIn: (project, view) => ({ project, isPlanner: true, view }) },
];
const placeOf = ({ project, isPlanner }: Route) => (project === undefined ? 0 : isPlanner ? 2 : 1);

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
  const [isPlanning, setPlanning] = useState(false);
  const lastView = useRef(route.view);
  useStore(waiting);
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;

  const onNotPaired = () => setPaired(false);
  const isOpen = current > 0;
  const onList = (projects: Project[]) => {
    if (!isOpen && !projects.some(({ id }) => id === last)) setLast(undefined);
  };
  // On the way to the list of projects, the board or the graph stays there.
  if (isOpen) lastView.current = route.view;
  const view = isOpen || arrived.place > 0 ? lastView.current : undefined;
  const stops = project === undefined
    ? []
    : PLACES.map(({ name, routeIn }, place) => ({
        name,
        route: routeIn(project, isOpen ? route.view : undefined),
        // A tap on "Plan" while the board or the graph is shown leads to the list.
        again: place === 1 ? routeIn(project, undefined) : undefined,
        // That of the project itself is at "Plan".
        count: place === 0 ? waiting.besides(project) : place === 1 ? count : undefined,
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
          route={isOpen ? route : { project, view }}
          onCount={setCount}
          onPlanning={setPlanning}
          onNotPaired={onNotPaired}
        />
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
