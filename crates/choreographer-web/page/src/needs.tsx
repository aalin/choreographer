import * as styles from "./needs.module.css";
import { COLORS, colorOf } from "./status";
import type { Need } from "./types";

/** What waits for the user. */
export function Needs({ needs }: { needs: Need[] }) {
  const hasDecision = needs.some((need) => need.about);
  return (
    <section class={styles.needs}>
      <h2>NEEDS YOU{needs.length > 0 && ` ${needs.length}`}</h2>
      {needs.length === 0 && <p class={COLORS.quiet}>Nothing right now.</p>}
      <ul class={styles.list}>
        {needs.map((need) => (
          <li key={keyOf(need)} class={styles.need}>
            <p class={`${styles.kind} ${colorOf(need.symbol)}`}>{need.symbol} {need.words}</p>
            <p class={styles.title}>{need.title}</p>
          </li>
        ))}
      </ul>
      {hasDecision && <p class={COLORS.quiet}>For now, you decide in the TUI on your computer.</p>}
    </section>
  );
}

/** An idea can be there twice, with questions and with a draft. */
function keyOf({ words, about }: Need): string {
  return about ? `${words} ${about.type} ${about.id}` : words;
}
