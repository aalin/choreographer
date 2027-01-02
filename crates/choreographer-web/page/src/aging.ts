// When something looks as if it may be old, which is gray. This is only about the look: whether the
// user can decide depends on the connection itself, see `status.ts`.

import { Store } from "./store";

/** How long the page can connect before that shows, counted from when the user has arrived. */
const PATIENCE = 2_000;

/**
 * What the connection says about something that is shown: `away` if the user has not arrived there, so
 * that nothing connects yet, and `lost` also for a problem that the server reports.
 */
export type Phase = "away" | "connecting" | "current" | "lost";

export class Aging extends Store {
  isOld = false;
  /** Since it was current last. Trying again does not change it. */
  isLost = false;
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** `since` is when the user has arrived. It only counts while connecting. */
  tell(phase: Phase, since = Date.now()) {
    if (phase === "connecting") {
      if (this.isOld || this.timer !== undefined) return;
      this.timer = setTimeout(() => this.become(true), since + PATIENCE - Date.now());
      return;
    }
    if (phase !== "away") this.isLost = phase === "lost";
    // Who comes back to a slow connection has the same time again.
    this.become(this.isLost);
  }

  private become(isOld: boolean) {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (this.isOld === isOld) return;
    this.isOld = isOld;
    this.changed();
  }
}
