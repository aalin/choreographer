import { render } from "preact";
import { useState } from "preact/hooks";
// First, so that it comes before the modules in the result.
import "./base.css";
import { isPaired } from "./api";
import { Pairing } from "./pairing";
import { ProjectPage } from "./project";
import { Projects } from "./projects";
import { useRoute } from "./route";

function App() {
  const [paired, setPaired] = useState(isPaired);
  const project = useRoute();
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;
  const onNotPaired = () => setPaired(false);
  return project === null ? (
    <Projects onNotPaired={onNotPaired} />
  ) : (
    <ProjectPage key={project} id={project} onNotPaired={onNotPaired} />
  );
}

render(<App />, document.body);
