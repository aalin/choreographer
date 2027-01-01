// Lists go on behind what lies above their ends, such as a title. This measures how much that is,
// because it changes with notices, long names and the size of the text.

import type { RefObject } from "preact";
import { useLayoutEffect } from "preact/hooks";

type Element = RefObject<HTMLElement | null>;

type Parts = {
  /** Gets `--covered-above` and `--covered-below` for its styles. */
  page: Element;
  title: Element;
  /** What lies above the lower end, up to the bar. It is always there, but can be empty. */
  low?: Element;
};

export function useCovered({ page, title, low }: Parts) {
  useLayoutEffect(() => {
    const all = page.current!;
    const measure = () => {
      all.style.setProperty("--covered-above", `${title.current!.offsetHeight}px`);
      const height = low?.current?.offsetHeight ?? 0;
      all.style.setProperty("--covered-below", `calc(${height}px + var(--safe-bottom))`);
    };
    measure();
    const observer = new ResizeObserver(measure);
    // Also its padding: on the board, only that grows when the title of the page does.
    observer.observe(title.current!, { box: "border-box" });
    if (low) observer.observe(low.current!, { box: "border-box" });
    return () => observer.disconnect();
  }, []);
}
