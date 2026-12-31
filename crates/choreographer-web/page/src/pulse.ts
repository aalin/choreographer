// Something that has just arrived pulses softly, and then stays still.

import { useLayoutEffect, useRef } from "preact/hooks";
import { isCalm } from "./motion";

const LOOK: Keyframe[] = [{ opacity: 1 }, { opacity: 0.3 }, { opacity: 1 }];
/** Three times, in less than 3 seconds. */
const TIMING = { duration: 800, iterations: 3, easing: "ease-in-out" };

/** For the element that pulses when `pulse` changes. It can appear with the same change. */
export function usePulse<Shown extends HTMLElement>(pulse: number) {
  const element = useRef<Shown>(null);
  const last = useRef(pulse);
  useLayoutEffect(() => {
    if (last.current === pulse) return;
    last.current = pulse;
    if (!isCalm()) element.current?.animate(LOOK, TIMING);
  }, [pulse]);
  return element;
}
