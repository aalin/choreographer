import { useLayoutEffect, useRef } from "preact/hooks";
import { useDecided } from "./decided";
import { type Heard, useLive } from "./live";
import { grow } from "./motion";
import { Notice } from "./notice";
import { Now } from "./now";
import * as styles from "./project.module.css";
import { QuestionSheet } from "./question";
import { addressOf, type Route } from "./route";
import { useSheet } from "./sheet";
import * as states from "./states.module.css";
import { COLORS, nameOf, STATES, stateOf, status } from "./status";
import { Tasks } from "./tasks";
import { Tray } from "./tray";
import type { Project, ProjectId } from "./types";

type Props = { id: ProjectId; route: Route; onNotPaired: () => void };

/**
 * One project, and the sheet above it if the address names one: both share the live connection. The
 * server keeps the project open from now on, also when this page is gone.
 */
export function ProjectPage({ id, route, onNotPaired }: Props) {
  const [connection, heard] = useLive(id, onNotPaired);
  const { project, overview } = heard;
  const now = status(connection, heard);
  const isCurrent = now[0] === "good";
  // The server does not open a stopped project, so nobody knows what is in it.
  const isOpen = project && project.state !== "stopped";
  const [cards, decide] = useDecided(overview?.needs ?? []);
  const [sheet, frame] = useSheet(route, { project: id }, now);
  const page = useRef<HTMLElement>(null);
  useLayoutEffect(() => grow(page.current!), []);
  return (
    <>
      <main ref={page} class={styles.page}>
        <header class={styles.title}>
          <h1>{project ? nameOf(project) : "Project"}</h1>
          {project && now[0] !== "quiet"
            ? <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
            : <p class={`${styles.state} ${COLORS.quiet}`}>{now[1]}</p>}
          <Notice status={now} />
        </header>
        <div class={`${styles.tasks} ${isCurrent ? "" : states.old}`}>
          {project && <Content project={project} heard={heard} />}
        </div>
        <Tray project={project} cards={isOpen && overview ? cards : undefined} isCurrent={isCurrent} />
      </main>
      {project && sheet?.question && (
        <QuestionSheet
          key={addressOf(sheet)}
          frame={frame}
          project={project}
          place={sheet.question}
          questions={heard.questions}
          isCurrent={isCurrent}
          decide={decide}
        />
      )}
    </>
  );
}

function Content({ project, heard }: { project: Project; heard: Heard }) {
  const { overview, sections } = heard;
  if (project.state === "stopped") {
    return (
      <div class={styles.stopped}>
        <p>This project is stopped. Start it to see its tasks.</p>
        {/* Otherwise it is in NEEDS YOU. */}
        {project.problem && <p class={COLORS.bad}>{project.problem}</p>}
      </div>
    );
  }
  return (
    <>
      {overview && <Now agents={overview.agents} />}
      {sections && <Tasks sections={sections} />}
    </>
  );
}
