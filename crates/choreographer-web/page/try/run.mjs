// Follows the steps of `bin/try-web`, which has made the sample and cleans up after us:
//
//   node run.mjs PROGRAM DIRECTORY PLAN [PICTURES]
//
// DIRECTORY is temporary. PLAN comes from `read.mjs`. With PICTURES, a directory, each picture goes
// there in the full resolution of the phone, and they are not joined. `bin/screenshots` uses that.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, writeFileSync } from "node:fs";
import { connect, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { checkChrome, Chrome } from "./chrome.mjs";
import { inside } from "./inside.mjs";
import { arrange, LABEL } from "./sheets.mjs";
import { ROLES } from "./steps.mjs";

/** How long a step waits for its element. */
const PATIENCE = 5_000;
/** How long nothing may move before the next step. */
const QUIET = 100;
/** After the page was loaded, its data takes a moment. */
const QUIET_AFTER_LOADING = 300;
/** Like a common phone. */
const [WIDTH, HEIGHT, RATIO] = [412, 915, 2.625];
const LONGEST = 1500;

const CODES = {
  Enter: 13, Escape: 27, Tab: 9, Backspace: 8, Delete: 46, Space: 32, Home: 36, End: 35, PageUp: 33, PageDown: 34,
  ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40,
};
const MODIFIERS = { Alt: 1, Control: 2, Meta: 4, Shift: 8 };

const [program, temp, plan, kept] = process.argv.slice(2);
const { schemes, steps } = JSON.parse(plan);

let results = kept;
const pictures = [];

function save(name, data) {
  results ??= mkdtempSync(join(tmpdir(), "try-web-results."));
  writeFileSync(join(results, name), Buffer.from(data, "base64"));
}

/** Starts the server, and returns its address and the secret of a new device. */
async function serve(started) {
  const server = spawn(program, ["web", "--port", "0"], { stdio: ["ignore", "pipe", "inherit"] });
  const exited = once(server, "exit");
  started.push(async () => {
    server.kill();
    await exited;
  });
  let text = "";
  const [address, code] = await new Promise((resolve, reject) => {
    server.on("error", reject);
    server.on("exit", () => reject(new Error(`the server has ended. ${text}`)));
    server.stdout.on("data", (data) => {
      text += data;
      const found = /(http:\/\/localhost:\d+)[^]*enter this code: (\S+)/.exec(text);
      if (found) resolve(found.slice(1));
    });
  });
  const answer = await fetch(`${address}/api/pair`, {
    method: "POST",
    headers: { Origin: address },
    body: JSON.stringify({ code }),
  });
  if (!answer.ok) throw new Error(`the server did not accept its code: ${answer.status}`);
  const { secret } = await answer.json();
  return { address, secret };
}

/**
 * Stands between Chrome and the server, so that the connection can be cut. The offline mode of Chrome
 * leaves an answer open that has begun, such as the live one of the page.
 */
class Gate {
  isOpen = true;
  #sockets = new Set();

  static async start(port, started) {
    const gate = new Gate();
    const server = createServer((socket) => {
      if (!gate.isOpen) return socket.destroy();
      const other = connect(port, "127.0.0.1");
      for (const [from, to] of [[socket, other], [other, socket]]) {
        gate.#sockets.add(from);
        from.on("error", () => {});
        from.on("close", () => {
          gate.#sockets.delete(from);
          to.destroy();
        });
        from.pipe(to);
      }
    });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    started.push(() => {
      gate.set(false);
      server.close();
    });
    gate.port = server.address().port;
    return gate;
  }

  set(isOpen) {
    this.isOpen = isOpen;
    if (!isOpen) for (const socket of this.#sockets) socket.destroy();
  }
}

/** The page in a profile of its own. */
class Page {
  /** Errors of the page, and how often each came. */
  errors = new Map();
  size = { width: WIDTH, height: HEIGHT };
  motion = "normal";
  /** The page, and its worker while there is one. */
  sessions = new Set();

  static async open(chrome, gate, address, secret, scheme) {
    const page = new Page();
    Object.assign(page, { chrome, gate, address, scheme });
    const { browserContextId } = await chrome.send("Target.createBrowserContext");
    const { targetId } = await chrome.send("Target.createTarget", { url: "about:blank", browserContextId });
    const { sessionId } = await chrome.send("Target.attachToTarget", { targetId, flatten: true });
    page.session = sessionId;
    page.browserContextId = browserContextId;
    page.stop = chrome.listen((method, params, session) => page.hear(method, params, session));
    await page.watch(sessionId);
    await page.send("Page.enable");
    await page.send("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: false, flatten: true });
    await page.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
    await page.resize();
    await page.setMedia();
    // The page keeps the secret of its device here, see `api.ts`. This file is no page, so nothing
    // starts too early.
    await page.load(`${address}/manifest.webmanifest`);
    await page.evaluate(`localStorage.setItem("secret", ${JSON.stringify(secret)})`);
    return page;
  }

  send(method, params) {
    return this.chrome.send(method, params, this.session);
  }

  async watch(session) {
    this.sessions.add(session);
    const send = (method, params) => this.chrome.send(method, params, session);
    await Promise.all([send("Runtime.enable"), send("Log.enable"), send("Network.enable")]);
  }

  hear(method, params, session) {
    if (!this.sessions.has(session)) return;
    if (method === "Target.attachedToTarget") {
      // It may have ended already.
      this.watch(params.sessionId).catch(() => this.sessions.delete(params.sessionId));
    } else if (method === "Target.detachedFromTarget") {
      this.sessions.delete(params.sessionId);
    } else if (method === "Runtime.exceptionThrown") {
      const { exception, text } = params.exceptionDetails;
      this.report(exception?.description ?? text);
    } else if (method === "Runtime.consoleAPICalled" && ["error", "assert"].includes(params.type)) {
      this.report(params.args.map((one) => one.description ?? one.value ?? one.type).join(" "));
    } else if (method === "Log.entryAdded" && params.entry.level === "error") {
      const { source, text, url } = params.entry;
      // Expected without a connection.
      if (source === "network" && !this.gate.isOpen) return;
      // Chrome looks for this by itself where a file names no icon.
      if (url === `${this.address}/favicon.ico`) return;
      // An image of an agent that is not kept any more. The page says so.
      if (url === `${this.address}/api/images/read` && / 410 /.test(text)) return;
      this.report(source === "network" && url ? `${text} (${url})` : text);
    }
  }

  report(text) {
    const short = text.replaceAll(this.address, "").trim().slice(0, 600);
    this.errors.set(short, (this.errors.get(short) ?? 0) + 1);
  }

  async evaluate(expression) {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description?.split("\n")[0] ?? exceptionDetails.text);
    return result.value;
  }

  /** Calls one of the functions of `inside.mjs`. */
  async call(name, ...values) {
    const list = values.map((value) => JSON.stringify(value) ?? "undefined").join();
    const expression = `(${inside})(${JSON.stringify(ROLES)}).${name}(${list})`;
    for (let attempt = 1; ; attempt++) {
      try {
        return await this.evaluate(expression);
      } catch (error) {
        // The page is loading itself again.
        const isGone = /context|navigated/i.test(error.message);
        if (!isGone || attempt === 20) throw error;
        await sleep(100);
      }
    }
  }

  async load(url) {
    const loaded = this.happens("Page.loadEventFired");
    const { errorText } = await this.send("Page.navigate", { url });
    if (errorText) throw new Error(errorText);
    await loaded;
  }

  happens(event) {
    let stop;
    const happened = new Promise((resolve) => {
      stop = this.chrome.listen((method, _, session) => session === this.session && method === event && resolve());
    });
    const late = sleep(15_000, undefined, { ref: false }).then(() => {
      throw new Error("the page was not loaded within 15 seconds");
    });
    const result = Promise.race([happened, late]).finally(stop);
    // It may fail while something else is waited for.
    result.catch(() => {});
    late.catch(() => {});
    return result;
  }

  settle(quiet = QUIET) {
    return this.call("settle", quiet);
  }

  resize() {
    const { width, height } = this.size;
    const isTurned = width > height;
    return this.send("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: RATIO,
      mobile: true,
      screenOrientation: { type: isTurned ? "landscapePrimary" : "portraitPrimary", angle: isTurned ? 90 : 0 },
    });
  }

  setMedia() {
    return this.send("Emulation.setEmulatedMedia", {
      features: [
        { name: "prefers-color-scheme", value: this.scheme },
        { name: "prefers-reduced-motion", value: this.motion === "reduced" ? "reduce" : "no-preference" },
      ],
    });
  }

  /** Asks until there is an answer, or fails after `patience` ms. */
  async until(ask, patience, problem) {
    const end = Date.now() + patience;
    for (;;) {
      const answer = await ask();
      if (answer) return answer;
      if (Date.now() > end) throw new Error(problem);
      await sleep(50);
    }
  }

  /** Waits for an element, and says where it is. */
  async place(element) {
    let place;
    const isFree = async () => {
      place = await this.call("place", element);
      return place && !place.above;
    };
    const problem = () => (place ? `${place.name} cannot be touched: ${place.above}` : "it was not found");
    await this.until(isFree, PATIENCE, "").catch((error) => {
      throw error.message === "" ? new Error(problem()) : error;
    });
    return place;
  }

  async middle(element) {
    const { x, y, width, height } = await this.place(element);
    return [x + width / 2, y + height / 2];
  }

  touch(type, x, y) {
    return this.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
  }

  async picture(name, element) {
    const clip = element ? await this.place(element) : { x: 0, y: 0, ...this.size };
    const { x, y, width, height } = clip;
    const ratio = kept ? RATIO : Math.min(RATIO, LONGEST / Math.max(width, height));
    const { data } = await this.send("Page.captureScreenshot", { clip: { x, y, width, height, scale: ratio / RATIO } });
    const number = pictures.filter((one) => one.group === this.start).length + 1;
    const label = `${this.start}-${number}${name ? `-${name}` : ""}`;
    save(`${label}.png`, data);
    pictures.push({ label, data, width, height, group: this.start });
    console.log(`${label}.png  ${Math.round(width * ratio)}x${Math.round(height * ratio)}`);
  }

  async close() {
    this.stop();
    await this.chrome.send("Target.disposeBrowserContext", { browserContextId: this.browserContextId });
  }
}

/** What each step does. The next one begins when nothing moves any more. */
const DO = {
  async open(page, { place }) {
    // Otherwise nothing is loaded if only the part behind # changes.
    await page.load("about:blank");
    await page.load(`${page.address}/${place}`);
    await page.settle(QUIET_AFTER_LOADING);
  },
  async reload(page) {
    const loaded = page.happens("Page.loadEventFired");
    await page.send("Page.reload");
    await loaded;
    await page.settle(QUIET_AFTER_LOADING);
  },
  async back(page) {
    const { currentIndex, entries } = await page.send("Page.getNavigationHistory");
    const before = entries[currentIndex - 1];
    if (!before?.url.startsWith(`${page.address}/`) || before.url.endsWith(".webmanifest")) {
      throw new Error("there is nothing to go back to in the page");
    }
    await page.send("Page.navigateToHistoryEntry", { entryId: before.id });
    await page.settle();
  },
  async tap(page, { element }) {
    await page.touch("touchStart", ...(await page.middle(element)));
    await page.touch("touchEnd");
    await page.settle();
  },
  async press(page, { element, ms }) {
    await page.touch("touchStart", ...(await page.middle(element)));
    await sleep(ms);
    await page.touch("touchEnd");
    await page.settle();
  },
  async swipe(page, { direction, distance, speed, element, from }) {
    const { width, height } = page.size;
    const [x, y] = from ?? (element ? await page.middle(element) : [width / 2, height / 2]);
    const [right, down] = { left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1] }[direction];
    const length = distance ?? (right ? width : height) / 2;
    const time = (length / speed) * 1000;
    await page.touch("touchStart", x, y);
    const begin = performance.now();
    for (let part = 0; part < 1; ) {
      await sleep(8);
      part = Math.min(1, (performance.now() - begin) / time);
      await page.touch("touchMove", x + right * length * part, y + down * length * part);
    }
    await page.touch("touchEnd");
    await page.settle();
  },
  async scroll(page, { to, direction, distance, element }) {
    if (to) {
      await page.until(() => page.call("scrollTo", to), PATIENCE, "it was not found");
    } else {
      if (element) await page.until(() => page.call("count", element), PATIENCE, "it was not found");
      const problem = await page.call("scroll", element, direction, distance);
      if (problem) throw new Error(problem);
    }
    await page.settle();
  },
  async type(page, { text }) {
    if (!(await page.call("hasField"))) throw new Error("no field has the focus. Tap one first");
    await page.send("Input.insertText", { text });
    await page.settle();
  },
  async key(page, { key, modifiers }) {
    const character = key === "Space" ? " " : [...key].length === 1 ? key : undefined;
    const isCommand = modifiers.some((one) => one !== "Shift");
    const text = isCommand ? undefined : key === "Enter" ? "\r" : character;
    const event = {
      key: character ?? key,
      code: /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : /^\d$/.test(key) ? `Digit${key}` : key in CODES ? key : "",
      windowsVirtualKeyCode: CODES[key] ?? key.toUpperCase().charCodeAt(0),
      modifiers: modifiers.reduce((sum, one) => sum + MODIFIERS[one], 0),
    };
    // On a Mac, the system does this for a browser with a window.
    const commands = key === "a" && modifiers.join() === "Meta" ? ["selectAll"] : [];
    await page.send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text, commands, ...event });
    await page.send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
    await page.settle();
  },
  async wait(page, { isGone, element, seconds }) {
    const isThere = async () => (await page.call("count", element)) >= (element.nth ?? 1);
    const problem = isGone ? `it was still there after ${seconds} seconds` : `it did not appear within ${seconds} seconds`;
    await page.until(async () => (await isThere()) !== isGone, seconds * 1000, problem);
    await page.settle();
  },
  pause: (_, { ms }) => sleep(ms),
  picture: (page, { name, element }) => page.picture(name, element),
  async measure(page, { element, properties }) {
    const isThere = async () => (await page.call("count", element)) >= (element.nth ?? 1);
    await page.until(isThere, PATIENCE, "it was not found");
    const { measured, count } = await page.call("measure", element, properties);
    for (const { name, place, styles } of measured) {
      const [x, y, width, height] = place;
      console.log(`${name}  x ${x}, y ${y}, ${width} x ${height}${styles.map((style) => `, ${style}`).join("")}`);
    }
    if (!element.nth && count > measured.length) console.log(`(${count - measured.length} more)`);
  },
  async list(page) {
    for (const name of await page.call("list")) console.log(`  ${name}`);
  },
  async size(page, { width, height }) {
    page.size = { width, height };
    await page.resize();
    await page.settle();
  },
  async scheme(page, { scheme }) {
    page.scheme = scheme;
    await page.setMedia();
    await page.settle();
  },
  async motion(page, { motion }) {
    page.motion = motion;
    await page.setMedia();
  },
  async connection(page, { isOn }) {
    page.gate.set(isOn);
    await page.settle();
  },
};

