// What connected agents say about finished work, at the top of its review: what they recommend now,
// and why they sent an earlier version back.

import type { RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef } from "preact/hooks";
import { AboutWhole } from "./advice";
import { scrollerOf } from "./picture";
import * as styles from "./reviewed.module.css";
import { SentBackBefore } from "./settled";
import type { Advice, SentBack } from "./types";

type Props = {
  /** Those about the version that the user sees. */
  advice: Advice[];
  sentBack: SentBack[];
  /** Another one begins at its top. Nothing until its changes are there. */
  commit: string | undefined;
  isOver: boolean;
  /** Says whether the recommendations can be seen. */
  onSeen: (isSeen: boolean) => void;
};

export function Reviewed({ advice, sentBack, commit, isOver, onSeen }: Props) {
  const all = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  useStill(all, JSON.stringify([advice, sentBack, isOver]), commit);
  useEffect(() => {
    const element = top.current!;
    const observer = new IntersectionObserver(
      (entries) => onSeen(entries.at(-1)!.isIntersecting),
      { root: scrollerOf(element) },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return (
    <div ref={all} class={styles.reviewed}>
      <div ref={top} class={styles.reviewed}><AboutWhole all={advice} isOver={isOver} /></div>
      <SentBackBefore all={sentBack} />
    </div>
  );
}

/**
 * Keeps what is below this element where it is on the screen when `content` changes, also at the
 * upper end, where no browser does it.
 */
function useStill(ref: RefObject<HTMLElement | null>, content: string, commit: string | undefined) {
  const last = useRef({ content, commit });
  const end = () => ref.current!.getBoundingClientRect().bottom;
  const isSame = last.current.commit === undefined || last.current.commit === commit;
  // The page still shows what was there before.
  const before = ref.current && isSame && last.current.content !== content ? end() : undefined;
  useLayoutEffect(() => {
    last.current = { content, commit };
    if (before === undefined) return;
    const moved = end() - before;
    const scroller = scrollerOf(ref.current!);
    if (scroller && Math.abs(moved) >= 1) scroller.scrollTop += moved;
  }, [content, commit]);
}

/** While they are scrolled away. It leads back to them. */
export function AdviceNote({ count, onShow }: { count: number; onShow: () => void }) {
  return (
    <p>
      <button class={styles.note} type="button" onClick={onShow}>
        ☆ {count === 1 ? "recommendation" : `${count} recommendations`} at the top
      </button>
    </p>
  );
}
