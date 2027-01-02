// The addresses of routes, the entries of the browser's history that belong to them, and how to get
// from one to another. This only calculates, so that Node can test it. `route.ts` carries it out.

import type { FilesPlace, Route } from "./route";
import { parentOf } from "./tree.ts";
import type { Need, ProjectId } from "./types";

/** The key of an image that is not sent yet, if this text from an address is one. */
export function keyIn(text: string | null): string | undefined {
  // As `crypto.randomUUID` makes them.
  return text && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(text) ? text : undefined;
}

/** The file of an image that an agent opened, if this text is one. The daemon gives these names. */
function seenIn(text: string | null): string | undefined {
  return text && /^[0-9a-f]{64}\.(png|jpg|gif|webp)$/.test(text) ? text : undefined;
}

/** Everything but `/`, which stays readable. */
const encode = (path: string) => encodeURIComponent(path).replaceAll("%2F", "/");

/** The part of the address that names the place, if it is not the plan. */
function placeIn({ isInbox, isPlanner, isIdeas, idea, isFiles, folder, file, line, lastLine, isFromReview }: Route): string {
  if (isInbox) return "&inbox";
  if (isPlanner) return "&planner";
  if (isIdeas) return idea === undefined ? "&ideas" : `&idea=${idea}`;
  if (!isFiles) return "";
  if (file) {
    const lines = line === undefined ? "" : `&line=${line}${lastLine === undefined ? "" : `-${lastLine}`}`;
    return `&file=${encode(file)}${lines}${isFromReview ? "&from=review" : ""}`;
  }
  return folder ? `&files=${encode(folder)}` : "&files";
}

export function addressOf(route: Route): string {
  const { seen } = route;
  const below = addressBelow(route);
  return below.startsWith("#project=") && seen !== undefined ? `${below}&seen=${seen}` : below;
}

/**
 * The address without the image that is above everything else. That of the Inbox names no project,
 * because closing an item must not lead back to the project from before.
 */
function addressBelow(route: Route): string {
  const { project, view, question, proposal, approach, review, failure, task, usage, projects, decisions, fresh, image, picture, unsent, part } =
    route;
  if (project === undefined) return projects ? "#projects" : location.pathname;
  const address = `#project=${project}${placeIn(route)}${view ? `&${view}` : ""}`;
  if (image !== undefined) return `${address}&image=${image}`;
  if (picture !== undefined) return `${address}&picture=${encode(picture)}`;
  if (unsent !== undefined) return `${address}&unsent=${unsent}`;
  if (part) return `${address}${part === "draft" ? "&draft" : "&about"}`;
  if (usage) return `${address}&usage`;
  if (projects) return `${address}&projects`;
  if (decisions) return `${address}&decisions`;
  if (fresh) return `${address}&fresh`;
  if (proposal !== undefined) return `${address}&proposal=${proposal}`;
  if (review !== undefined) return `${address}&review=${review}`;
  if (failure !== undefined) return `${address}&failure=${failure}`;
  if (task !== undefined) return `${address}&task=${task}`;
  if (approach) return `${address}&work=${approach.work}&approach=${approach.version}`;
  if (!question) return route.isInbox ? location.pathname : address;
  const work = question.work === null ? "" : `&work=${question.work}`;
  return `${address}${work}&question=${question.id}`;
}

function placeOf(parts: URLSearchParams): Route {
  if (parts.has("inbox")) return { isInbox: true };
  if (parts.has("planner")) return { isPlanner: true };
  const idea = parts.get("idea");
  if (idea === "new") return { isIdeas: true, idea };
  if (idea !== null && /^\d{1,15}$/.test(idea)) return { isIdeas: true, idea: Number(idea) };
  if (idea !== null || parts.has("ideas")) return { isIdeas: true };
  const file = parts.get("file");
  if (file) {
    const [, line, lastLine] = /^([1-9]\d{0,6})(?:-(\d{1,7}))?$/.exec(parts.get("line") ?? "") ?? [];
    return {
      isFiles: true,
      file,
      ...(line && { line: Number(line) }),
      ...(Number(lastLine) > Number(line) && { lastLine: Number(lastLine) }),
      ...(parts.get("from") === "review" && { isFromReview: true }),
    };
  }
  if (!parts.has("files") && file === null) return {};
  const folder = parts.get("files");
  return folder ? { isFiles: true, folder } : { isFiles: true };
}

/** What is open in the files, without anything above it. */
export function filesPlaceOf({ folder, file, line, lastLine, isFromReview }: Route): FilesPlace {
  return { folder, file, line, lastLine, isFromReview };
}

/** What the part of an address after its `#` names. Everything that it does not know is left out. */
export function routeOf(hash: string): Route {
  const parts = new URLSearchParams(hash);
  const route = routeBelow(parts);
  const seen = seenIn(parts.get("seen"));
  return route.project !== undefined && seen ? { ...route, seen } : route;
}

