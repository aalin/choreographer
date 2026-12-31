import { useEffect, useRef } from "preact/hooks";
import { useCovered } from "./covered";
import { useKeptScroll } from "./kept";
import { PageLink } from "./links";
import { useLive } from "./live";
import { Notice } from "./notice";
import { NotificationSwitch } from "./notifications";
import * as styles from "./projects.module.css";
import { usePulse } from "./pulse";
import { CardShape } from "./shapes";
import * as states from "./states.module.css";
import { COLORS, isEmpty, nameOf, needYou, STATES, stateOf, status } from "./status";
import { useStore } from "./store";
import type { Project, ProjectId } from "./types";
import { waiting } from "./waiting";

/** The element in which the card of a project is. The project grows out of it. */
export const cardOf = (project: ProjectId) => `project-${project}`;

type Props = {
  /** Whether the user is there. Otherwise it shows what was known last. */
  isShown: boolean;
  /** The server has just said which projects there are. */
  onList: (projects: Project[]) => void;
  onNotPaired: () => void;
};

export function Projects({ isShown, onList, onNotPaired }: Props) {
  const [connection, heard] = useLive(null, isShown, onNotPaired);
  const { projects, last } = heard;
  useStore(waiting);
  useEffect(() => {
    if (last?.type === "projects") onList(last.projects);
  }, [last]);
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  useCovered({ page, list: page, title });
  useKeptScroll(page, "projects");
  const now = status(connection, heard);
  const [kind, text] = now;
  return (
    <main ref={page} class={styles.page}>
      <header ref={title} class={styles.title}>
        <div class={styles.line}>
          <h1>Projects</h1>
          {kind === "quiet" && <p class={COLORS.quiet}>{text}</p>}
        </div>
        <Notice status={now} />
      </header>
      {isEmpty(heard) && (
        <div class={styles.list} aria-hidden="true"><CardShape /><CardShape /></div>
      )}
      {projects?.length === 0 && (
        <p class={styles.empty}>No projects yet. Open one with Choreographer on your computer.</p>
      )}
      {projects && projects.length > 0 && (
        <ul class={`${styles.list} ${kind === "good" ? "" : states.old}`}>
          {projects.map((project) => <ProjectItem key={project.id} project={project} />)}
        </ul>
      )}
      <NotificationSwitch isConnected={connection === "connected"} />
    </main>
  );
}

function ProjectItem({ project }: { project: Project }) {
  const count = waiting.in(project.id);
  const needs = usePulse<HTMLParagraphElement>(waiting.pulseOf(project.id));
  return (
    <li id={cardOf(project.id)}>
      <PageLink class={styles.project} to={{ project: project.id }}>
        <h2>{nameOf(project)}</h2>
        <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
        {count > 0 && <p ref={needs} class={`${styles.needs} ${COLORS.warning}`}>{count} {needYou(count)}</p>}
        {/* Two projects can have the same name. */}
        <p class={`${styles.path} ${COLORS.quiet}`}>{project.path}</p>
        {project.problem && <p class={`${styles.problem} ${COLORS.bad}`}>{project.problem}</p>}
      </PageLink>
    </li>
  );
}
