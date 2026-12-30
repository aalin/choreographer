import { useLive } from "./live";
import { Needs } from "./needs";
import { Now } from "./now";
import * as styles from "./project.module.css";
import { RunButton } from "./run-button";
import { showList } from "./route";
import * as states from "./states.module.css";
import { COLORS, nameOf, STATES, status } from "./status";
import { Tasks } from "./tasks";
import type { Project, ProjectId } from "./types";

/** One project. The server keeps it open from now on, also when this page is gone. */
export function ProjectPage({ id, onNotPaired }: { id: ProjectId; onNotPaired: () => void }) {
  const [connection, heard] = useLive(id, onNotPaired);
  const { project, overview, sections } = heard;
  const [kind, text] = status(connection, heard);
  const isCurrent = kind === "good";
  // The server does not open a stopped project, so nobody knows what is in it.
  const isOpen = project?.state !== "stopped";
  const back = (event: Event) => {
    event.preventDefault();
    showList();
  };
  return (
    <main>
      <a class={styles.back} href="/" onClick={back}>‹ Projects</a>
      <h1>{project ? nameOf(project) : "Project"}</h1>
      <p class={COLORS[kind]} role="status">{text}</p>
      {project && (
        <div class={isCurrent ? "" : states.old}>
          {isOpen && overview && <Needs needs={overview.needs} />}
          <State project={project} />
          <RunButton project={project} isCurrent={isCurrent} />
          {isOpen && overview && <Now agents={overview.agents} />}
          {isOpen && sections && <Tasks sections={sections} />}
        </div>
      )}
    </main>
  );
}

function State({ project }: { project: Project }) {
  const [kind, state] = STATES[project.state];
  return (
    <section class={styles.state}>
      <p class={COLORS[kind]}>
        {state}, {project.runs} of {project.max_workers} workers
      </p>
      {project.state === "stopped" && project.problem && (
        // Otherwise it is in NEEDS YOU.
        <p class={COLORS.bad}>{project.problem}</p>
      )}
      {project.state === "active" && (
        <p class={COLORS.quiet}>Work goes on while your phone is locked, until you pause it.</p>
      )}
    </section>
  );
}
