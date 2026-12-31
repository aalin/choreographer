// Shows our page if the computer cannot be reached. The browser runs this apart from the page, and
// asks it before each request.
//
// It keeps a copy of the files of the page, and nothing else. The server adds a line with their
// hash, so new files make this a new worker, which copies them again. What comes from the copy has
// `?copy` in its address. So files of two versions never meet, and the page knows what it is.

// It is a script of its own, but without this, TypeScript takes it for a part of the page.
export {};
declare const self: ServiceWorkerGlobalScope;

const NAME = "page";
const COPY = "?copy";
const FILES = ["/app.js", "/app.css"];
/** Until there is an answer. The page tries again, so a slow connection only takes longer. `unreached.tsx` waits for less. */
const PATIENCE = 6_000;
/** Tailscale answers with these if our server does not run. We never send them ourselves. */
const NOT_REACHED = [502, 504];

self.addEventListener("install", (event) => event.waitUntil(copyFiles()));

self.addEventListener("fetch", (event) => {
  const { method, mode, url } = event.request;
  const { origin, pathname, search } = new URL(url);
  if (method !== "GET" || origin !== self.location.origin) return;
  if (mode === "navigate" && pathname === "/" && search === "") {
    event.respondWith(open(event.request));
  } else if (search === COPY && FILES.includes(pathname)) {
    event.respondWith(copyOf(pathname + COPY).then((copy) => copy ?? Response.error()));
  }
  // Everything else goes to the server as if this did not exist, such as all of `/api/`.
});

async function copyFiles() {
  const copies = await Promise.all(
    ["/", ...FILES].map(async (path) => {
      const response = await fetch(path, { cache: "no-store" });
      if (!response.ok) throw new Error(`the server answered ${response.status}`);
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

async function open(request: Request): Promise<Response> {
  const answer = await ask(request);
  if (answer && !NOT_REACHED.includes(answer.status)) return answer;
  return (await copyOf("/")) ?? answer ?? Response.error();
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
