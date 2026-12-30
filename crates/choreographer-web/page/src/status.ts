// Words and colors for states.

import type { Connection, Heard } from "./live";
import * as states from "./states.module.css";
import type { Project, ProjectState, ToPage } from "./types";

/** What a text says about something. Use this in conditions, and never the class. */
export type Kind = "good" | "warning" | "bad" | "quiet";

/** The class for each kind. */
export const COLORS: Record<Kind, string> = {
  good: states.good,
  warning: states.warning,
  bad: states.bad,
  quiet: states.quiet,
};

// What the symbols of the core mean, with the same colors as `Colored` in the TUI.
const SYMBOLS: Record<string, string> = {
  "●": states.working,
  "✓": states.good,
  "✗": states.bad,
  "!": states.needsYou,
  "?": states.needsYou,
  "◆": states.needsYou,
  "○": states.waiting,
  "■": states.onHold,
};

/** The class with the color of a state. */
export function colorOf(symbol: string): string {
  return SYMBOLS[symbol] ?? states.over;
}

// The words of `ProjectState` in the core.
export const STATES: Record<ProjectState, [Kind, string]> = {
  active: ["good", "active"],
  draining: ["warning", "finishing current work"],
  idle: ["quiet", "idle"],
  paused: ["warning", "paused"],
  stopped: ["quiet", "stopped"],
};

export function nameOf(project: Project): string {
  return project.path.split("/").pop() || project.path;
}

/** What to say about the connection. What the page shows is only up to date if this is good. */
export function status(connection: Connection, { last }: Heard): [Kind, string] {
  if (connection === "lost") return ["bad", "Not connected. Trying again..."];
  if (connection !== "connected" || !last || isOpening(last)) return ["quiet", "Connecting..."];
  return problemIn(last) ?? ["good", "Connected"];
}

/** Whether the server has the project, but does not know yet what is in it. */
function isOpening(message: ToPage): boolean {
  return message.type === "project" && !message.overview && message.project.state !== "stopped";
}

export function problemIn(message: ToPage): [Kind, string] | undefined {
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
