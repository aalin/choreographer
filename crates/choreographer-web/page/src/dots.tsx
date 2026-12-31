import * as styles from "./dots.module.css";

/** Says without words that the planner works. Has to be in `working` of `shimmer.module.css`. */
export function Dots() {
  return <span class={styles.dots} aria-hidden="true"><i /><i /><i /></span>;
}
