// What only the page itself knows, such as how far the user has scrolled. It is kept when the page
// loads itself again for a new version, see `latest.ts`. Texts of the user are in `drafts.ts`.

import type { RefObject } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import { isCopy } from "./worker";

const KEPT = "kept";

/** From before. Each is only used once. */
const before = take();
/** What says how it is now, by name. */
const keepers = new Map<string, () => unknown>();

function take(): Map<string, unknown> {
  // The real page still needs it after the copy.
  const text = isCopy ? null : sessionStorage.getItem(KEPT);
  if (text === null) return new Map();
  sessionStorage.removeItem(KEPT);
  return new Map(Object.entries(JSON.parse(text)));
}

/** Returns whether there was room for it. */
export function keepAll(): boolean {
  try {
    const now = Object.fromEntries([...keepers].map(([name, keeper]) => [name, keeper()]));
    sessionStorage.setItem(KEPT, JSON.stringify(now));
    return true;
  } catch {
    return false;
  }
}

function takeOne<Value>(name: string): Value | undefined {
  const value = before.get(name) as Value | undefined;
  before.delete(name);
  return value;
}

function useKeeper(name: string, now: () => unknown) {
  const newest = useRef(now);
  newest.current = now;
  useLayoutEffect(() => {
    const keeper = () => newest.current();
    keepers.set(name, keeper);
    return () => void (keepers.get(name) === keeper && keepers.delete(name));
  }, [name]);
}

/** Like `useState`, for something that fits into JSON. The name has to be the only one like it. */
export function useKeptState<Value>(name: string, first: () => Value) {
  const state = useState(() => takeOne<Value>(name) ?? first());
  useKeeper(name, () => state[0]);
  return state;
}

type Scrolled = { top: number; open: string[] };

/** Those that nothing but the browser keeps open. */
const foldsIn = (element: Element) => [...element.querySelectorAll("details")];

/** The same after loading again, as long as the text is the same. */
function nameOf(fold: Element): string {
  const line = fold.querySelector("summary");
  return line?.dataset.stop ?? line?.textContent ?? "";
}

/** Keeps how far this element is scrolled, and which folds in it are open, while `isWanted`. */
export function useKeptScroll(ref: RefObject<HTMLElement | null>, name: string, isWanted = () => true) {
  useKeeper(name, (): Scrolled | undefined => {
    const element = ref.current;
    if (!element || !isWanted()) return undefined;
    const open = foldsIn(element).filter((fold) => fold.open).map(nameOf);
    return { top: element.scrollTop, open };
  });
  useLayoutEffect(() => {
    const scrolled = takeOne<Scrolled>(name);
    if (scrolled && ref.current) return restore(ref.current, scrolled);
  }, [name]);
}

/** Most of the content arrives later, so this goes on until all is as before, or the user does something. */
function restore(element: HTMLElement, { top, open }: Scrolled): () => void {
  const closed = [...open];
  /** Folds that have not said yet that they are open. */
  let opening = 0;
  let isOver = false;
  const update = () => {
    for (const fold of foldsIn(element)) {
      const index = fold.open ? -1 : closed.indexOf(nameOf(fold));
      if (index < 0) continue;
      closed.splice(index, 1);
      opening += 1;
      // What hears this can scroll, such as `uncover` in `stops.ts`, and heard it before us.
      fold.addEventListener("toggle", () => {
        opening -= 1;
        if (!isOver) update();
      }, { once: true });
      fold.open = true;
    }
    element.scrollTop = top;
    if (closed.length === 0 && opening === 0 && Math.abs(element.scrollTop - top) < 2) stop();
  };
  const watcher = new MutationObserver(update);
  const events = ["pointerdown", "wheel", "keydown"];
  const stop = () => {
    isOver = true;
    watcher.disconnect();
    for (const event of events) removeEventListener(event, stop, true);
  };
  watcher.observe(element, { childList: true, subtree: true });
  for (const event of events) addEventListener(event, stop, true);
  update();
  return stop;
}
