// What the board and the graph say about each task and other work: the same as the plan.

import type { Sign } from "./icons";
import type { Heard } from "./live";
import { textOf } from "./number";
import type { Agent, AssignmentId, Elapsed, Item, Section, TaskId } from "./types";

export type Shown = {
  item: Item;
  section: Section;
  icon: Sign;
  state: string;
  /** What comes between the state and its time. */
  after: string;
  time: Elapsed | null;
};

/** What an agent does and its time are two things, but a state and its time belong together. */
export const afterOf = ({ steps }: Agent) => (steps ? ", " : " ");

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
      const [icon, state, after] = !agent || (agent.task === null && task !== null)
        ? [item.icon, text, " "]
        : agent.task === task
          ? [agent.icon, agent.does, afterOf(agent)]
          : [item.icon, `${text}, together with ${agent.task}`, " "];
      shown.set(keyOf(task, work), { item, section, icon, state, after, time: item.time });
    }
  }
  return shown;
}
