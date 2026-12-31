// What is shown: the list, a project, or something in a project. It is in the address, so that
// loading the page again leads to it. Each one is an entry in the history, so that the back gesture
// leaves it. A new kind of sheet needs a field in `Route` here, and its place in `project.tsx`.

import { useEffect, useState } from "preact/hooks";
import { hold } from "./latest";
import type { AssignmentId, ImageId, ProjectId, ProposalId, QuestionId, TaskId } from "./types";

/** A question of the planner, or of the worker on `work`. */
export type QuestionPlace = { work: AssignmentId | null; id: QuestionId };

/** One version of what the worker on `work` wants to do. */
export type ApproachPlace = { work: AssignmentId; version: number };

/** Other views of the plan, which fill the page. */
export type ViewName = "board" | "graph";

export type Route = {
  project?: ProjectId;
  /** The place is the conversation with the planner, and not the plan. */
  isPlanner?: true;
  /** What is open above the plan. Sheets can be above it. */
  view?: ViewName;
  question?: QuestionPlace;
  proposal?: ProposalId;
  approach?: ApproachPlace;
  /** Finished work. */
  review?: AssignmentId;
  /** The details of a task. */
  task?: TaskId;
  /** An image of the conversation, over the whole screen. */
  image?: ImageId;
};

const CHANGED = "route-changed";

function current(): Route {
  const parts = new URLSearchParams(location.hash.slice(1));
  const number = (name: string) => {
    const text = parts.get(name) ?? "";
    return /^\d{1,15}$/.test(text) ? Number(text) : undefined;
  };
  const project = number("project");
  if (project === undefined) return {};
  const view = parts.has("board") ? "board" : parts.has("graph") ? "graph" : undefined;
  const place: Route = parts.has("planner") ? { project, isPlanner: true } : { project, view };
  const image = number("image");
  if (image !== undefined) return { ...place, image };
  const work = number("work");
  const proposal = number("proposal");
  if (proposal !== undefined) return { ...place, proposal };
  const review = number("review");
  if (review !== undefined) return { ...place, review };
  const task = number("task");
  if (task !== undefined) return { ...place, task };
  const version = number("approach");
  if (version !== undefined && work !== undefined) return { ...place, approach: { work, version } };
  const id = number("question");
  if (id === undefined) return place;
  // Otherwise a damaged address could lead to a question of somebody else.
  if (parts.has("work") && work === undefined) return place;
  return { ...place, question: { work: work ?? null, id } };
}

/** Whether the page was just loaded, or the browser has moved it with the back gesture. */
let isInPlace = true;
/** The browser takes a moment to go back, and a second tap would go one more. */
let isGoingBack = false;
let hasGoneBack = () => {};
/** The place to go to after that, if the user has changed it again meanwhile. */
let next: Route | undefined;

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
  const { project, isPlanner, view } = route;
  const place: Route = { project, isPlanner };
  if (project === undefined || history.state) return;
  history.replaceState(null, "", addressOf({}));
  history.pushState({ isFromAbove: true }, "", addressOf(place));
  const above: Route = { project, view };
  if (view) history.pushState({ isFromAbove: true }, "", addressOf(above));
  if (addressOf(route) !== addressOf(view ? above : place)) {
    history.pushState({ isFromAbove: true }, "", addressOf(route));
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
      const after = next;
      next = undefined;
      if (after) goBeside(after);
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

export function addressOf(route: Route): string {
  const { project, isPlanner, view, question, proposal, approach, review, task, image } = route;
  if (project === undefined) return location.pathname;
  const address = `#project=${project}${isPlanner ? "&planner" : view ? `&${view}` : ""}`;
  if (image !== undefined) return `${address}&image=${image}`;
  if (proposal !== undefined) return `${address}&proposal=${proposal}`;
  if (review !== undefined) return `${address}&review=${review}`;
  if (task !== undefined) return `${address}&task=${task}`;
  if (approach) return `${address}&work=${approach.work}&approach=${approach.version}`;
  if (!question) return address;
  const work = question.work === null ? "" : `&work=${question.work}`;
  return `${address}${work}&question=${question.id}`;
}

/** Goes to something below what is shown now. */
export function goTo(route: Route) {
  history.pushState({ isFromAbove: true }, "", addressOf(route));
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
 * Changes to another place, see `places.tsx`. The list is above all places of a project, and these
 * replace each other, so the history does not grow.
 */
export function goBeside(route: Route) {
  if (isGoingBack) {
    next = route;
    return;
  }
  const from = current();
  if (addressOf(route) === addressOf(from)) return;
  if (route.project === undefined) return goUpTo(route);
  if (from.project === undefined) return goTo(route);
  goOver(route);
}
