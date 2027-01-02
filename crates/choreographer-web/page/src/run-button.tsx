import type { JSX } from "preact";
import { useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { GoOnIcon, PauseIcon } from "./icons";
import * as keys from "./keys.module.css";
import * as styles from "./run-button.module.css";
import { carryOut } from "./sending";
import type { FromPage, Project, ProjectId, ProjectState } from "./types";

type Action = {
  request: "pause_project" | "resume_project";
  name: string;
  running: string;
  Icon: () => JSX.Element;
};

const PAUSE: Action = {
  request: "pause_project",
  name: texts.run_button.pause.web,
  running: texts.run_button.pausing.web,
  Icon: PauseIcon,
};
const RESUME: Action = {
  request: "resume_project",
  name: texts.run_button.resume.web,
  running: texts.run_button.resuming.web,
  Icon: GoOnIcon,
};
const START: Action = {
  request: "resume_project",
  name: texts.run_button.start.web,
  running: texts.run_button.starting.web,
  Icon: GoOnIcon,
};

const ACTIONS: Record<ProjectState, Action> = {
  active: PAUSE,
  draining: PAUSE,
  idle: PAUSE,
  paused: RESUME,
  stopped: START,
};

const NO_ANSWER = texts.run_button.no_answer.web;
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

/** Pauses the project, or lets it go on. Another one can take its place, which has nothing to do with it. */
export function useRun(project: Project | undefined, isCurrent: boolean): Run {
  const [pressed, setPressed] = useState<{ project: ProjectId; action: Action; from: ProjectState; isDone: boolean }>();
  const [failure, setFailure] = useState<{ project: ProjectId; text: string }>();
  const problem = failure && failure.project === project?.id ? failure.text : "";
  // The new state comes through the live connection, sometimes after the answer.
  const isWaiting = pressed && pressed.project === project?.id && !(pressed.isDone && pressed.from !== project?.state);
  const action = isWaiting ? pressed.action : ACTIONS[project?.state ?? "idle"];

  const press = async () => {
    if (isWaiting || !project) return;
    const { id, state: from } = project;
    setFailure(undefined);
    setPressed({ project: id, action, from, isDone: false });
    const request: FromPage = { type: action.request, project: id };
    const failed = await carryOut(request, NO_ANSWER);
    if (failed !== undefined) {
      setFailure({ project: id, text: failed });
      return setPressed(undefined);
    }
    const done = { project: id, action, from, isDone: true };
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
