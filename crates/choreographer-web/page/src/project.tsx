import { ApproachSheet } from "./approach";
import { useDecided } from "./decided";
import { Growing } from "./growing";
import { type Heard, useLive } from "./live";
import { Notice } from "./notice";
import { Now } from "./now";
import * as styles from "./project.module.css";
import { PlanSheet } from "./plan";
import { cardOf } from "./projects";
import { QuestionSheet } from "./question";
import { addressOf, type Route } from "./route";
import { TasksShape } from "./shapes";
import { useSheet } from "./sheet";
import * as states from "./states.module.css";
import { COLORS, isEmpty, nameOf, STATES, stateOf, status } from "./status";
import { Tasks } from "./tasks";
import { Tray } from "./tray";
import type { Project, ProjectId } from "./types";

type Props = {
  id: ProjectId;
  /** Otherwise it shrinks into its card. */
  isOpen: boolean;
  route: Route;
  onNotPaired: () => void;
  onGone: () => void;
};

/**
 * One project, and the sheet above it if the address names one: both share the live connection. The
 * server keeps the project open from now on, also when this page is gone.
 */
export function ProjectPage({ id, isOpen, route, onNotPaired, onGone }: Props) {
  const [connection, heard] = useLive(id, true, onNotPaired);
  const { project, overview } = heard;
  const now = status(connection, heard);
  const isCurrent = now[0] === "good";
  // The server does not open a stopped project, so nobody knows what is in it.
  const isRunning = project?.state !== "stopped";
  const [cards, decide] = useDecided(overview?.needs ?? []);
  const [sheet, frame] = useSheet(route, { project: id }, now);
  return (
    <>
      <Growing card={cardOf(id)} isOpen={isOpen} onGone={onGone}>
        <main class={styles.page}>
          <header class={styles.title}>
            <h1>{project ? nameOf(project) : "Project"}</h1>
            {project && now[0] !== "quiet"
              ? <p class={`${styles.state} ${COLORS[STATES[project.state][0]]}`}>{stateOf(project)}</p>
              : <p class={`${styles.state} ${COLORS.quiet}`}>{now[1]}</p>}
            <Notice status={now} />
          </header>
          <div class={`${styles.tasks} ${isCurrent ? "" : states.old}`}>
            {project && <Content project={project} heard={heard} />}
            {isRunning && isEmpty(heard) && <TasksShape />}
          </div>
          <Tray
            project={project}
            cards={isRunning && overview ? cards : undefined}
            isEmpty={isRunning && isEmpty(heard)}
            isCurrent={isCurrent}
          />
        </main>
      </Growing>
      {project && sheet?.question && (
        <QuestionSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          place={sheet.question}
          questions={heard.questions}
        />
      )}
      {project && sheet?.proposal !== undefined && (
        <PlanSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          id={sheet.proposal}
          proposals={heard.proposals}
        />
      )}
      {project && sheet?.approach && (
        <ApproachSheet
          key={addressOf(sheet)}
          {...{ frame, project, isCurrent, decide }}
          place={sheet.approach}
          approaches={heard.approaches}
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
        {project.problem && <p class={`can-select ${COLORS.bad}`}>{project.problem}</p>}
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
