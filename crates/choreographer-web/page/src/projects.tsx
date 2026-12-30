import { useLive } from "./live";
import { PageLink } from "./links";
import * as styles from "./projects.module.css";
import * as states from "./states.module.css";
import { COLORS, nameOf, STATES, status } from "./status";
import type { Project } from "./types";

export function Projects({ onNotPaired }: { onNotPaired: () => void }) {
  const [connection, heard] = useLive(null, onNotPaired);
  const { projects } = heard;
  const [kind, text] = status(connection, heard);
  return (
    <main>
      <h1>Choreographer</h1>
      <p class={COLORS[kind]} role="status">{text}</p>
      {projects?.length === 0 && <p>No projects yet.</p>}
      <ul class={`${styles.list} ${kind === "good" ? "" : states.old}`}>
        {projects?.map((project) => <ProjectItem key={project.id} project={project} />)}
      </ul>
    </main>
  );
}

function ProjectItem({ project }: { project: Project }) {
  const [kind, state] = STATES[project.state];
  return (
    <li class={styles.item}>
      <PageLink class={styles.link} to={{ project: project.id }}>
        <h2>{nameOf(project)}</h2>
        <p class={COLORS[kind]}>
          {state}, {project.runs} of {project.max_workers} workers
        </p>
        <p class={COLORS.quiet}>{project.path}</p>
        {project.problem && <p class={COLORS.bad}>{project.problem}</p>}
      </PageLink>
    </li>
  );
}
