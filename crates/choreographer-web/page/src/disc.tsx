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
export function Disc({ symbol, isSmall }: { symbol: string; isSmall?: boolean }) {
  const size = isSmall ? styles.small : "";
  return <span class={`${styles.disc} ${size} ${COLORS[lookOf(symbol)]}`} aria-hidden="true">{symbol}</span>;
}
