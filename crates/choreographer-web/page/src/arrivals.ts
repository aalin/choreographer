// Which projects have more decisions than when the user last looked. Without the page around it, so
// that a test can use it.

import type { ProjectId } from "./types";

/** How many decisions wait in each project whose number is known, also if it is 0. */
export type Counts = ReadonlyMap<ProjectId, number>;

/** What the user has seen in one place of the page. */
export class Seen {
  private readonly counts = new Map<ProjectId, number>();

  /**
   * The server has said this. A number that was not known before is nothing new. After one that went
   * down, the next decision is new again. A project that is missing keeps what was seen, because it
   * comes back when the daemon does.
   */
  hear(now: Counts) {
    for (const [project, count] of now) {
      this.counts.set(project, Math.min(this.counts.get(project) ?? count, count));
    }
  }

  /** The user looks at these, which were heard before. Returns where something has arrived. */
  look(now: Counts): ProjectId[] {
    const more = [...now].filter(([project, count]) => count > (this.counts.get(project) ?? count));
    for (const [project, count] of now) this.counts.set(project, count);
    return more.map(([project]) => project);
  }
}
