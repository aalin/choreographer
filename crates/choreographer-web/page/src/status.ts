// Words and colors for states.

import texts from "../../../choreographer-texts/texts.json" with { type: "json" };
import { type Look, type Sign, SIGNS } from "./icons";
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

const TEXTS: Record<Look, string> = {
  good: states.good,
  bad: states.bad,
  working: states.working,
  you: states.you,
  rest: states.rest,
  hold: states.rest,
};

/** The class with the color of a state. */
export function colorOf(icon: Sign): string {
  return TEXTS[SIGNS[icon][0]];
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

/** Whether what waits is certainly started. Otherwise nobody tells the page whether it was. */
export const startsRuns = ({ state, problem }: Project) => state === "active" && !problem;

export function nameOf(project: Project): string {
  return project.path.split("/").pop() || project.path;
}

/** What follows the number of decisions that wait. */
export const needYou = (count: number) => (count === 1 ? "needs you" : "need you");

/** What to say about the connection. What the page shows is only up to date if this is good. */
export type Status = [Kind, string];

export function status(connection: Connection, { last, project, projects }: Heard): Status {
  const isKnown = project || projects;
  const isOld = isKnown ? " What you see may be old." : "";
  if (connection === "lost") return ["bad", `Not connected.${isOld} Trying again...`];
  if (connection !== "connected" || !last || isOpening(last)) {
    // Short, because it is next to a title.
    return ["quiet", isKnown ? texts.connection.connecting_old.web : texts.connection.connecting.web];
  }
  const problem = problemIn(last);
  return problem ? [problem[0], `${problem[1]}${isOld}`] : ["good", texts.connection.connected.web];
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
        ? ["bad", texts.connection.other_version.web]
        : ["warning", texts.connection.no_daemon.web];
    default:
      return undefined;
  }
}
