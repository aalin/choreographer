// Whether what a connection says looks old, for the components that show it.

import { useEffect, useLayoutEffect, useState } from "preact/hooks";
import { Aging, type Phase } from "./aging";
import type { Status } from "./status";
import { useStore } from "./store";
import { waiting } from "./waiting";

/**
 * Use this only for the gray look. `isShown` says whether the user has arrived, and `isThere` whether
 * this connection has said this part already.
 */
export function useLooksOld([kind]: Status, isShown: boolean, isThere = true): boolean {
  const [aging] = useState(() => new Aging());
  useStore(aging);
  useStore(waiting);
  const isConnecting = kind === "quiet" || (kind === "good" && !isThere);
  const phase: Phase = !isConnecting
    ? kind === "good" ? "current" : "lost"
    : !isShown
      ? "away"
      // The connection of the last place was lost, and this one tries again.
      : waiting.isLost ? "lost" : "connecting";
  // Before the browser draws, so that no other color is there for a moment.
  useLayoutEffect(() => aging.tell(phase), [phase]);
  useEffect(() => () => aging.tell("away"), []);
  return aging.isOld || (phase === "away" && waiting.isLost);
}
