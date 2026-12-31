// What the styles ask about the screen, for what they cannot do alone.

import { useLayoutEffect, useState } from "preact/hooks";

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