/** Follows all steps in one scheme. Returns whether everything was right. */
async function follow(page) {
  for (const step of steps) {
    try {
      await DO[step.step](page, step);
    } catch (error) {
      if (page.chrome.hasEnded || isInterrupted) throw error;
      console.log(`FAILED  line ${step.line}: ${step.source}\n  ${error.message}`);
      // To see why, without another run.
      const names = await page.call("list").catch(() => []);
      if (names.length > 0) console.log(`  On the screen: ${names.slice(0, 25).join(", ")}`);
      await page.picture("failed").catch(() => {});
      return false;
    }
  }
  return true;
}

/** Joins all pictures, with their names above them. */
async function joinPictures(chrome) {
  const { targetId } = await chrome.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await chrome.send("Target.attachToTarget", { targetId, flatten: true });
  const sheets = arrange(pictures);
  for (const [number, { width, height, places }] of sheets.entries()) {
    const parts = places.map(({ index, left, top, width, height }) => {
      const { label, data } = pictures[index];
      return `<p style="left:${left}px;top:${top}px">${label}</p>
        <img style="left:${left}px;top:${top + LABEL}px" width="${width}" height="${height}" src="data:image/png;base64,${data}">`;
    });
    const html = `<!doctype html><style>
      body { background: #888; margin: 0 }
      p, img { position: absolute; margin: 0 }
      p { font: bold 14px/20px system-ui; color: #fff; white-space: nowrap }
    </style>${parts.join("")}`;
    const send = (method, params) => chrome.send(method, params, sessionId);
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    const { frameTree } = await send("Page.getFrameTree");
    await send("Page.setDocumentContent", { frameId: frameTree.frame.id, html });
    await send("Runtime.evaluate", {
      expression: "Promise.all([...document.images].map((image) => image.decode()))",
      awaitPromise: true,
    });
    const { data } = await send("Page.captureScreenshot");
    const name = sheets.length === 1 ? "all.png" : `all-${number + 1}.png`;
    save(name, data);
    console.log(`${name}  ${width}x${height}, ${places.length} pictures joined`);
  }
}

