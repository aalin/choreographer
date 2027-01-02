// Taps on notifications while the page is open. The worker brings it to the front and tells it where
// to go, see `lead` in `worker/worker.ts`.

import { addressOf, entriesFromInbox, inInbox, routeOf } from "./history";
import { lastProject } from "./last-project";
import { hold } from "./latest";
import { goBeside } from "./route";
import { isCopy } from "./worker";

/** The worker tells it again if the answer was too late. */
let last: unknown;

/** Call it while the page is loaded: the browser keeps what arrives before that. */
export function followTaps() {
  if (!("serviceWorker" in navigator)) return;
  navigator.serviceWorker.addEventListener("message", ({ source, data, ports }) => {
    if (!(source instanceof ServiceWorker)) return;
    const { type, id, target } = Object(data);
    if (type !== "tap" || typeof target !== "string") return;
    // Ends a reload that has begun, which would lead to the old address.
    const release = hold();
    if (id !== last) follow(target);
    last = id;
    ports[0]?.postMessage("heard");
    release();
  });
  navigator.serviceWorker.startMessages();
}

function follow(target: string) {
  const route = inInbox(routeOf(target.slice(target.indexOf("#") + 1)));
  // Such as a test, which leads nowhere.
  if (route.project === undefined) return;
  // The address of the Inbox itself names no project.
  lastProject.set(route.project);
  if (!isCopy) return goBeside(route, entriesFromInbox(route));
  // The real page goes there, as soon as the computer can be reached. It adds what is above.
  history.replaceState(null, "", addressOf(route));
}
