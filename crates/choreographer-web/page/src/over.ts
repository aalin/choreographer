// Which notifications lead to something that is decided. Without the page around it, so that a test
// can use it. `tidy.ts` closes them.

import type { Counts } from "./arrivals";
import type { ProjectId } from "./types";

/** Where a notification leads. */
export type Target = { project?: ProjectId; address: string };

/** The project that the page shows, and the addresses of all decisions that wait there. */
export type Here = { project: ProjectId; waiting: string[] };

/**
 * Whether nobody needs this notification any more. One that leads to a project itself is over as
 * soon as the user sees that project. Of the others, only the numbers are known. What is not known
 * is missing, and nothing is over there.
 */
export function isOver({ project, address }: Target, here: Here | undefined, counts: Counts | undefined): boolean {
  // Such as a test.
  if (project === undefined) return false;
  if (here?.project === project) return !here.waiting.includes(address);
  return counts?.get(project) === 0;
}
