// The cards of all projects, in the sheet that switches the project.

import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./project-list.module.css";
import type { Heard } from "./live";
import { usePulse } from "./pulse";
import { addressOf, type Route } from "./route";
import { CardShape } from "./shapes";
import * as states from "./states.module.css";
import { COLORS, isEmpty, nameOf, needYou, STATES, stateOf } from "./status";
import { useStore } from "./store";
import type { Project, ProjectId } from "./types";
import { waiting } from "./waiting";

type Props = {
  heard: Heard;
  /** It looks as if it may be old. */
  isOld: boolean;
  /** The project that the page shows, if that is marked. */
  shown?: ProjectId;
  /** Where a card leads. */
  routeTo: (project: ProjectId) => Route;
  /** Goes there. Only this may open the project, because that can start work. */
  onOpen: (route: Route, project: ProjectId) => void;
};

export function ProjectList({ heard, isOld, shown, routeTo, onOpen }: Props) {
  useStore(waiting);
  const { projects } = heard;
  if (isEmpty(heard)) {
    return <div class={styles.list} aria-hidden="true"><CardShape /><CardShape /></div>;
  }
  if (!projects) return null;
  if (projects.length === 0) {
    return <p class={styles.empty}>{texts.projects.empty.web} {texts.projects.how_to_open.web}</p>;
  }
  return (
    <ul class={`${styles.list} ${isOld ? states.old : ""}`}>
      {projects.map((project) => (
        <li key={project.id}>
          <Card project={project} isShown={project.id === shown} to={routeTo(project.id)} onOpen={onOpen} />
        </li>
      ))}
    </ul>
  );
}

type CardProps = { project: Project; isShown: boolean; to: Route; onOpen: Props["onOpen"] };

function Card({ project, isShown, to, onOpen }: CardProps) {
  const count = waiting.in(project.id);
  const needs = usePulse<HTMLParagraphElement>(waiting.pulseOf(project.id));
  const open = (event: Event) => {
    event.preventDefault();
    onOpen(to, project.id);
  };
  return (
    <a class={styles.project} href={addressOf(to)} aria-current={isShown ? "true" : undefined} onClick={open}>
      <h2>{nameOf(project)}</h2>
      <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
      {count > 0 && <p ref={needs} class={`${styles.needs} ${COLORS.warning}`}>{count} {needYou(count)}</p>}
      {/* Two projects can have the same name. */}
      <p class={`${styles.path} ${COLORS.quiet}`}>{project.path}</p>
      {project.problem && <p class={`${styles.problem} ${COLORS.bad}`}>{project.problem}</p>}
    </a>
  );
}
