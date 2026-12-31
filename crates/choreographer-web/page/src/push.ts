// The notifications of this device: what the user wants, what the browser allows, and what the
// server knows. `notifications.tsx` shows it, and `worker/worker.ts` shows the notifications.

import { isPaired, request } from "./api";
import { hold } from "./latest";
import { problemIn } from "./status";
import { Store } from "./store";
import type { AskNotifications, Notifications, ToPage } from "./types";
import { isLocal } from "./worker";

/** The user has turned them on. The browser and the server follow this when the page is opened. */
const WANTED = "notifications";
/** The server waits up to 8 seconds for the push service. */
const PATIENCE = 15_000;
/** The browser asks its push service, and may never say that it cannot reach it. */
const SUBSCRIBING = 30_000;
/** Until the worker runs, which starts together with the page. */
const STARTING = 10_000;
/** The server sends a later test after 10 seconds, and then waits for the answer. */
const LOOK_AGAIN = 3_000;

const NO_ANSWER = "The server did not answer. Try again.";
const NOT_REACHED =
  'Your browser could not reach its push service. In Brave, turn on "Use Google services for push messaging" under Settings, Privacy and security. Then close Brave completely and open it again.';
const NO_WORKER = "The page is not ready for this yet. Close it, open it again, and try once more.";
const DENIED =
  "Notifications are blocked for this page. Allow them in the site settings of your browser, then turn this on again.";
const NOT_ALLOWED = "Your browser did not get the permission. Turn it on again and choose Allow.";

/** Something that the user can read. */
class Problem extends Error {}

/** Why this browser or this address can have none, whatever the user does here. */
function impossible(): string | undefined {
  if (isLocal) return "Not available at localhost. Open the page through Tailscale.";
  if ("serviceWorker" in navigator && "PushManager" in window && "Notification" in window) return;
  // An iPad says that it is a Mac.
  const isApple = /iPhone|iPad/.test(navigator.userAgent)
    || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const isInstalled = matchMedia("(display-mode: standalone)").matches;
  return isApple && !isInstalled
    ? "Add this page to your home screen first, and open it from there."
    : "This browser cannot receive notifications.";
}

async function ask(asked: AskNotifications): Promise<Notifications> {
  let answer: ToPage;
  try {
    const init = { body: JSON.stringify(asked), signal: AbortSignal.timeout(PATIENCE) };
    answer = await (await request("/api/notifications", init)).json();
  } catch {
    throw new Problem(NO_ANSWER);
  }
  if (answer.type === "notifications") return answer.state;
  throw new Problem(problemIn(answer)?.[1] ?? NO_ANSWER);
}

function within<T>(time: number, promise: Promise<T>, problem: string): Promise<T> {
  let timer: number | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Problem(problem)), time);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

const encode = (bytes: ArrayBuffer | null) =>
  btoa(String.fromCharCode(...new Uint8Array(bytes ?? new ArrayBuffer(0))))
    .replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");

async function manager(): Promise<PushManager> {
  return (await within(STARTING, navigator.serviceWorker.ready, NO_WORKER)).pushManager;
}

async function unsubscribe() {
  const registration = await navigator.serviceWorker.getRegistration();
  await (await registration?.pushManager.getSubscription())?.unsubscribe();
}

/** Makes sure that the browser has a subscription for our key, and that the server knows it. */
async function subscribe(server: Notifications): Promise<Notifications> {
  const push = await manager();
  let own = await push.getSubscription();
  const isOurs = own && encode(own.options.applicationServerKey) === server.key;
  if (own && isOurs && own.endpoint === server.endpoint) return server;
  // The server removes one that has ended. The browser would give us the same one again.
  if (own && (!isOurs || server.endpoint === null)) {
    await own.unsubscribe();
    own = null;
  }
  if (!own) {
    const options = { userVisibleOnly: true, applicationServerKey: server.key };
    const subscribing = push.subscribe(options).catch((error: unknown) => {
      console.warn("The browser could not subscribe:", error);
      const isDenied = error instanceof DOMException && error.name === "NotAllowedError";
      throw new Problem(isDenied ? DENIED : NOT_REACHED);
    });
    own = await within(SUBSCRIBING, subscribing, NOT_REACHED);
  }
  const subscription = {
    endpoint: own.endpoint,
    public_key: encode(own.getKey("p256dh")),
    secret: encode(own.getKey("auth")),
  };
  return ask({ type: "turn_on", subscription });
}

