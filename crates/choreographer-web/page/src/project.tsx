import { BackLink } from "./links";
import { type Heard, useLive } from "./live";
import { Needs } from "./needs";
import { Now } from "./now";
import * as styles from "./project.module.css";
import { QuestionPage } from "./question";
import { addressOf, type Route } from "./route";
import { RunButton } from "./run-button";
import * as states from "./states.module.css";
import { COLORS, nameOf, STATES, status } from "./status";
import { Tasks } from "./tasks";
import type { Project, ProjectId } from "./types";

type Props = { id: ProjectId; route: Route; onNotPaired: () => void };

/**
 * One project, or something in it: all of them share the live connection. The server keeps the
 * project open from now on, also when this page is gone.
 */
export function ProjectPage({ id, route, onNotPaired }: Props) {
  const [connection, heard] = useLive(id, onNotPaired);
  const { project } = heard;
  const [kind, text] = status(connection, heard);
  const isCurrent = kind === "good";
  const name = project ? nameOf(project) : "Project";
  const { question } = route;
  return (
    <main>
      {question ? <BackLink to={{ project: id }}>{name}</BackLink> : <BackLink to={{}}>Projects</BackLink>}
      {!question && <h1>{name}</h1>}
      <p class={COLORS[kind]} role="status">{text}</p>
      {project && question && (
        <QuestionPage
          key={addressOf(route)}
          project={project}
          place={question}
          questions={heard.questions}
          isCurrent={isCurrent}
        />
      )}
      {project && !question && <Overview project={project} heard={heard} isCurrent={isCurrent} />}
    </main>
  );
}

function Overview({ project, heard, isCurrent }: {
  project: Project;
  heard: Heard;
  isCurrent: boolean;
}) {
  const { overview, sections } = heard;
  // The server does not open a stopped project, so nobody knows what is in it.
  const isOpen = project.state !== "stopped";
  return (
    <div class={isCurrent ? "" : states.old}>
      {isOpen && overview && <Needs project={project.id} needs={overview.needs} />}
      <State project={project} />
      <RunButton project={project} isCurrent={isCurrent} />
      {isOpen && overview && <Now agents={overview.agents} />}
      {isOpen && sections && <Tasks sections={sections} />}
    </div>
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
