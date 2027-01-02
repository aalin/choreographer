// What the styles ask about the screen, for what they cannot do alone.

import { useLayoutEffect, useState } from "preact/hooks";

/** There is room for columns side by side. */
export const WIDE = "(min-width: 640px)";
/** Not a phone that is turned. */
export const LARGE = `${WIDE} and (min-height: 501px)`;

/** Whether this media query is true now. */
export function useMedia(query: string): boolean {
  const [isTrue, setTrue] = useState(() => matchMedia(query).matches);
  useLayoutEffect(() => {
    const media = matchMedia(query);
    const update = () => setTrue(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return isTrue;
}
