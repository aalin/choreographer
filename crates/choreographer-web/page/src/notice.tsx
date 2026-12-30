import { Disc } from "./disc";
import * as styles from "./notice.module.css";
import type { Status } from "./status";

/** What is wrong with the connection. Nothing while it is good, or not there yet. */
export function Notice({ status: [kind, text] }: { status: Status }) {
  const isShown = kind === "bad" || kind === "warning";
  return (
    // Always there, so that screen readers notice a change.
    <div role="status">
      {isShown && (
        <p class={`${styles.notice} ${kind === "bad" ? styles.bad : ""}`}>
          <Disc icon={kind === "bad" ? "failed" : "warning"} />
          <span class="can-select">{text}</span>
        </p>
      )}
    </div>
  );
}