class Push extends Store {
  readonly impossible = impossible();
  /** Nothing until the server has answered. */
  server: Notifications | undefined;
  problem = "";
  /** A check must not take it away before the user has read it. */
  private isFromTap = false;
  /** What happens now because of a tap. */
  doing: "on" | "off" | "test" | undefined;
  /** One after the other, because each changes the same subscription. */
  private last: Promise<void> = Promise.resolve();
  private timer: number | undefined;

  get isWanted(): boolean {
    return localStorage.getItem(WANTED) !== null;
  }

  /** What is true, and not only what the user wants. */
  get isOn(): boolean {
    return this.isWanted && Notification.permission === "granted" && !!this.server?.endpoint;
  }

  /** What the user has to allow first. */
  get refusal(): string | undefined {
    if (Notification.permission === "denied") return DENIED;
    return this.isWanted && Notification.permission === "default" ? NOT_ALLOWED : undefined;
  }

  /** Compares everything, and repairs what is different. Never asks the user. */
  check() {
    if (this.impossible || !isPaired()) return;
    void this.next(async () => {
      let server = await ask({ type: "read" });
      // Also shown if the rest fails.
      this.server = server;
      if (server.test.type === "ended") localStorage.removeItem(WANTED);
      if (this.isWanted && Notification.permission === "granted") {
        server = await subscribe(server);
      } else {
        // With a new permission, the page makes a new one.
        await unsubscribe();
        if (server.endpoint !== null) server = await ask({ type: "turn_off" });
      }
      this.show(server);
    });
  }

  /** Call it directly in the tap, or the browser does not ask. */
  turnOn() {
    if (this.doing) return;
    const asking = Notification.requestPermission();
    void this.next(async () => {
      const permission = await asking;
      if (permission !== "granted") throw new Problem(permission === "denied" ? DENIED : NOT_ALLOWED);
      const server = await subscribe(await ask({ type: "read" }));
      localStorage.setItem(WANTED, "on");
      this.show(server);
      this.show(await ask({ type: "test" }));
    }, "on");
  }

  turnOff() {
    if (this.doing) return;
    // First, so that the page tries again later what fails now.
    localStorage.removeItem(WANTED);
    void this.next(async () => {
      await unsubscribe();
      this.show(await ask({ type: "turn_off" }));
    }, "off");
  }

  testLater() {
    if (this.doing) return;
    void this.next(async () => this.show(await ask({ type: "test_later" })), "test");
  }

  /** The device is not connected any more. */
  forget() {
    localStorage.removeItem(WANTED);
    this.server = undefined;
    if (!this.impossible) void this.next(unsubscribe);
  }

  private show(server: Notifications) {
    this.server = server;
    clearTimeout(this.timer);
    if (server.test.type === "ended") localStorage.removeItem(WANTED);
    if (server.test.type === "waiting") this.timer = setTimeout(() => this.check(), LOOK_AGAIN);
    this.changed();
  }

  private next(step: () => Promise<void>, doing?: "on" | "off" | "test"): Promise<void> {
    if (doing) this.doing = doing;
    this.changed();
    const run = async () => {
      const release = hold();
      try {
        await step();
        if (doing || !this.isFromTap) this.problem = "";
      } catch (error) {
        console.warn("Notifications:", error);
        this.problem = error instanceof Problem ? error.message : NOT_REACHED;
        this.isFromTap = doing !== undefined;
      } finally {
        if (doing) this.doing = undefined;
        release();
        this.changed();
      }
    };
    return (this.last = this.last.then(run));
  }
}

export const push = new Push();

/** The user can change the permission while the page is open or in the background. */
export function watchPermission() {
  if (push.impossible) return;
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") push.check();
  });
  navigator.permissions?.query({ name: "notifications" })
    .then((permission) => permission.addEventListener("change", () => push.check()))
    // Without it, the page finds out when it is opened again.
    .catch(() => undefined);
}
