import type { ComponentChildren } from "preact";
import { Disc } from "./disc";
import * as styles from "./notice.module.css";
import type { Status } from "./status";

/** Something in a sheet that does not work, such as a draft that does not fit any more. */
export function Problem({ children, role, isWarning }: {
  children: ComponentChildren;
  role?: "alert";
  /** It is less bad. */
  isWarning?: boolean;
}) {
  return (
    <div class={`${styles.notice} ${isWarning ? "" : styles.bad}`} role={role}>
      <Disc icon={isWarning ? "warning" : "failed"} />
      <div class="can-select">{children}</div>
    </div>
  );
}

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
