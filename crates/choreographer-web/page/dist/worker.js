"use strict";
(() => {
  // worker/worker.ts
  var NAME = "page";
  var COPY = "?copy";
  var FILES = ["/app.js", "/app.css"];
  var LOGO = "/icon-192.png";
  var FONTS = ["/inter-latin.woff2", "/jetbrains-mono-latin.woff2"];
  var PATIENCE = 6e3;
  var NOT_REACHED = [502, 504];
  var ANSWER = 1e3;
  var TRIES = 10;
  var isApple = /AppleWebKit/.test(navigator.userAgent) && !/Chrome\//.test(navigator.userAgent);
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
  });
  self.addEventListener("push", (event) => event.waitUntil(notify(event.data)));
  self.addEventListener("notificationclick", (event) => {
    event.notification.close();
    event.waitUntil(open(placeIn(Object(event.notification.data).target)));
  });
  async function notify(data) {
    let content = {};
    try {
      content = Object(data?.json());
    } catch {
    }
    const { title, text, target, is_decision: isDecision } = content;
    if (isDecision === true && !isApple && await isSeen()) return;
    const place = placeIn(target);
    const options = {
      body: typeof text === "string" ? text : "",
      icon: "/icon-192.png",
      badge: "/monochrome-512.png",
      // The same thing is not listed twice, but the phone still makes itself heard.
      tag: place,
      renotify: true,
      // `tidy.ts` in the page reads it.
      data: { target: place, at: Date.now() }
    };
    await self.registration.showNotification(
      typeof title === "string" && title ? title : "Choreographer needs a look",
      options
    );
  }
  var findPages = () => self.clients.matchAll({ type: "window", includeUncontrolled: true });
  async function isSeen() {
    return (await findPages()).some((page) => page.visibilityState === "visible");
  }
  async function findPage(id) {
    const pages = await findPages();
    return pages.find((page) => page.id === id) ?? pages.find((page) => page.focused) ?? pages.find((page) => page.visibilityState === "visible") ?? pages[0];
  }
  async function open(place) {
    const page = await findPage();
    try {
      if (page) {
        await page.focus();
        return await lead(page.id, place);
      }
    } catch {
    }
    await self.clients.openWindow(place);
  }
  async function lead(page, target) {
    const tap = { type: "tap", id: crypto.randomUUID(), target };
    for (let count = 0; count < TRIES; count += 1) {
      if (await hears(await findPage(page), tap)) return;
    }
  }
  function hears(page, message) {
    return new Promise((resolve) => {
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = () => resolve(true);
      setTimeout(() => resolve(false), ANSWER);
      page?.postMessage(message, [port2]);
    });
  }
  function placeIn(target) {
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
        if (path === LOGO || FONTS.includes(path)) return [path, response];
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
  async function load(request, path) {
    const answer = await ask(request);
    if (answer && !NOT_REACHED.includes(answer.status)) return answer;
    return await copyOf(path) ?? answer ?? Response.error();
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
