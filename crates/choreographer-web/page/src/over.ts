// Which notifications lead to something that is decided. Without the page around it, so that a test
// can use it. `tidy.ts` closes them.

import type { ProjectId } from "./types";

/** Where a notification leads. Without an address, it is the Inbox itself. */
export type Target = { project?: ProjectId; address?: string };

/** The addresses of all that waits in each open project. What cannot be opened has none. */
export type Open = ReadonlyMap<ProjectId, (string | undefined)[]>;

/**
 * Whether nobody needs this notification any more. One that leads to the Inbox itself is over as soon
 * as the user has seen its project there. What is not known is missing, and nothing is over there.
 */
export function isOver({ project, address }: Target, open: Open | undefined, seen: ReadonlySet<ProjectId>): boolean {
  // Such as a test.
  if (project === undefined) return false;
  const addresses = open?.get(project);
  if (!addresses) return false;
  if (address === undefined) return addresses.length === 0 || seen.has(project);
  return !addresses.includes(address);
}