async function run(started) {
  const { address, secret } = await serve(started);
  const { port } = new URL(address);
  const gate = await Gate.start(port, started);
  // The page keeps its address, which the server checks. Nothing else can be reached.
  const chrome = new Chrome(temp, `MAP localhost:${port} 127.0.0.1:${gate.port}, MAP * ~NOTFOUND`);
  started.push(() => chrome.close());
  let isRight = true;
  for (const scheme of schemes) {
    gate.set(true);
    const page = await Page.open(chrome, gate, address, secret, scheme);
    page.start = scheme;
    if (schemes.length > 1) console.log(`-- ${scheme}`);
    const isDone = await follow(page);
    for (const [error, count] of page.errors) {
      console.log(`ERROR of the page${count > 1 ? ` (${count} times)` : ""}: ${error}`);
    }
    isRight &&= isDone && page.errors.size === 0;
    if (!isDone) break;
    await page.close();
  }
  if (!kept && pictures.length > 1) await joinPictures(chrome);
  return isRight;
}

/** Each ends something that we have started. */
const started = [];
let isInterrupted = false;
const interrupted = new Promise((_, reject) => {
  for (const signal of ["SIGHUP", "SIGINT", "SIGTERM"]) {
    process.on(signal, () => {
      isInterrupted = true;
      reject(new Error("interrupted"));
    });
  }
});
interrupted.catch(() => {});
let isRight = false;
try {
  checkChrome();
  isRight = await Promise.race([run(started), interrupted]);
} catch (error) {
  console.error(`try-web: ${error.message}`);
}
await Promise.all(started.map((end) => end()));
if (!kept && results) console.log(`Results: ${results}`);
process.exit(isRight ? 0 : 1);
