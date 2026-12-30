// What is shown: the list, a project, or something in a project. It is in the address, so that
// loading the page again leads to it. Each one is an entry in the history, so that the back gesture
// leaves it. A new kind of sheet needs a field in `Route` here, and its place in `project.tsx`.

import { useEffect, useState } from "preact/hooks";
import type { AssignmentId, ProjectId, QuestionId } from "./types";

/** A question of the planner, or of the worker on `work`. */
export type QuestionPlace = { work: AssignmentId | null; id: QuestionId };

export type Route = { project?: ProjectId; question?: QuestionPlace };

const CHANGED = "route-changed";

function current(): Route {
  const parts = new URLSearchParams(location.hash.slice(1));
  const number = (name: string) => {
    const text = parts.get(name) ?? "";
    return /^\d{1,15}$/.test(text) ? Number(text) : undefined;
  };
  const project = number("project");
  const id = number("question");
  if (project === undefined || id === undefined) return { project };
  const work = number("work");
  // Otherwise a damaged address could lead to a question of somebody else.
  if (parts.has("work") && work === undefined) return { project };
  return { project, question: { work: work ?? null, id } };
}

/** Whether the page was just loaded, or the browser has moved it with the back gesture. */
let isInPlace = true;
/** The browser takes a moment to go back, and a second tap would go one more. */
let isGoingBack = false;

/** Whether the last change of the route is shown with a movement. */
export function mayMove(): boolean {
  return !isInPlace;
}

/**
 * A page that is opened with the address of something, such as from a link, gets what is above it in
 * the history. So going back always leaves only one thing.
 */
function addAbove() {
  const { project, question } = current();
  if (project === undefined || history.state) return;
  history.replaceState(null, "", addressOf({}));
  history.pushState({ isFromAbove: true }, "", addressOf({ project }));
  if (question) history.pushState({ isFromAbove: true }, "", addressOf({ project, question }));
}

addAbove();

export function useRoute(): Route {
  const [route, setRoute] = useState(current);
  useEffect(() => {
    const update = (event: Event) => {
      isInPlace = event instanceof PopStateEvent && event.hasUAVisualTransition;
      isGoingBack = false;
      setRoute(current());
    };
    addEventListener("popstate", update);
    addEventListener(CHANGED, update);
    return () => {
      removeEventListener("popstate", update);
      removeEventListener(CHANGED, update);
    };
  }, []);
  return route;
}

export function addressOf({ project, question }: Route): string {
  if (project === undefined) return location.pathname;
  const address = `#project=${project}`;
  if (!question) return address;
  const work = question.work === null ? "" : `&work=${question.work}`;
  return `${address}${work}&question=${question.id}`;
}

/** Goes to something below what is shown now. */
export function goTo(route: Route) {
  history.pushState({ isFromAbove: true }, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}

/** Leaves what is shown now for what is above it. */
export function goUpTo(route: Route) {
  // Otherwise the back gesture would lead here again.
  if (history.state?.isFromAbove) {
    if (!isGoingBack) history.back();
    isGoingBack = true;
    return;
  }
  history.replaceState(null, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}
