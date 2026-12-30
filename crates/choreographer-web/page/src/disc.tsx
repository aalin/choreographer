import * as styles from "./disc.module.css";
import { lookOf, type Look } from "./status";

const COLORS: Record<Look, string> = {
  good: styles.good,
  bad: styles.bad,
  working: styles.working,
  you: styles.you,
  rest: styles.rest,
};

/** The symbol of a state. Words next to it have to say the same. */
export function Disc({ symbol }: { symbol: string }) {
  return <span class={`${styles.disc} ${COLORS[lookOf(symbol)]}`} aria-hidden="true">{symbol}</span>;
}
