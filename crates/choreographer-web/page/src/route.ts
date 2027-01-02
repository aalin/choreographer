// What is shown: the Inbox, a place of a project, or something above them. It is in the address, so that
// loading the page again leads to it. Each one is an entry in the history, so that the back gesture
// leaves it. A new kind of sheet needs a field in `Route` here, and its place in `project.tsx`.

import { useEffect, useState } from "preact/hooks";
import { addressOf, entriesFromInbox, entriesOf, filesPlaceOf, isItem, routeOf, wayTo } from "./history";
import { lastProject } from "./last-project";
import { hold } from "./latest";
import type { AssignmentId, IdeaId, ImageId, ProjectId, ProposalId, QuestionId, TaskId } from "./types";

/** A question of the planner, or of the worker on `work`. Above an idea, it is one of its agent. */
export type QuestionPlace = { work: AssignmentId | null; id: QuestionId };

/** One version of what the worker on `work` wants to do. */
export type ApproachPlace = { work: AssignmentId; version: number };

/** An idea, or the one that begins with the next message. */
export type IdeaPlace = IdeaId | "new";

/** What an idea has beside its conversation, or its draft at once. */
export type IdeaPart = "all" | "draft";

/** Other views of the plan, in the place of the list. */
export type ViewName = "board" | "graph";

export type Route = {
  /** Without one, the place is the Inbox. */
  project?: ProjectId;
  /** The place is the Inbox, with something of the project above it. */
  isInbox?: true;
  /** The place is the conversation with the planner, and not the plan. */
  isPlanner?: true;
  /** The place is the ideas: their list, or one of them with its conversation. */
  isIdeas?: true;
  idea?: IdeaPlace;
  /** Its questions, decisions and draft, above the conversation. */
  part?: IdeaPart;
  /** The place is the files: one of them, or their tree with a folder that is open. */
  isFiles?: true;
  folder?: string;
  file?: string;
  /** The line of the file that is marked, or the first and the last of several. */
  line?: number;
  lastLine?: number;
  /** A review has led to the file, which is shown without the changes in it. */
  isFromReview?: true;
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
  /** All projects, to switch to another one. */
  projects?: true;
  /** The decisions of connected agents. */
  decisions?: true;
  /** The question whether the planner starts fresh, above the conversation with it. */
  fresh?: true;
  /** An image of the conversation, over the whole screen. */
  image?: ImageId;
  /** The same for an image of the repository, by its path. It is above the files. */
  picture?: string;
  /** The same for an image of the message that is not sent yet, by its key. */
  unsent?: string;
  /** The file of an image that an agent opened. It is above the place or the sheet that shows it. */
  seen?: string;
};

/** What is open in the files. */
export type FilesPlace = Pick<Route, "folder" | "file" | "line" | "lastLine" | "isFromReview">;

export { addressOf, filesPlaceOf };

const CHANGED = "route-changed";

const current = () => routeOf(location.hash.slice(1));

/** Whether the page was just loaded, or the browser has moved it with the back gesture. */
let isInPlace = true;
/** The browser takes a moment to go back, and a second tap would go one more. */
let isGoingBack = false;
let hasGoneBack = () => {};
/** The place to go to after that, if the user has changed it again meanwhile. */
let next: { route: Route; entries: string[] } | undefined;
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
  const { project, isInbox, projects } = route;
  if (history.state || (project === undefined && !projects)) return;
  // The address of the Inbox has no project.
  if (isInbox && project !== undefined) lastProject.set(project);
  // Something that waits belongs above the Inbox, also with the address of an older notification.
  const isForInbox = isInbox || isItem(route) || typeof route.idea === "number";
  const entries = isForInbox ? entriesFromInbox(route) : entriesOf(route);
  history.replaceState(null, "", entries[0]);
  addBelow(entries, 1);
}

/** Adds these entries from this index on. Each knows what is above it. */
function addBelow(entries: string[], from: number) {
  for (let index = from; index < entries.length; index += 1) {
    const state: Entry = { isFromAbove: true, above: entries.slice(0, index) };
    history.pushState(state, "", entries[index]);
  }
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
  if (after) goBeside(after.route, after.entries);
}

/** What an entry knows about itself. */
type Entry = {
  /** The page has made it, below another one. */
  isFromAbove: true;
  /** All entries before it. Nothing if they are those of its address, see `entriesOf`. */
  above?: string[];
};

const entry = () => history.state as Entry | null;

/**
 * The addresses of all entries down to this one. `goTo` and `goAside` keep those above, because a file
 * can be below a message or a review, and the planner below a file: no address tells that.
 */
function entriesNow(): string[] {
  const own = addressOf(current());
  if (!entry()?.isFromAbove) return [own];
  const above = entry()?.above;
  return above ? [...above, own] : entriesOf(current());
}

const routesAbove = () => (entry()?.above ?? []).map((address) => routeOf(address.split("#")[1] ?? ""));

/** What has led to the open file, if that was no folder. */
export function cameFrom(): "planner" | "idea" | "review" | undefined {
  const above = routesAbove().at(-1);
  if (above?.review !== undefined) return "review";
  return above?.idea !== undefined ? "idea" : above?.isPlanner && "planner";
}

/** Whether going back leads to the Inbox at once. */
export const isFromInbox = () => entry()?.above?.at(-1) === addressOf({});

/** The review that going back leads to, also if something else comes first. */
export const reviewAbove = (): AssignmentId | undefined =>
  routesAbove().find(({ review }) => review !== undefined)?.review;

/** How often a link outside of the files has opened one: each time, it is shown from its line on. */
export let openings = 0;

/** Goes to something below what is shown now. */
export function goTo(route: Route) {
  // What is above the planner, the ideas or the files does not know how the plan is shown.
  const isOther = route.isPlanner || route.isIdeas || route.isFiles;
  const place = isOther ? { ...route, view: current().view ?? route.view } : route;
  if (route.file !== undefined && !current().isFiles) openings += 1;
  history.pushState({ isFromAbove: true, above: entriesNow() } satisfies Entry, "", addressOf(place));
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
  const { isInbox, view } = current();
  // A sheet above the Inbox that leads to another one stays there.
  const place = isInbox && isItem(route) ? { ...route, isInbox, view } : route;
  history.replaceState(history.state, "", addressOf(place));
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
export function goBeside(route: Route, entries = entriesOf(route)) {
  if (isGoingBack || !isListening) {
    next = { route, entries };
    return;
  }
  const from = current();
  if (addressOf(route) === addressOf(from)) return;
  const { back, over, below } = wayTo(entriesNow(), entries);
  if (back > 0) {
    isGoingBack = true;
    hasGoneBack = hold();
    // What is left to do follows when the browser is there.
    next = { route, entries };
    history.go(-back);
    return;
  }
  if (over !== undefined) history.replaceState(history.state, "", over);
  addBelow(entries, entries.length - below.length);
  dispatchEvent(new Event(CHANGED));
}
