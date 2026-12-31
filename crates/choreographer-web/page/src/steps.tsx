import * as styles from "./steps.module.css";
import type { ListedStep, StepPlace } from "./types";

const LOOKS: Record<StepPlace, string | undefined> = { done: styles.done, now: styles.at, open: undefined };

/** The steps of a worker, with where it is. */
export function Steps({ steps }: { steps: ListedStep[] }) {
  return (
    <ol>
      {steps.map(({ text, state }, index) => (
        <li key={index} class={`${styles.step} ${LOOKS[state] ?? ""}`} aria-current={state === "now" ? "step" : undefined}>
          <span class="can-select">{text}</span> <span class={styles.word}>{state}</span>
        </li>
      ))}
    </ol>
  );
}