function routeBelow(parts: URLSearchParams): Route {
  const number = (name: string) => {
    const text = parts.get(name) ?? "";
    return /^\d{1,15}$/.test(text) ? Number(text) : undefined;
  };
  const project = number("project");
  if (project === undefined) return parts.has("projects") ? { projects: true } : {};
  const view = parts.has("board") ? "board" : parts.has("graph") ? "graph" : undefined;
  const place: Route = { project, ...placeOf(parts), view };
  const image = number("image");
  if (image !== undefined) return { ...place, image };
  const picture = parts.get("picture");
  if (picture && place.isFiles) return { ...place, picture };
  const unsent = keyIn(parts.get("unsent"));
  if (unsent !== undefined) return { ...place, unsent };
  const isIdea = typeof place.idea === "number";
  if (isIdea && parts.has("about")) return { ...place, part: "all" };
  if (isIdea && parts.has("draft")) return { ...place, part: "draft" };
  if (parts.has("usage")) return { ...place, usage: true };
  if (parts.has("projects")) return { ...place, projects: true };
  if (parts.has("decisions")) return { ...place, decisions: true };
  if (parts.has("fresh") && place.isPlanner) return { ...place, fresh: true };
  const work = number("work");
  const proposal = number("proposal");
  if (proposal !== undefined) return { ...place, proposal };
  const review = number("review");
  if (review !== undefined) return { ...place, review };
  const failure = number("failure");
  if (failure !== undefined) return { ...place, failure };
  const task = number("task");
  if (task !== undefined) return { ...place, task };
  const version = number("approach");
  if (version !== undefined && work !== undefined) return { ...place, approach: { work, version } };
  const id = number("question");
  if (id === undefined) return place;
  // Otherwise a damaged address could lead to a question of somebody else.
  if (parts.has("work") && work === undefined) return place;
  if (place.isIdeas && (!isIdea || work !== undefined)) return place;
  return { ...place, question: { work: work ?? null, id } };
}

/**
 * Where the user decides about this, or for an idea, where they see it. Nothing if it is only a note.
 * It is above the plan, see `inInbox`.
 */
export function sheetOf(project: ProjectId, { about }: Need): Route | undefined {
  switch (about?.type) {
    case "question":
      return { project, question: { work: about.work, id: about.id } };
    case "proposal":
      return { project, proposal: about.id };
    case "approach":
      return { project, approach: { work: about.id, version: about.version } };
    case "review":
      return { project, review: about.id };
    case "work":
      return { project, failure: about.id };
    case "idea":
      return { project, isIdeas: true, idea: about.id, part: about.has_draft ? "draft" : undefined };
    default:
      return undefined;
  }
}

/**
 * The same above the Inbox, for what has no place of its own. `news.rs` has the same addresses, and
 * older notifications have those above the plan.
 */
export function inInbox(route: Route): Route {
  const { project, isPlanner, isIdeas, isFiles } = route;
  return project === undefined || isPlanner || isIdeas || isFiles ? route : { ...route, isInbox: true };
}

/** Whether it is something that waits in the Inbox, or did, and not only a place. */
export const isItem = ({ question, proposal, approach, review, failure }: Route) =>
  !!question || proposal !== undefined || !!approach || review !== undefined || failure !== undefined;

/**
 * The entries for what the Inbox or a notification leads to: going back from it leads to the Inbox,
 * also from an idea.
 */
export function entriesFromInbox(route: Route): string[] {
  const entries = entriesOf(inInbox(route));
  if (typeof route.idea !== "number") return entries;
  // Without the list of ideas, and without the conversation if its draft is opened at once.
  return [addressOf({}), ...entries.slice(route.part ? 3 : 2)];
}

/**
 * The addresses from the Inbox down to this route: going back leaves one after the other. The
 * planner, the ideas and the files take the place of the plan. An idea is below their list. The board
 * and the graph are below the list of tasks, and a file is below the tree, open at its folder. An
 * image that an agent opened is below its sheet.
 */
export function entriesOf(route: Route): string[] {
  const { project, isInbox, isPlanner, isIdeas, idea, isFiles, folder, file, view } = route;
  const entries = [addressOf({})];
  if (project === undefined || isInbox) {
    // Nothing is between the Inbox and what is above it.
  } else if (isPlanner) entries.push(addressOf({ project, isPlanner, view }));
  else if (isIdeas) {
    entries.push(addressOf({ project, isIdeas, view }));
    if (idea !== undefined) entries.push(addressOf({ project, isIdeas, idea, view }));
  } else if (isFiles) {
    entries.push(addressOf({ project, isFiles, folder: file ? parentOf(file) : folder, view }));
    if (file) entries.push(addressOf({ project, isFiles, ...filesPlaceOf(route), view }));
  } else {
    entries.push(addressOf({ project }));
    if (view) entries.push(addressOf({ project, view }));
  }
  for (const own of [addressBelow(route), addressOf(route)]) {
    if (entries.at(-1) !== own) entries.push(own);
  }
  return entries;
}

export type Way = {
  /** So many entries are left first. */
  back: number;
  /** Then this takes the place of the entry that is reached. */
  over?: string;
  /** Then these follow. */
  below: string[];
};

/** How the history gets from these entries to those. What both have in common stays. */
export function wayTo(from: string[], to: string[]): Way {
  let same = 0;
  while (same < from.length && same < to.length && from[same] === to[same]) same += 1;
  const isOver = same < from.length && same < to.length;
  return {
    back: from.length - same - (isOver ? 1 : 0),
    over: isOver ? to[same] : undefined,
    below: to.slice(isOver ? same + 1 : same),
  };
}
