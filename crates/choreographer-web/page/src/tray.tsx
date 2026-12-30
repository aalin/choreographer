import type { Card } from "./decided";
import { Needs } from "./needs";
import { NeedsShape } from "./shapes";
import * as states from "./states.module.css";
import * as styles from "./tray.module.css";
import type { ProjectId } from "./types";

type Props = {
  project: ProjectId;
  /** Nothing if nobody knows what waits, such as in a stopped project. */
  cards: Card[] | undefined;
  /** Whether it will be known soon. */
  isEmpty: boolean;
  isCurrent: boolean;
};

/** The lower part of a project: NEEDS YOU. */
export function Tray({ project, cards, isEmpty, isCurrent }: Props) {
  if (!cards && !isEmpty) return null;
  return (
    <div class={`${styles.tray} ${isCurrent ? "" : states.old}`}>
      {cards ? <Needs project={project} cards={cards} /> : <NeedsShape />}
    </div>
  );
}
