// What the board and the graph say about each task and other work: the same as the plan.

import type { Sign } from "./icons";
import type { Heard } from "./live";
import { textOf } from "./number";
import type { AssignmentId, Item, Section, TaskId } from "./types";

export type Shown = { item: Item; section: Section; icon: Sign; state: string };

/** The name of the milestone that a section of the plan is, if it is one. */
export const milestoneOf = ({ key, title }: Section) => (key.startsWith("milestone ") ? title : undefined);

/** Tasks are told apart by their number, and other work by its own. */
export const keyOf = (task: TaskId | null, work: AssignmentId | null) =>
  task === null ? `work ${work}` : `task ${task}`;

/** What is known of everything, by its key. */
export function shownOf({ sections, overview }: Heard): Map<string, Shown> {
  const shown = new Map<string, Shown>();
  for (const section of sections ?? []) {
    for (const item of [...section.open, ...section.finished]) {
      const { task, work, words } = item;
      const agent = overview?.agents.find((agent) => work !== null && agent.work === work);
      const text = textOf(words);
      const [icon, state] = !agent || (agent.task === null && task !== null)
        ? [item.icon, text]
        : agent.task === task ? [agent.icon, agent.does] : [item.icon, `${text}, together with ${agent.task}`];
      shown.set(keyOf(task, work), { item, section, icon, state });
    }
  }
  return shown;
}
