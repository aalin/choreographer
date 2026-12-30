import { useEffect, useState } from "preact/hooks";
import { useLive } from "./live";
import { addressOf, showProject } from "./route";
import { nameOf, STATES, status } from "./status";
import type { Project } from "./types";

export function Projects({ onNotPaired }: { onNotPaired: () => void }) {
  const [connection, message] = useLive(null, onNotPaired);
  const [projects, setProjects] = useState<Project[]>();
  useEffect(() => {
    if (message?.type === "projects") setProjects(message.projects);
  }, [message]);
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

function ProjectItem({ project }: { project: Project }) {
  const [kind, state] = STATES[project.state];
  const open = (event: Event) => {
    event.preventDefault();
    showProject(project.id);
  };
  return (
    <li>
      <a href={addressOf(project.id)} onClick={open}>
        <h2>{nameOf(project)}</h2>
        <p class={kind}>
          {state}, {project.runs} of {project.max_workers} workers
        </p>
        <p class="quiet">{project.path}</p>
        {project.problem && <p class="bad">{project.problem}</p>}
      </a>
    </li>
  );
}
