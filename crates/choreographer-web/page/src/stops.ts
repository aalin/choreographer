// Finds stops on the map, to show where something is and what has changed. `map.tsx` draws them,
// with these attributes:
// - `data-stop`: its key
// - `data-work`, `data-proposal`: what it is about
// - `data-disc`: the part that moves
// - `data-heading`: the heading of its section, which sticks to the top

import type { RefObject } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import type { About, Item, Section, TaskId } from "./types";

const EASE = "cubic-bezier(0.22, 0.9, 0.24, 1)";
/** The marks of what was shown last. */
let marks: Animation[] = [];

const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

function find(about: About): string | undefined {
  switch (about.type) {
    case "proposal":
      return `[data-proposal="${about.id}"]`;
    case "question":
      // The planner has no stop.
      return about.work === null ? undefined : `[data-work="${about.work}"]`;
    case "idea":
      return undefined;
    default:
      return `[data-work="${about.id}"]`;
  }
}

/** Shows the stop that a decision is about. */
export function showStop(map: HTMLElement, about: About) {
  const what = find(about);
  const found = what === undefined ? [] : [...map.querySelectorAll<HTMLElement>(what)];
  // Finished ones stay folded, so their common stop is shown.
  const stops = found.map((stop) => stop.closest("details:not([open])")?.querySelector("summary") ?? stop);
  // Work on a group is at the first of its tasks, but a proposal can add several.
  show(map, about.type === "proposal" ? stops : stops.slice(0, 1));
}

/** Shows the stop of a task that is not finished. */
export function showTask(map: HTMLElement, task: TaskId) {
  show(map, [...map.querySelectorAll<HTMLElement>(`[data-stop="${keyOfTask(task)}"]`)]);
}

/** The blurred area ends so far below a heading that is stuck, in pixels. */
const BELOW_HEADING = 8;

/** The parts of the map behind the title and the tray, from `project.module.css`. */
function coveredOf(map: HTMLElement): { above: number; below: number } {
  const { scrollPaddingTop, scrollPaddingBottom } = getComputedStyle(map);
  return { above: parseFloat(scrollPaddingTop) || 0, below: parseFloat(scrollPaddingBottom) || 0 };
}

/** Where a heading would be if it did not stick. */
const topOf = (section: HTMLElement) =>
  section.getBoundingClientRect().top + parseFloat(getComputedStyle(section).paddingTop);

/** Tells the styles which heading is stuck, and whether the end of its section pushes it away. */
export function useStuck(map: RefObject<HTMLElement | null>, sections: Section[] | undefined) {
  const update = useRef(() => {});
  useLayoutEffect(() => {
    const element = map.current!;
    let shown: HTMLElement | undefined;
    let height = 0;
    update.current = () => {
      const edge = element.getBoundingClientRect().top + coveredOf(element).above;
      const all = [...element.querySelectorAll<HTMLElement>("section")];
      const section = all.filter((one) => topOf(one) < edge).at(-1);
      const heading = section?.querySelector<HTMLElement>("[data-heading]") ?? undefined;
      const now = heading ? heading.offsetHeight + BELOW_HEADING : 0;
      const isLeaving = !!heading && section!.getBoundingClientRect().bottom < edge + heading.offsetHeight - 1;
      if (now !== height) element.style.setProperty("--stuck", `${now}px`);
      if (heading !== shown) shown?.removeAttribute("data-leaving");
      heading?.toggleAttribute("data-leaving", isLeaving);
      [shown, height] = [heading, now];
    };
    const onChange = () => update.current();
    element.addEventListener("scroll", onChange, { passive: true });
    const observer = new ResizeObserver(onChange);
    observer.observe(element);
    return () => {
      element.removeEventListener("scroll", onChange);
      observer.disconnect();
    };
  }, []);
  useLayoutEffect(() => update.current(), [sections]);
}

