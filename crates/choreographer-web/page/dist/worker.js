"use strict";
(() => {
  // worker/worker.ts
  var NAME = "page";
  var COPY = "?copy";
  var FILES = ["/app.js", "/app.css"];
  var PATIENCE = 6e3;
  var NOT_REACHED = [502, 504];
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
  });
  self.addEventListener("push", (event) => event.waitUntil(notify(event.data)));
  self.addEventListener("notificationclick", (event) => {
    event.notification.close();
    event.waitUntil(show(event.notification.data));
  });
  async function notify(data) {
    let content = {};
    try {
      content = Object(data?.json());
    } catch {
    }
    const { title, text, target } = content;
    await self.registration.showNotification(
      typeof title === "string" && title ? title : "Choreographer needs a look",
      {
        body: typeof text === "string" ? text : "",
        icon: "/icon-192.png",
        badge: "/monochrome-512.png",
        data: target
      }
    );
  }
  async function show(target) {
    const pages = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    const page = pages.find((page2) => page2.visibilityState === "visible") ?? pages[0];
    try {
      if (page) return void await page.focus();
    } catch {
    }
    await self.clients.openWindow(placeIn(target));
  }
  function placeIn(target) {
    const { origin } = self.location;
    if (typeof target !== "string" || !URL.canParse(target, origin)) return "/";
    const address = new URL(target, origin);
    return address.origin === origin && address.pathname === "/" ? `/${address.hash}` : "/";
  }
  async function copyFiles() {
    const copies = await Promise.all(
      ["/", ...FILES].map(async (path) => {
        const response = await fetch(path, { cache: "no-store" });
        if (!response.ok) throw new Error(`the server answered ${response.status}`);
        if (path !== "/") return [path + COPY, response];
        const page = FILES.reduce(
          (page2, file) => page2.replace(`"${file}"`, `"${file}${COPY}"`),
          await response.text()
        );
        return [path, new Response(page, { headers: response.headers })];
      })
    );
    const cache = await caches.open(NAME);
    await Promise.all(copies.map(([path, response]) => cache.put(path, response)));
    await self.skipWaiting();
  }
  async function copyOf(path) {
    return (await caches.open(NAME)).match(path);
  }
  async function open(request) {
    const answer = await ask(request);
    if (answer && !NOT_REACHED.includes(answer.status)) return answer;
    return await copyOf("/") ?? answer ?? Response.error();
  }
  async function ask(request) {
    const patience = new AbortController();
    const timer = setTimeout(() => patience.abort(), PATIENCE);
    try {
      return await fetch(request, { signal: patience.signal });
    } catch {
      return void 0;
    } finally {
      clearTimeout(timer);
    }
  }
})();
