// Words and colors for states.

import type { Connection } from "./live";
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
export function status(connection: Connection, message: ToPage | undefined): [Kind, string] {
  if (connection === "lost") return ["bad", "Not connected. Trying again..."];
  if (connection !== "connected" || !message) return ["quiet", "Connecting..."];
  return problemIn(message) ?? ["good", "Connected"];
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