/** Scrolls to the first of these stops, and marks all of them for a moment. */
function show(map: HTMLElement, shown: HTMLElement[]) {
  for (const mark of marks) mark.cancel();
  marks = [];
  const [first] = shown;
  if (!first) return;
  const { height } = first.getBoundingClientRect();
  const section = first.closest("section")!;
  const heading = section.querySelector<HTMLElement>("[data-heading]")!;
  const isHeading = first === heading;
  // A heading that is stuck is not at its place in the list, but its section is.
  const top = isHeading ? topOf(section) : first.getBoundingClientRect().top;
  const { above, below } = coveredOf(map);
  const free = map.clientHeight - above - below;
  const covered = isHeading ? 0 : heading.offsetHeight + BELOW_HEADING;
  map.scrollTo({
    top: map.scrollTop + top - map.getBoundingClientRect().top - above - Math.max(covered, (free - height) / 3),
    behavior: isCalm() ? "auto" : "smooth",
  });
  const look = isCalm()
    ? [{ opacity: 1 }, { opacity: 1 }]
    : [
        { opacity: 0, transform: "scale(0.7)" },
        { opacity: 1, transform: "none", offset: 0.15, easing: EASE },
        { opacity: 1, transform: "none", offset: 0.75 },
        { opacity: 0, transform: "none" },
      ];
  for (const stop of shown) {
    const disc = stop.querySelector("[data-disc]") ?? stop;
    marks.push(disc.animate(look, { duration: 2_400, pseudoElement: "::after" }));
  }
}

/** Scrolls up to a part of a section if it is behind the heading, or further up. */
export function uncover(part: HTMLElement) {
  const section = part.closest("section")!;
  const map = section.parentElement!.parentElement!;
  const heading = section.querySelector<HTMLElement>("[data-heading]")!;
  const covered = coveredOf(map).above + heading.offsetHeight + BELOW_HEADING;
  const hidden = map.getBoundingClientRect().top + covered - part.getBoundingClientRect().top;
  if (hidden > 0) map.scrollTop -= hidden;
}

let release = () => {};

/**
 * Call it before something in the list closes. If the list gets too short for the place where the
 * user is, it keeps its height until they scroll up. Otherwise the view would jump.
 */
export function holdPlace(list: HTMLElement) {
  release();
  const map = list.parentElement!;
  const others = map.scrollHeight - list.offsetHeight;
  let held = Infinity;
  const fit = () => {
    held = Math.min(held, map.scrollTop + map.clientHeight - others);
    list.style.minHeight = `${held}px`;
  };
  const onScroll = () => {
    fit();
    const content = list.lastElementChild!.getBoundingClientRect().bottom - list.getBoundingClientRect().top;
    if (content >= held) release();
  };
  release = () => {
    map.removeEventListener("scroll", onScroll);
    list.style.minHeight = "";
  };
  fit();
  map.addEventListener("scroll", onScroll, { passive: true });
}

const keyOfTask = (task: TaskId) => `task ${task}`;
export const keyOf = ({ task, work }: Item) => (task === null ? `work ${work}` : keyOfTask(task));
export const keyOfFinished = ({ key }: Section) => `finished ${key}`;

/** What each stop shows. For finished tasks, it is their number. */
function looksOf(sections: Section[]): Map<string, string | number> {
  const looks = new Map<string, string | number>();
  for (const section of sections) {
    looks.set(keyOfFinished(section), section.finished.length);
    for (const item of [...section.open, ...section.finished]) looks.set(keyOf(item), item.icon);
  }
  return looks;
}

/**
 * Lets the disc of a stop move when its icon changes. What arrives first, also after the
 * connection was lost, is no change.
 */
export function useChanges(map: RefObject<HTMLElement | null>, sections: Section[] | undefined, isCurrent: boolean) {
  const seen = useRef<{ sections: Section[] | undefined; looks?: Map<string, string | number> }>({ sections });
  useLayoutEffect(() => {
    // From before the connection was there. The server sends all of it again.
    if (!isCurrent || !sections) {
      seen.current = { sections };
      return;
    }
    if (sections === seen.current.sections) return;
    const { looks: before } = seen.current;
    const looks = looksOf(sections);
    seen.current = { sections, looks };
    if (!before || isCalm()) return;
    for (const stop of map.current!.querySelectorAll<HTMLElement>("[data-stop]")) {
      const key = stop.dataset.stop!;
      const [old, now] = [before.get(key), looks.get(key)];
      if (old === undefined || old === now || (typeof old === "number" && old > Number(now))) continue;
      stop.querySelector("[data-disc]")?.animate([{ transform: "scale(2.1)" }, { transform: "none" }], {
        duration: 600,
        easing: EASE,
      });
    }
  }, [sections, isCurrent]);
}
