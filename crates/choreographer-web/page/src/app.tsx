import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import { isPaired, pair } from "./api";
import { type Connection, connect } from "./live";
import type { Project, ProjectState, ToPage } from "./types";

function App() {
  const [paired, setPaired] = useState(isPaired);
  return paired ? (
    <Projects onNotPaired={() => setPaired(false)} />
  ) : (
    <Pairing onPaired={() => setPaired(true)} />
  );
}

function Pairing({ onPaired }: { onPaired: () => void }) {
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const submit = async (event: Event) => {
    event.preventDefault();
    setProblem("");
    try {
      if (await pair(code)) return onPaired();
      setProblem("This code is wrong or not valid any more. Press enter in the terminal for a new one.");
    } catch {
      setProblem("The server cannot be reached.");
    }
  };
  return (
    <main>
      <h1>Choreographer</h1>
      <form onSubmit={submit}>
        <label for="code">
          Enter the code that <code>choreographer web</code> shows in the terminal.
        </label>
        <input
          id="code"
          value={code}
          onInput={(event) => setCode(event.currentTarget.value)}
          autocomplete="off"
          autocapitalize="characters"
          spellcheck={false}
          required
        />
        <button type="submit">Connect this device</button>
        <p class="bad" role="alert">{problem}</p>
      </form>
    </main>
  );
}

function Projects({ onNotPaired }: { onNotPaired: () => void }) {
  const [connection, setConnection] = useState<Connection>("connecting");
  const [message, setMessage] = useState<ToPage>();
  const [projects, setProjects] = useState<Project[]>();
  useEffect(
    () =>
      connect(
        (message) => {
          setMessage(message);
          if (message.type === "projects") setProjects(message.projects);
        },
        (connection) => {
          setConnection(connection);
          if (connection === "not_paired") onNotPaired();
        },
      ),
    [],
  );
  const [kind, text] = status(connection, message);
  return (
    <main>
      <h1>Choreographer</h1>
      <p class={kind} role="status">{text}</p>
      {projects?.length === 0 && <p>No projects yet.</p>}
      <ul class={kind === "good" ? "" : "old"}>
        {projects?.map((project) => <ProjectItem key={project.id} project={project} />)}
      </ul>
    </main>
  );
}

function status(connection: Connection, message: ToPage | undefined): [string, string] {
  if (connection === "lost") return ["bad", "Not connected. Trying again..."];
  if (connection !== "connected" || !message) return ["quiet", "Connecting..."];
  switch (message.type) {
    case "projects":
      return ["good", "Connected"];
    case "failed":
      return ["bad", message.message];
    case "no_daemon":
      return message.reason === "incompatible"
        ? ["bad", "The daemon has another version. End `choreographer web` and start it again."]
        : ["warning", "The daemon is not running. It starts when you open Choreographer on your computer."];
  }
}

// The words of `ProjectState` in the core.
const STATES: Record<ProjectState, [string, string]> = {
  active: ["good", "active"],
  draining: ["warning", "finishing current work"],
  idle: ["quiet", "idle"],
  paused: ["warning", "paused"],
  stopped: ["quiet", "stopped"],
};

function ProjectItem({ project }: { project: Project }) {
  const [kind, state] = STATES[project.state];
  return (
    <li>
      <h2>{project.path.split("/").pop() || project.path}</h2>
      <p class={kind}>
        {state}, {project.runs} of {project.max_workers} workers
      </p>
      <p class="quiet">{project.path}</p>
      {project.problem && <p class="bad">{project.problem}</p>}
    </li>
  );
}

render(<App />, document.body);
