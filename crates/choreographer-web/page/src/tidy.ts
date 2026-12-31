// Closes the notifications about what is decided already, while the user looks at the page.

import { addressOf, routeOf, sheetOf } from "./history";
import { type Here, isOver } from "./over";
import type { Need, ProjectId } from "./types";
import { waiting } from "./waiting";

/** Several changes arrive together, above all when the page wakes up. */
const PAUSE = 500;

class Tidy {
  private here: Here | undefined;
  /** When the server has last said anything. What is known is as new as that. */
  private heardAt = 0;
  /** Some notifications are newer than what is known. */
  private isTooEarly = false;
  private timer: number | undefined;

  watch() {
    document.addEventListener("visibilitychange", () => this.look());
    waiting.listen(() => this.look());
  }

  /** What waits in the project that is shown. Nothing if the newest state is not known. */
  show(project: ProjectId, needs: Need[] | undefined) {
    const sheets = needs?.map((need) => sheetOf(project, need));
    this.here = sheets && { project, waiting: sheets.flatMap((sheet) => (sheet ? [addressOf(sheet)] : [])) };
    this.look();
  }

  /** The live connection has brought something, which can also be only a sign of life. */
  hear() {
    this.heardAt = Date.now();
    if (this.isTooEarly) this.look();
  }

  private look() {
    clearTimeout(this.timer);
    if (!("serviceWorker" in navigator)) return;
    this.timer = setTimeout(() => {
      this.close().catch((error: unknown) => console.warn("Notifications could not be closed:", error));
    }, PAUSE);
  }

  private async close() {
    if (document.visibilityState !== "visible") return;
    const registration = await navigator.serviceWorker.getRegistration();
    const notifications = (await registration?.getNotifications()) ?? [];
    this.isTooEarly = false;
    for (const notification of notifications) {
      const { target, at } = Object(notification.data);
      if (typeof target !== "string" || typeof at !== "number") continue;
      const route = routeOf(target.slice(target.indexOf("#") + 1));
      if (!isOver({ project: route.project, address: addressOf(route) }, this.here, waiting.known)) continue;
      // The connection may be gone without a word, and the notification about something new.
      if (at < this.heardAt) notification.close();
      else this.isTooEarly = true;
    }
  }
}

export const tidy = new Tidy();
