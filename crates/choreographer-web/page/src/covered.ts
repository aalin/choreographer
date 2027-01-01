// Lists go on behind what lies above their ends, such as a title. This measures how much that is,
// because it changes with notices, long names and the size of the text.

import type { RefObject } from "preact";
import { useLayoutEffect } from "preact/hooks";

type Element = RefObject<HTMLElement | null>;

type Parts = {
  /** Gets `--covered-above` and `--covered-below` for its styles, and `data-scrolled`. */
  page: Element;
  /** What scrolls. */
  list: Element;
  title: Element;
  /** What lies above the lower end, up to the bar. It is always there, but can be empty. */
  low?: Element;
  /** Another one says that something else scrolls now. */
  scrolls?: string;
};

/** Says with `data-scrolled` on both whether something is scrolled away. Returns what ends that. */
export function markScrolled(page: HTMLElement, list: HTMLElement): () => void {
  const onScroll = () => {
    const isScrolled = list.scrollTop > 0;
    for (const element of [page, list]) element.toggleAttribute("data-scrolled", isScrolled);
  };
  onScroll();
  list.addEventListener("scroll", onScroll, { passive: true });
  return () => list.removeEventListener("scroll", onScroll);
}

export function useCovered({ page, list, title, low, scrolls }: Parts) {
  useLayoutEffect(() => {
    const all = page.current!;
    const measure = () => {
      all.style.setProperty("--covered-above", `${title.current!.offsetHeight}px`);
      const height = low?.current?.offsetHeight ?? 0;
      all.style.setProperty("--covered-below", `calc(${height}px + var(--safe-bottom))`);
    };
    measure();
    const stop = markScrolled(all, list.current!);
    const observer = new ResizeObserver(measure);
    // Also its padding: on the board, only that grows when the title of the page does.
    observer.observe(title.current!, { box: "border-box" });
    if (low) observer.observe(low.current!, { box: "border-box" });
    return () => {
      observer.disconnect();
      stop();
    };
  }, [scrolls]);
}
