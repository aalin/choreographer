// The choice between all changes of finished work and what is new since the last review.

import type { ComponentChildren } from "preact";
import texts from "../../../choreographer-texts/texts.json";
import * as keys from "./keys.module.css";
import type { Since } from "./reading";
import * as styles from "./since.module.css";
import { COLORS } from "./status";

export const ALL = texts.review.all_changes.web;
export const NEW = texts.review.new_changes.web;

const countOf = (files: number) => `${files} ${files === 1 ? "file" : "files"}`;

/** What the button for the new changes says about them. */
function sizeOf({ state, changes }: Since): string {
  if (state === "failed") return "not read";
  if (!changes) return "reading...";
  return changes.files.length === 0 ? "nothing" : countOf(changes.files.length);
}

export function Choice({ isNew, files, since, onChoose }: {
  isNew: boolean;
  /** Of all changes. */
  files: number;
  since: Since;
  onChoose: (isNew: boolean) => void;
}) {
  const button = (name: string, size: string, isButtonNew: boolean) => (
    <button
      class={styles.button}
      type="button"
      aria-pressed={isNew === isButtonNew}
      onClick={() => onChoose(isButtonNew)}
    >
      {name} <span class={styles.size}>{size}</span>
    </button>
  );
  return (
    <div class={styles.choice} role="group" aria-label={texts.review.which_changes.web}>
      {button(ALL, countOf(files), false)}
      {button(NEW, sizeOf(since), true)}
    </div>
  );
}

/** What is shown after a tap on the second button. `children` are the files. */
export function NewPart({ since, onRetry, children }: {
  since: Since;
  onRetry: () => void;
  children: ComponentChildren;
}) {
  const { state, changes, problem } = since;
  if (state === "failed") {
    return (
      <div class={styles.failed}>
        <p class={COLORS.bad} role="status">The new changes could not be loaded. {problem}</p>
        <button class={keys.key} type="button" onClick={onRetry}>{texts.buttons.try_again}</button>
      </div>
    );
  }
  if (!changes) return <p class={`${styles.text} ${COLORS.quiet}`} role="status">{texts.review.reading_new_changes.web}</p>;
  if (changes.files.length === 0) {
    return <p class={styles.text} role="status">{texts.review.no_new_changes.web}</p>;
  }
  const { conflicts } = changes;
  return (
    <>
      {conflicts.length > 0 && (
        <p class={`can-select ${styles.text} ${COLORS.warning}`}>
          {listed(conflicts)} {conflicts.length === 1 ? "also shows" : "also show"} how the work was
          fitted to merged work, with the conflict markers of Git.
        </p>
      )}
      {children}
    </>
  );
}

/** More names would hide the changes. */
const NAMES = 3;

function listed(names: string[]): string {
  const shown = names.slice(0, names.length > NAMES ? NAMES - 1 : NAMES);
  const more = names.length - shown.length;
  const all = more > 0 ? [...shown, `${more} more files`] : shown;
  return all.length === 1 ? all[0]! : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`;
}
