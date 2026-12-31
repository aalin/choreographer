// What is shown: the list, a project, or something in a project. It is in the address, so that
// loading the page again leads to it. Each one is an entry in the history, so that the back gesture
// leaves it. A new kind of sheet needs a field in `Route` here, and its place in `project.tsx`.

import { useEffect, useState } from "preact/hooks";
import { addressOf, entriesBelow, entriesOf, routeOf, wayTo } from "./history";
import { hold } from "./latest";
import type { AssignmentId, ImageId, ProjectId, ProposalId, QuestionId, TaskId } from "./types";

/** A question of the planner, or of the worker on `work`. */
export type QuestionPlace = { work: AssignmentId | null; id: QuestionId };

/** One version of what the worker on `work` wants to do. */
export type ApproachPlace = { work: AssignmentId; version: number };

/** Other views of the plan, in the place of the list. */
export type ViewName = "board" | "graph";

export type Route = {
  project?: ProjectId;
  /** The place is the conversation with the planner, and not the plan. */
  isPlanner?: true;
  /** The place is the files: one of them, or their tree with a folder that is open. */
  isFiles?: true;
  folder?: string;
  file?: string;
  /** How the plan is shown, if not as a list. For the other places, it is what the plan goes on with. */
  view?: ViewName;
  question?: QuestionPlace;
  proposal?: ProposalId;
  approach?: ApproachPlace;
  /** Finished work. */
  review?: AssignmentId;
  /** Failed work. */
  failure?: AssignmentId;
  /** The details of a task. */
  task?: TaskId;
  /** What is left of the limits, and what was used. */
  usage?: true;
  /** An image of the conversation, over the whole screen. */
  image?: ImageId;
  /** The same for an image of the repository, by its path. It is above the files. */
  picture?: string;
  /** The same for an image of the message that is not sent yet, by its key. */
  unsent?: string;
  /** The file of an image that an agent opened. It is above the place or the sheet that shows it. */
  seen?: string;
};

export { addressOf };

const CHANGED = "route-changed";

const current = () => routeOf(location.hash.slice(1));

/** Whether the page was just loaded, or the browser has moved it with the back gesture. */
let isInPlace = true;
/** The browser takes a moment to go back, and a second tap would go one more. */
let isGoingBack = false;
let hasGoneBack = () => {};
/** The place to go to after that, if the user has changed it again meanwhile. */
let next: Route | undefined;
/** Whether the page hears where the browser goes. Before that, it goes nowhere. */
let isListening = false;

/** Whether the last change of the route is shown with a movement. */
export function mayMove(): boolean {
  return !isInPlace;
}

/**
 * A page that is opened with the address of something, such as from a link, gets what is above it in
 * the history. So going back always leaves only one thing.
 */
function addAbove() {
  const route = current();
  if (route.project === undefined || history.state) return;
  const [first, ...others] = entriesOf(route);
  history.replaceState(null, "", first);
  for (const address of others) history.pushState({ isFromAbove: true }, "", address);
}

addAbove();

export function useRoute(): Route {
  const [route, setRoute] = useState(current);
  useEffect(() => {
    const update = (event: Event) => {
      isInPlace = event instanceof PopStateEvent && event.hasUAVisualTransition;
      isGoingBack = false;
      hasGoneBack();
      setRoute(current());
      goToNext();
    };
    addEventListener("popstate", update);
    addEventListener(CHANGED, update);
    isListening = true;
    goToNext();
    return () => {
      isListening = false;
      removeEventListener("popstate", update);
      removeEventListener(CHANGED, update);
    };
  }, []);
  return route;
}

function goToNext() {
  const after = next;
  next = undefined;
  if (after) goBeside(after);
}

/** What an entry knows about itself. */
type Entry = {
  /** The page has made it, below another one. */
  isFromAbove: true;
  /** The entries before its place, if that was opened from another one, see `goAside`. */
  above?: string[];
};

const entry = () => history.state as Entry | null;

/** The entries that lead to what is shown now. */
function entriesNow(): string[] {
  const from = current();
  if (!entry()?.isFromAbove) return [addressOf(from)];
  const above = entry()?.above;
  return above ? entriesBelow(above, from) : entriesOf(from);
}

/** Goes to something below what is shown now. */
export function goTo(route: Route) {
  // What is above the planner or the files does not know how the plan is shown.
  const place = route.isPlanner || route.isFiles ? { ...route, view: current().view } : route;
  history.pushState({ isFromAbove: true, above: entry()?.above } satisfies Entry, "", addressOf(place));
  dispatchEvent(new Event(CHANGED));
}

/** Goes to another place, so that going back leads here again. `goBeside` would leave this one. */
export function goAside(route: Route) {
  if (isGoingBack) return;
  history.pushState({ isFromAbove: true, above: entriesNow() } satisfies Entry, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}

/** Goes to something in the place of what is shown now, so that going back leaves both. */
export function goOver(route: Route) {
  history.replaceState(history.state, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}

/** Leaves what is shown now for what is above it. */
export function goUpTo(route: Route) {
  // Otherwise the back gesture would lead here again.
  if (history.state?.isFromAbove) {
    if (isGoingBack) return;
    isGoingBack = true;
    hasGoneBack = hold();
    history.back();
    return;
  }
  history.replaceState(null, "", addressOf(route));
  dispatchEvent(new Event(CHANGED));
}

/**
 * Changes to another place, see `places.tsx`, or to another view of the plan. What is above both
 * stays in the history, and nothing else, so it does not grow. See `entriesOf`.
 */
export function goBeside(route: Route) {
  if (isGoingBack || !isListening) {
    next = route;
    return;
  }
  const from = current();
  if (addressOf(route) === addressOf(from)) return;
  const { back, over, below } = wayTo(entriesNow(), entriesOf(route));
  if (back > 0) {
    isGoingBack = true;
    hasGoneBack = hold();
    // What is left to do follows when the browser is there.
    next = route;
    history.go(-back);
    return;
  }
  if (over !== undefined) history.replaceState(history.state, "", over);
  for (const address of below) history.pushState({ isFromAbove: true }, "", address);
  dispatchEvent(new Event(CHANGED));
}
