// Closes the notifications about what is decided already, while the user looks at the page.

import { addressOf, inInbox, routeOf, sheetOf } from "./history";
import { isOver } from "./over";
import type { Route } from "./route";
import type { ProjectId } from "./types";
import { waiting } from "./waiting";

/** Several changes arrive together, above all when the page wakes up. */
const PAUSE = 500;

/** The same for older notifications, which lead to the plan. Nothing for the Inbox itself. */
function addressIn(route: Route | undefined): string | undefined {
  const address = route && addressOf(inInbox(route));
  return address === addressOf({}) ? undefined : address;
}

class Tidy {
  /** The projects whose items the user sees in the Inbox. */
  private seen: ReadonlySet<ProjectId> = new Set();
  /** When the server has last said anything. What is known is as new as that. */
  private heardAt = 0;
  /** Some notifications are newer than what is known. */
  private isTooEarly = false;
  private timer: number | undefined;

  watch() {
    document.addEventListener("visibilitychange", () => this.look());
    waiting.listen(() => this.look());
  }

  /** The user sees all that waits in these projects. */
  show(projects: ProjectId[]) {
    this.seen = new Set(projects);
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
    const open = waiting.known && new Map(waiting.known.map(({ project, needs }) =>
      [project, needs.map((need) => addressIn(sheetOf(project, need)))]));
    for (const notification of notifications) {
      const { target, at } = Object(notification.data);
      if (typeof target !== "string" || typeof at !== "number") continue;
      const route = routeOf(target.slice(target.indexOf("#") + 1));
      if (!isOver({ project: route.project, address: addressIn(route) }, open, this.seen)) continue;
      // The connection may be gone without a word, and the notification about something new.
      if (at < this.heardAt) notification.close();
      else this.isTooEarly = true;
    }
  }
}

export const tidy = new Tidy();
