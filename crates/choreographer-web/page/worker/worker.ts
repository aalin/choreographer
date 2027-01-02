// Shows our page if the computer cannot be reached. The browser runs this apart from the page, and
// asks it before each request.
//
// It keeps a copy of the files of the page, of its logo and of its fonts, and nothing else. The server adds a line with their
// hash, so new files make this a new worker, which copies them again. What comes from the copy has
// `?copy` in its address. So files of two versions never meet, and the page knows what it is.

// It also shows the notifications that the server sends through the push service of the browser, see
// `push.rs`. This worker can be older or newer than the server.

// It is a script of its own, but without this, TypeScript takes it for a part of the page.
export {};
declare const self: ServiceWorkerGlobalScope;

const NAME = "page";
const COPY = "?copy";
const FILES = ["/app.js", "/app.css"];
/** At the top of the Inbox before any project is open. The page asks for it without `?copy`, so it comes from the server if that answers. */
const LOGO = "/icon-192.png";
/**
 * They come from the copy whenever it has them, because they never change and a phone should not load them each time.
 * Without the two for rare letters, which are then those of the system.
 */
const FONTS = ["/inter-latin.woff2", "/jetbrains-mono-latin.woff2"];
/** Until there is an answer. The page tries again, so a slow connection only takes longer. `unreached.tsx` waits for less. */
const PATIENCE = 6_000;
/** Tailscale answers with these if our server does not run. We never send them ourselves. */
const NOT_REACHED = [502, 504];
/** How long an open page may take to say that it has heard of a tap, and how often it is told. */
const ANSWER = 1_000;
const TRIES = 10;
/** Every browser there has the engine of Safari, which may end a subscription without a notification. */
const isApple = /AppleWebKit/.test(navigator.userAgent) && !/Chrome\//.test(navigator.userAgent);

self.addEventListener("install", (event) => event.waitUntil(copyFiles()));

self.addEventListener("fetch", (event) => {
  const { method, mode, url } = event.request;
  const { origin, pathname, search } = new URL(url);
  if (method !== "GET" || origin !== self.location.origin) return;
  if (mode === "navigate" && pathname === "/" && search === "") {
    event.respondWith(load(event.request, "/"));
  } else if (pathname === LOGO && search === "") {
    event.respondWith(load(event.request, LOGO));
  } else if (FONTS.includes(pathname) && search === "") {
    event.respondWith(copyOf(pathname).then((copy) => copy ?? fetch(event.request)));
  } else if (search === COPY && FILES.includes(pathname)) {
    event.respondWith(copyOf(pathname + COPY).then((copy) => copy ?? Response.error()));
  }
  // Everything else goes to the server as if this did not exist, such as all of `/api/`.
});

self.addEventListener("push", (event) => event.waitUntil(notify(event.data)));

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(open(placeIn(Object(event.notification.data).target)));
});

/**
 * Shows something for every message, or the browser shows a text of its own, and may end the
 * subscription. Only a decision is left out while the user looks at the page, which shows it itself.
 */
async function notify(data: PushMessageData | null) {
  let content: Record<string, unknown> = {};
  try {
    content = Object(data?.json());
  } catch {
    // The text below says enough.
  }
  const { title, text, target, is_decision: isDecision } = content;
  if (isDecision === true && !isApple && (await isSeen())) return;
  const place = placeIn(target);
  // TypeScript does not know `renotify` yet.
  const options: NotificationOptions & { renotify: boolean } = {
    body: typeof text === "string" ? text : "",
    icon: "/icon-192.png",
    badge: "/monochrome-512.png",
    // The same thing is not listed twice, but the phone still makes itself heard.
    tag: place,
    renotify: true,
    // `tidy.ts` in the page reads it.
    data: { target: place, at: Date.now() },
  };
  await self.registration.showNotification(
    typeof title === "string" && title ? title : "Choreographer needs a look",
    options,
  );
}

const findPages = () => self.clients.matchAll({ type: "window", includeUncontrolled: true });

async function isSeen(): Promise<boolean> {
  return (await findPages()).some((page) => page.visibilityState === "visible");
}

/** The page with this ID if it is still there, or the one that the user has used last. */
async function findPage(id?: string): Promise<WindowClient | undefined> {
  const pages = await findPages();
  return pages.find((page) => page.id === id)
    ?? pages.find((page) => page.focused)
    ?? pages.find((page) => page.visibilityState === "visible")
    ?? pages[0];
}

/** Leads the open page to this place, or opens one there. */
async function open(place: string) {
  const page = await findPage();
  try {
    if (page) {
      await page.focus();
      return await lead(page.id, place);
    }
  } catch {
    // Some browsers do not allow it. Then another one is better than nothing.
  }
  await self.clients.openWindow(place);
}

/**
 * Tells the page until it has heard it, because it can just be loading itself again. It is then
 * another one for the browser. A page that sleeps hears it when it wakes up.
 */
async function lead(page: string, target: string) {
  const tap = { type: "tap", id: crypto.randomUUID(), target };
  for (let count = 0; count < TRIES; count += 1) {
    if (await hears(await findPage(page), tap)) return;
  }
}

function hears(page: WindowClient | undefined, message: unknown): Promise<boolean> {
  return new Promise((resolve) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => resolve(true);
    setTimeout(() => resolve(false), ANSWER);
    page?.postMessage(message, [port2]);
  });
}

/** Only a place in our page, and never another address. */
function placeIn(target: unknown): string {
  const { origin } = self.location;
  if (typeof target !== "string" || !URL.canParse(target, origin)) return "/";
  const address = new URL(target, origin);
  return address.origin === origin && address.pathname === "/" ? `/${address.hash}` : "/";
}

async function copyFiles() {
  const copies = await Promise.all(
    ["/", LOGO, ...FONTS, ...FILES].map(async (path) => {
      const response = await fetch(path, { cache: "no-store" });
      if (!response.ok) throw new Error(`the server answered ${response.status}`);
      if (path === LOGO || FONTS.includes(path)) return [path, response] as const;
      if (path !== "/") return [path + COPY, response] as const;
      const page = FILES.reduce(
        (page, file) => page.replace(`"${file}"`, `"${file}${COPY}"`),
        await response.text(),
      );
      // With the headers, because they protect the page.
      return [path, new Response(page, { headers: response.headers })] as const;
    }),
  );
  const cache = await caches.open(NAME);
  await Promise.all(copies.map(([path, response]) => cache.put(path, response)));
  await self.skipWaiting();
}

async function copyOf(path: string): Promise<Response | undefined> {
  return (await caches.open(NAME)).match(path);
}

async function load(request: Request, path: string): Promise<Response> {
  const answer = await ask(request);
  if (answer && !NOT_REACHED.includes(answer.status)) return answer;
  return (await copyOf(path)) ?? answer ?? Response.error();
}

async function ask(request: Request): Promise<Response | undefined> {
  const patience = new AbortController();
  // Only until the answer begins, or this would cut it off.
  const timer = setTimeout(() => patience.abort(), PATIENCE);
  try {
    return await fetch(request, { signal: patience.signal });
  } catch {
    return undefined;
  } finally {
    clearTimeout(timer);
  }
}
