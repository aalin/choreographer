import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./advice.module.css";
import { Markdown } from "./markdown";
import { COLORS } from "./status";
import type { Advice } from "./types";

type Props = {
  /** Drafts of older pages have none. */
  all: Advice[] | undefined;
};

/** What connected agents recommend. It never looks like the opinion of the worker or the planner. */
export function Advices({ all = [] }: Props) {
  return all.map(({ who, what, reason }, index) => {
    const hasMore = what.length > 0 || reason.length > 0;
    return (
      <div key={index} class={styles.advice}>
        <p>☆ {who}{hasMore && ":"}</p>
        <Markdown blocks={what} />
        {what.length > 0 && reason.length > 0 && <p>{texts.recommendations.why}:</p>}
        <Markdown blocks={reason} />
      </div>
    );
  });
}

/** The same for an approach or finished work as a whole. */
export function AboutWhole({ all, isOver }: Props & { isOver: boolean }) {
  if (!all?.length) return null;
  return (
    <div class={styles.all}>
      <Advices all={all} />
      {!isOver && <p class={COLORS.quiet}>{texts.recommendations.you_decide}</p>}
    </div>
  );
}
