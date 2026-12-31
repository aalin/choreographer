// Keeps the end of a list in view while it grows, but only if the user is there.

import type { RefObject } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import { useKeptScroll, useKeptState } from "./kept";

/** Places are not always whole pixels. */
const CLOSE = 4;

/**
 * `content` is the last thing in `list`, which scrolls. Returns whether it is at the end. Call
 * `onFold` before something in it opens or closes: what was opened stays in view, however long it is.
 */
export function useFollowing(
  list: RefObject<HTMLElement | null>,
  content: RefObject<HTMLElement | null>,
  name: string,
): [boolean, toEnd: () => void, onFold: (isOpening: boolean) => void] {
  /** Whether it is at the end, at once. */
  const [follows] = useKeptState(`follows ${name}`, () => ({ current: true }));
  const [isAtEnd, setAtEnd] = useState(follows.current);
  useKeptScroll(list, name, () => !follows.current);
  const toEnd = () => {
    follows.current = true;
    setAtEnd(true);
    const element = list.current;
    if (element) element.scrollTop = element.scrollHeight;
  };
  const isClose = () => {
    const { scrollHeight, clientHeight, scrollTop } = list.current!;
    return scrollHeight - clientHeight - scrollTop <= CLOSE;
  };
  /** Something was closed, which can lead back to the end. */
  const wasClosed = useRef(false);
  const onFold = (isOpening: boolean) => {
    if (isOpening) follows.current = false;
    else wasClosed.current = true;
  };
  // Before the browser draws, so that nobody sees it jump.
  useLayoutEffect(() => {
    if (wasClosed.current && isClose()) follows.current = true;
    wasClosed.current = false;
    if (follows.current) toEnd();
    else setAtEnd(isClose());
  });
  useLayoutEffect(() => {
    const element = list.current!;
    let last = element.scrollTop;
    const onScroll = () => {
      const top = element.scrollTop;
      // Whoever scrolls up only a little must not be pulled back by the next word.
      follows.current = isClose() || (follows.current && top >= last);
      last = top;
      setAtEnd(follows.current);
    };
    element.addEventListener("scroll", onScroll, { passive: true });
    // The keyboard, a longer draft, or another text size.
    const observer = new ResizeObserver(() => (follows.current ? toEnd() : setAtEnd(isClose())));
    observer.observe(element);
    observer.observe(content.current!);
    return () => {
      element.removeEventListener("scroll", onScroll);
      observer.disconnect();
    };
  }, []);
  return [isAtEnd, toEnd, onFold];
}
