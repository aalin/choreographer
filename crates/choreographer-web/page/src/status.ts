// Words and colors for states.

import type { Connection, Heard } from "./live";
import * as states from "./states.module.css";
import type { Project, ProjectState, ToPage } from "./types";

/** What a text says about something. Use this in conditions, and never the class. */
export type Kind = "good" | "warning" | "bad" | "quiet";

/** The class for each kind. */
export const COLORS: Record<Kind, string> = {
  good: states.good,
  warning: states.you,
  bad: states.bad,
  quiet: states.rest,
};

/** How a state looks. `Disc` has it as an area, and `colorOf` as a text. */
export type Look = "good" | "bad" | "working" | "you" | "rest";

// What the symbols of the core mean. All others are at rest.
const LOOKS: Record<string, Look> = {
  "●": "working",
  "✓": "good",
  "✗": "bad",
  "!": "you",
  "?": "you",
  "◆": "you",
};

const TEXTS: Record<Look, string> = {
  good: states.good,
  bad: states.bad,
  working: states.working,
  you: states.you,
  rest: states.rest,
};

export function lookOf(symbol: string): Look {
  return LOOKS[symbol] ?? "rest";
}

/** The class with the color of a state. */
export function colorOf(symbol: string): string {
  return TEXTS[lookOf(symbol)];
}

// The words of `ProjectState` in the core.
export const STATES: Record<ProjectState, [Kind, string]> = {
  active: ["good", "active"],
  draining: ["warning", "finishing current work"],
  idle: ["quiet", "idle"],
  paused: ["warning", "paused"],
  stopped: ["quiet", "stopped"],
};

/** Such as "active, 2 of 4 workers". */
export function stateOf({ state, runs, max_workers }: Project): string {
  return `${STATES[state][1]}, ${runs} of ${max_workers} workers`;
}

export function nameOf(project: Project): string {
  return project.path.split("/").pop() || project.path;
}

/** What to say about the connection. What the page shows is only up to date if this is good. */
export type Status = [Kind, string];

export function status(connection: Connection, { last, project, projects }: Heard): Status {
  const isKnown = project || projects;
  const isOld = isKnown ? " What you see may be old." : "";
  if (connection === "lost") return ["bad", `Not connected.${isOld} Trying again...`];
  if (connection !== "connected" || !last || isOpening(last)) {
    // Short, because it is next to a title.
    return ["quiet", isKnown ? "Connecting... This may be old." : "Connecting..."];
  }
  const problem = problemIn(last);
  return problem ? [problem[0], `${problem[1]}${isOld}`] : ["good", "Connected"];
}

/** Whether nothing is known yet, but the server will still say it. */
export function isEmpty({ last, projects, overview, sections }: Heard): boolean {
  return !projects && !overview && !sections && !(last && problemIn(last));
}

/** Whether the server has the project, but does not know yet what is in it. */
function isOpening(message: ToPage): boolean {
  return message.type === "project" && !message.overview && message.project.state !== "stopped";
}

export function problemIn(message: ToPage): Status | undefined {
  switch (message.type) {
    case "failed":
      return ["bad", message.message];
    case "no_daemon":
      return message.reason === "incompatible"
        ? ["bad", "The daemon has another version. End `choreographer web` and start it again."]
        : ["warning", "The daemon is not running. It starts when you open Choreographer on your computer."];
    default:
      return undefined;
  }
}
