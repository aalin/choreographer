import type { JSX } from "preact";
import { useState } from "preact/hooks";
import { GoOnIcon, PauseIcon } from "./icons";
import * as keys from "./keys.module.css";
import * as styles from "./run-button.module.css";
import { carryOut } from "./sending";
import type { FromPage, Project, ProjectState } from "./types";

type Action = {
  request: "pause_project" | "resume_project";
  name: string;
  running: string;
  Icon: () => JSX.Element;
};

const PAUSE: Action = {
  request: "pause_project",
  name: "Pause",
  running: "Pausing...",
  Icon: PauseIcon,
};
const RESUME: Action = {
  request: "resume_project",
  name: "Resume",
  running: "Resuming...",
  Icon: GoOnIcon,
};
const START: Action = {
  request: "resume_project",
  name: "Start",
  running: "Starting...",
  Icon: GoOnIcon,
};

const ACTIONS: Record<ProjectState, Action> = {
  active: PAUSE,
  draining: PAUSE,
  idle: PAUSE,
  paused: RESUME,
  stopped: START,
};

const NO_ANSWER = "The server did not answer. Look at the state, and try again.";
/** How long the new state may take after the answer. */
const LONGEST = 3_000;

const sleep = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

export type Run = {
  action: Action;
  /** What happens now, such as "Pausing...". The button has no room for it. */
  running: string;
  problem: string;
  canPress: boolean;
  press: () => void;
};

/** Pauses the project, or lets it go on. */
export function useRun(project: Project | undefined, isCurrent: boolean): Run {
  const [pressed, setPressed] = useState<{ action: Action; from: ProjectState; isDone: boolean }>();
  const [problem, setProblem] = useState("");
  // The new state comes through the live connection, sometimes after the answer.
  const isWaiting = pressed && !(pressed.isDone && pressed.from !== project?.state);
  const action = isWaiting ? pressed.action : ACTIONS[project?.state ?? "idle"];

  const press = async () => {
    if (isWaiting || !project) return;
    const from = project.state;
    setProblem("");
    setPressed({ action, from, isDone: false });
    const request: FromPage = { type: action.request, project: project.id };
    const failed = await carryOut(request, NO_ANSWER);
    if (failed !== undefined) {
      setProblem(failed);
      return setPressed(undefined);
    }
    const done = { action, from, isDone: true };
    setPressed(done);
    await sleep(LONGEST);
    setPressed((now) => (now === done ? undefined : now));
  };

  const running = isWaiting ? action.running : "";
  return { action, running, problem, canPress: isCurrent && !isWaiting, press };
}

/** For the bar at the top. */
export function RunButton({ run: { action, canPress, press } }: { run: Run }) {
  return (
    <button
      class={`${keys.small} ${action === START ? keys.main : ""} ${styles.button}`}
      type="button"
      aria-label={action.name}
      title={action.name}
      onClick={press}
      disabled={!canPress}
    >
      <action.Icon />
    </button>
  );
}
