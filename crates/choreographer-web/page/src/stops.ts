// Finds stops on the map, to show where something is and what has changed. `map.tsx` draws them,
// with these attributes:
// - `data-stop`: its key
// - `data-work`, `data-proposal`: what it is about
// - `data-disc`: the part that moves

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

/** Scrolls to the first of these stops, and marks all of them for a moment. */
function show(map: HTMLElement, shown: HTMLElement[]) {
  for (const mark of marks) mark.cancel();
  marks = [];
  const [first] = shown;
  if (!first) return;
  const place = first.getBoundingClientRect();
  const free = map.clientHeight - place.height;
  map.scrollTo({
    top: map.scrollTop + place.top - map.getBoundingClientRect().top - Math.max(0, free / 3),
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
