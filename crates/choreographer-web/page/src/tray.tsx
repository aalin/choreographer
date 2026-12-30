import type { Card } from "./decided";
import { ProjectsIcon } from "./icons";
import * as keys from "./keys.module.css";
import { BackLink } from "./links";
import { Needs } from "./needs";
import { RunButton } from "./run-button";
import { NeedsShape } from "./shapes";
import * as states from "./states.module.css";
import * as styles from "./tray.module.css";
import type { Project } from "./types";

type Props = {
  /** Nothing until the server has said it. */
  project: Project | undefined;
  /** Nothing if nobody knows what waits, such as in a stopped project. */
  cards: Card[] | undefined;
  /** Whether it will be known soon. */
  isEmpty: boolean;
  isCurrent: boolean;
};

/** The lower part of a project: NEEDS YOU, and the bar with the buttons. */
export function Tray({ project, cards, isEmpty, isCurrent }: Props) {
  return (
    <div class={`${styles.tray} ${isCurrent ? "" : states.old}`}>
      {project && cards && <Needs project={project.id} cards={cards} />}
      {isEmpty && <NeedsShape />}
      <div class={styles.bar}>
        <BackLink class={keys.key} to={{}}><ProjectsIcon />Projects</BackLink>
        {project && <RunButton project={project} isCurrent={isCurrent} />}
      </div>
    </div>
  );
}
