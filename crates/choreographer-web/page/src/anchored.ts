// Keeps what the user reads in its place while a list changes above it. Not all browsers do this
// themselves, and none of them at the upper end.

import type { RefObject } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import { scrollerOf } from "./picture";

/** Those with `data-entry` hold the place. Others, such as a button, can go away at any time. */
const ENTRIES = ":scope > [data-entry]";

/** Call it before `useFollowing`, which has the last word at the end of the list. */
export function useAnchored(list: RefObject<HTMLElement | null>) {
  const update = useRef(() => {});
  // Before the browser draws, so that nobody sees it jump.
  useLayoutEffect(() => update.current());
  useLayoutEffect(() => {
    const element = list.current!;
    const scroller = scrollerOf(element);
    if (!scroller) return;
    /** The first visible entry, and how far it is from the start of everything that scrolls. */
    let anchor: { entry: Element; place: number } | undefined;
    const top = () => scroller.getBoundingClientRect().top;
    const placeOf = (entry: Element) => entry.getBoundingClientRect().top - top() + scroller.scrollTop;
    const remember = () => {
      const entries = element.querySelectorAll(ENTRIES);
      const edge = top();
      let [from, to] = [0, entries.length - 1];
      while (from < to) {
        const middle = (from + to) >> 1;
        if (entries[middle]!.getBoundingClientRect().bottom > edge) to = middle;
        else from = middle + 1;
      }
      const entry = entries[from];
      anchor = entry && { entry, place: placeOf(entry) };
    };
    update.current = () => {
      if (anchor?.entry.isConnected) {
        const moved = placeOf(anchor.entry) - anchor.place;
        if (Math.abs(moved) >= 1) scroller.scrollTop += moved;
      }
      remember();
    };
    remember();
    scroller.addEventListener("scroll", remember, { passive: true });
    // Such as an open entry above it that has more output now.
    const observer = new ResizeObserver(() => update.current());
    observer.observe(element);
    return () => {
      update.current = () => {};
      scroller.removeEventListener("scroll", remember);
      observer.disconnect();
    };
  }, []);
}
