import { Markdown } from "./markdown";
import * as styles from "./recommendation.module.css";
import type { Recommendation as Recommended } from "./types";

/** Who recommends something, and why. */
export function Recommendation({ who, reason }: Recommended) {
  const hasReason = reason.length > 0;
  return (
    <div class={styles.recommendation}>
      <p class={styles.who}>★ {who}{hasReason ? ":" : " this"}</p>
      {hasReason && <Markdown blocks={reason} />}
    </div>
  );
}
