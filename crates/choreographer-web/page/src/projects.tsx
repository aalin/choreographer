import { PageLink } from "./links";
import { useLive } from "./live";
import { growFrom } from "./motion";
import { Notice } from "./notice";
import * as styles from "./projects.module.css";
import * as states from "./states.module.css";
import { COLORS, nameOf, STATES, stateOf, status } from "./status";
import type { Project } from "./types";

export function Projects({ onNotPaired }: { onNotPaired: () => void }) {
  const [connection, heard] = useLive(null, onNotPaired);
  const { projects } = heard;
  const now = status(connection, heard);
  const [kind, text] = now;
  return (
    <main class={styles.page}>
      <header class={styles.title}>
        <h1>Projects</h1>
        <Notice status={now} />
      </header>
      {!projects && kind === "quiet" && <p class={`${styles.empty} ${COLORS.quiet}`}>{text}</p>}
      {projects?.length === 0 && (
        <p class={styles.empty}>No projects yet. Open one with Choreographer on your computer.</p>
      )}
      {projects && projects.length > 0 && (
        <ul class={`${styles.list} ${kind === "good" ? "" : states.old}`}>
          {projects.map((project) => <ProjectItem key={project.id} project={project} />)}
        </ul>
      )}
    </main>
  );
}

function ProjectItem({ project }: { project: Project }) {
  return (
    <li>
      <PageLink class={styles.project} to={{ project: project.id }} onOpen={growFrom}>
        <h2>{nameOf(project)}</h2>
        <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
        {/* Two projects can have the same name. */}
        <p class={`${styles.path} ${COLORS.quiet}`}>{project.path}</p>
        {project.problem && <p class={`${styles.problem} ${COLORS.bad}`}>{project.problem}</p>}
      </PageLink>
    </li>
  );
}
