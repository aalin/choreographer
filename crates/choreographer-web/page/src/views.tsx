// The ways between the plan and its other views, the board and the graph.

import type { JSX } from "preact";
import { BoardIcon, GraphIcon } from "./icons";
import { PageLink } from "./links";
import type { ViewName } from "./route";
import type { ProjectId, Section } from "./types";
import * as styles from "./views.module.css";

const VIEWS: Record<ViewName, [string, () => JSX.Element]> = {
  board: ["Board", BoardIcon],
  graph: ["Graph", GraphIcon],
};

/** For the plan. Without tasks, there is nothing to show. */
export function ViewLinks({ project, sections }: { project: ProjectId; sections: Section[] | undefined }) {
  const hasTasks = sections?.some(({ open, finished }) => [...open, ...finished].some(({ task }) => task !== null));
  if (!hasTasks) return null;
  return (
    <nav class={styles.links} aria-label="Views">
      {(["board", "graph"] as const).map((view) => {
        const [name, ViewIcon] = VIEWS[view];
        return <PageLink key={view} class={styles.link} to={{ project, view }}><ViewIcon />{name}</PageLink>;
      })}
    </nav>
  );
}

/** For a view: back to the plan, and to the other one. */
export function ViewBar({ project, other, onLeave }: { project: ProjectId; other: ViewName; onLeave: () => void }) {
  const [name, ViewIcon] = VIEWS[other];
  return (
    <>
      <button class={styles.pill} type="button" onClick={onLeave}><span aria-hidden="true">‹</span> Plan</button>
      <PageLink class={styles.pill} to={{ project, view: other }} isBeside><ViewIcon />{name}</PageLink>
    </>
  );
}
