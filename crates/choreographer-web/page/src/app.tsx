import { render } from "preact";
import { useEffect, useLayoutEffect, useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./base.css";
import { isPaired } from "./api";
import { forgetAll } from "./known";
import { Pairing } from "./pairing";
import { ProjectPage } from "./project";
import { Projects } from "./projects";
import { useRoute } from "./route";
import { reactToTouches } from "./touched";
import { Unreached } from "./unreached";
import { isCopy, startWorker } from "./worker";

function App() {
  const [paired, setPaired] = useState(isPaired);
  useEffect(() => {
    if (!paired) forgetAll();
  }, [paired]);
  const route = useRoute();
  // The project stays until it has shrunk into its card.
  const [last, setLast] = useState(route.project);
  useLayoutEffect(() => {
    if (route.project !== undefined) setLast(route.project);
  }, [route.project]);
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;

  const onNotPaired = () => setPaired(false);
  const isOpen = route.project !== undefined;
  const project = route.project ?? last;
  return (
    <>
      <Projects isShown={!isOpen} onNotPaired={onNotPaired} />
      {project !== undefined && (
        <ProjectPage
          key={project}
          id={project}
          isOpen={isOpen}
          // A sheet closes with its project.
          route={isOpen ? route : { project }}
          onNotPaired={onNotPaired}
          onGone={() => setLast(undefined)}
        />
      )}
    </>
  );
}

reactToTouches();
render(isCopy ? <Unreached /> : <App />, document.body);
if (!isCopy) startWorker();
