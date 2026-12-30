import { render } from "preact";
import { useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./base.css";
import { isPaired } from "./api";
import { Pairing } from "./pairing";
import { ProjectPage } from "./project";
import { Projects } from "./projects";
import { useRoute } from "./route";
import { Unreached } from "./unreached";
import { isCopy, startWorker } from "./worker";

function App() {
  const [paired, setPaired] = useState(isPaired);
  const route = useRoute();
  const { project } = route;
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;
  const onNotPaired = () => setPaired(false);
  return project === undefined ? (
    <Projects onNotPaired={onNotPaired} />
  ) : (
    <ProjectPage key={project} id={project} route={route} onNotPaired={onNotPaired} />
  );
}

render(isCopy ? <Unreached /> : <App />, document.body);
if (!isCopy) startWorker();
