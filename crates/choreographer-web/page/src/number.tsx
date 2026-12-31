// The numbers of tasks. They look the same everywhere, and different from titles.

import { Fragment } from "preact";
import * as styles from "./number.module.css";
import type { AssignmentId, Section, TaskId, Words } from "./types";

export function TaskNumber({ task }: { task: TaskId }) {
  return <span class={styles.number}>{task}</span>;
}

/** The numbers with a space after each, for the start of a title. */
export function TaskNumbers({ tasks }: { tasks: TaskId[] }) {
  return tasks.map((task) => <Fragment key={task}><TaskNumber task={task} /> </Fragment>);
}

type TitleProps = {
  title: string;
  /** Drafts of older pages have none, and the numbers are in their title. */
  tasks: TaskId[] | undefined;
};

/** What the title of a sheet says about work. */
export function WorkTitle({ title, tasks = [] }: TitleProps) {
  return <><TaskNumbers tasks={tasks} />{title}</>;
}

type LinksProps = {
  tasks: TaskId[];
  /** Whether there is something to show. Otherwise the number is only a label. */
  canShow: (task: TaskId) => boolean;
  onShow: (task: TaskId) => void;
};

/** Numbers that lead to their tasks. */
export function TaskLinks({ tasks, canShow, onShow }: LinksProps) {
  return tasks.map((task, index) => (
    <Fragment key={task}>
      {index > 0 && " "}
      {canShow(task)
        ? (
          <button class={styles.link} type="button" aria-label={`Show task ${task}`} onClick={() => onShow(task)}>
            {task}
          </button>
        )
        : <TaskNumber task={task} />}
    </Fragment>
  ));
}

/** The words of a state as a text. */
export function textOf(words: Words[]): string {
  return words.map((part) => (part.type === "text" ? part.text : part.tasks.join(", "))).join("");
}

/** What the state of this work is called now. */
export function wordsOf(work: AssignmentId, sections: Section[] | undefined): string | undefined {
  const items = sections?.flatMap(({ open, finished }) => [...open, ...finished]);
  const item = items?.find((item) => item.work === work);
  return item && textOf(item.words);
}
