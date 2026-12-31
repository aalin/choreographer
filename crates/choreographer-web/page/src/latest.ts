// Moves the page to the version of the server by itself. A page can stay open for days, and the
// server names its version in each answer. The page loads itself again once nothing is in the way.

import { keepAll } from "./kept";
import { isCopy } from "./worker";

/** The same as in `server.rs`. */
const HEADER = "Page-Version";
/** The versions for which this tab has loaded the page again, without getting them. */
const TRIED = "tried versions";
/** The click of a tap comes after the finger has left, and can start something that is in the way. */
const SETTLED = 300;
/** Scrolling goes on without the finger. After this time without it, it rests. */
const QUIET = 200;
const TEXT_FIELDS = "textarea, input:not([type=radio], [type=checkbox])";

/** The server fills it in when it sends the page. */
const own = document.querySelector<HTMLMetaElement>('meta[name="version"]')?.content;
/** The version of the server, if it is another one. */
let wanted: string | undefined;
let isLoading = false;
let timer: number | undefined;
/** How much is in the way. */
let holds = 0;
/** The field that had the focus when the user left the app, until they go on writing there. */
let left: Element | null = null;

function readTried(): string[] {
  return JSON.parse(sessionStorage.getItem(TRIED) ?? "[]");
}

function forgetTried(version: string) {
  // This never needs more room than before.
  sessionStorage.setItem(TRIED, JSON.stringify(readTried().filter((one) => one !== version)));
}

// The copy says that the server was gone, and not that it had no other version.
if (isCopy) sessionStorage.removeItem(TRIED);
else if (own && readTried().includes(own)) forgetTried(own);

/** Compares the version of any answer, before its body is read: that may have changed. */
export function compareVersion({ headers }: Response) {
  const version = headers.get(HEADER);
  // Something else has answered, such as Tailscale.
  if (!version || !own) return;
  wanted = version === own ? undefined : version;
  loadSoon();
}

/** Keeps the page from loading again until the result is called. */
export function hold(): () => void {
  holds += 1;
  stopLoading();
  let isOver = false;
  return () => {
    if (isOver) return;
    isOver = true;
    holds -= 1;
    loadSoon();
  };
}

/** What the user writes is stored, but the field and the keyboard would be gone. */
function isWriting(): boolean {
  const field = document.activeElement;
  return !!field?.matches(TEXT_FIELDS) && field !== left && (field as HTMLInputElement).value !== "";
}

function loadSoon() {
  if (!wanted) return;
  clearTimeout(timer);
  timer = setTimeout(load, SETTLED);
}

function load() {
  if (!wanted || isLoading || holds > 0 || isWriting()) return;
  const tried = readTried();
  if (tried.includes(wanted) || !keepAll()) return;
  try {
    sessionStorage.setItem(TRIED, JSON.stringify([...tried, wanted]));
  } catch {
    // The storage is full. Without this, the page could load again without end.
    return;
  }
  isLoading = true;
  location.reload();
}

/** The new page can take seconds to arrive, and the user can go on with this one until then. */
function stopLoading() {
  if (!isLoading) return;
  isLoading = false;
  window.stop();
  if (wanted) forgetTried(wanted);
}

/** Watches what the user does. The rest calls `hold`. */
export function watchUser() {
  const passive = { capture: true, passive: true };
  let finger: (() => void) | undefined;
  addEventListener("touchstart", ({ target }) => {
    finger ??= hold();
    // Here, because the page can replace the element meanwhile.
    const over = ({ touches }: Event & { touches?: TouchList }) => {
      target?.removeEventListener("touchend", over);
      target?.removeEventListener("touchcancel", over);
      if (touches?.length) return;
      finger?.();
      finger = undefined;
    };
    target?.addEventListener("touchend", over);
    target?.addEventListener("touchcancel", over);
  }, passive);

  let scrolling: (() => void) | undefined;
  let resting: number | undefined;
  addEventListener("scroll", () => {
    scrolling ??= hold();
    clearTimeout(resting);
    resting = setTimeout(() => {
      scrolling?.();
      scrolling = undefined;
    }, QUIET);
  }, passive);

  addEventListener("input", () => {
    left = null;
    stopLoading();
    loadSoon();
  }, passive);
  addEventListener("pointerdown", ({ target }) => {
    if (target === left) left = null;
  }, passive);
  addEventListener("focusout", loadSoon, passive);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") left = document.activeElement;
    loadSoon();
  });
}
