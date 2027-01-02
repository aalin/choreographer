// Lists go on behind what lies above their ends, such as a title. This measures how much that is,
// because it changes with notices, long names and the size of the text.

import type { RefObject } from "preact";
import { useLayoutEffect } from "preact/hooks";

type Element = RefObject<HTMLElement | null>;

type Parts = {
  /** Gets `--covered-above` and `--covered-below` for its styles. */
  page: Element;
  title: Element;
};

/** `which` is another one if the title is another element. */
export function useCovered({ page, title }: Parts, which?: unknown) {
  useLayoutEffect(() => {
    const all = page.current!;
    all.style.setProperty("--covered-below", "var(--safe-bottom)");
    const measure = () => all.style.setProperty("--covered-above", `${title.current!.offsetHeight}px`);
    measure();
    const observer = new ResizeObserver(measure);
    // Also its padding: on the board, only that grows when the title of the page does.
    observer.observe(title.current!, { box: "border-box" });
    return () => observer.disconnect();
  }, [which]);
}
