import * as styles from "./dots.module.css";

/** Says without words that the planner works. */
export function Dots() {
  return <span class={styles.dots} aria-hidden="true"><i /><i /><i /></span>;
}
