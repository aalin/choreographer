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

export function useCovered({ page, list, title, low, scrolls }: Parts) {
  useLayoutEffect(() => {
    const [all, scrolling] = [page.current!, list.current!];
    const onScroll = () => {
      const isScrolled = scrolling.scrollTop > 0;
      for (const element of [all, scrolling]) element.toggleAttribute("data-scrolled", isScrolled);
    };
    const measure = () => {
      all.style.setProperty("--covered-above", `${title.current!.offsetHeight}px`);
      const height = low?.current?.offsetHeight ?? 0;
      all.style.setProperty("--covered-below", `calc(${height}px + var(--safe-bottom))`);
    };
    measure();
    onScroll();
    const observer = new ResizeObserver(measure);
    observer.observe(title.current!);
    if (low) observer.observe(low.current!);
    scrolling.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      observer.disconnect();
      scrolling.removeEventListener("scroll", onScroll);
    };
  }, [scrolls]);
}
