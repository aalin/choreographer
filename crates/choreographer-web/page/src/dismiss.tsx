import { useState } from "preact/hooks";
import * as styles from "./dismiss.module.css";

type Props = { isDisabled: boolean; onDismiss: () => void };

/** Closes a question of the planner without an answer, after a second tap. */
export function Dismiss({ isDisabled, onDismiss }: Props) {
  const [isAsking, setAsking] = useState(false);
  if (!isAsking) {
    return (
      <button class={styles.first} type="button" disabled={isDisabled} onClick={() => setAsking(true)}>
        Dismiss
      </button>
    );
  }
  return (
    <section class={styles.confirm}>
      {/* In the place of the first button, so that a double tap changes nothing. */}
      <button key="no" type="button" onClick={() => setAsking(false)}>No, keep it</button>
      <p role="alert">Dismiss this question without an answer? The planner is told.</p>
      <button key="yes" class={styles.yes} type="button" disabled={isDisabled} onClick={onDismiss}>
        Yes, dismiss it
      </button>
    </section>
  );
}
