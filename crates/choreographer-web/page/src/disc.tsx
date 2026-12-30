import * as styles from "./disc.module.css";
import { type Look, type Sign, SIGNS } from "./icons";

const COLORS: Record<Look, string> = {
  good: styles.good,
  bad: styles.bad,
  working: styles.working,
  you: styles.you,
  rest: styles.rest,
  hold: styles.hold,
};

/** The icon of a state in its color. Words next to it have to say the same. */
export function Disc({ icon, isSmall }: { icon: Sign; isSmall?: boolean }) {
  const [look, Drawing] = SIGNS[icon];
  return (
    <span class={`${styles.disc} ${isSmall ? styles.small : ""} ${COLORS[look]}`} aria-hidden="true">
      {!isSmall && <Drawing />}
    </span>
  );
}
