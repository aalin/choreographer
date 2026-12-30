import { useState } from "preact/hooks";
import { send } from "./api";
import * as styles from "./run-button.module.css";
import { COLORS, problemIn } from "./status";
import type { FromPage, Project, ProjectState } from "./types";

type Action = {
  request: "pause_project" | "resume_project";
  name: string;
  running: string;
  meaning: string;
};

const PAUSE: Action = {
  request: "pause_project",
  name: "Pause",
  running: "Pausing...",
  meaning: "After a pause, current work finishes and nothing new starts.",
};
const RESUME: Action = {
  request: "resume_project",
  name: "Resume",
  running: "Resuming...",
  meaning: "Current work finishes and nothing new starts, until you resume.",
};
const START: Action = {
  request: "resume_project",
  name: "Start",
  running: "Starting...",
  meaning: "The project stays stopped until you start it.",
};

const ACTIONS: Record<ProjectState, Action> = {
  active: PAUSE,
  draining: PAUSE,
  idle: PAUSE,
  paused: RESUME,
  stopped: START,
};

/** A second tap by accident must not undo the first. */
const SHORTEST = 600;
/** How long the new state may take after the answer. */
const LONGEST = 3_000;

const sleep = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

/** Pauses the project, or lets it go on. */
export function RunButton({ project, isCurrent }: { project: Project; isCurrent: boolean }) {
  const [pressed, setPressed] = useState<{ action: Action; from: ProjectState; isDone: boolean }>();
  const [problem, setProblem] = useState("");
  // The new state comes through the live connection, sometimes after the answer.
  const isWaiting = pressed && !(pressed.isDone && pressed.from !== project.state);
  const action = isWaiting ? pressed.action : ACTIONS[project.state];

  const press = async () => {
    if (isWaiting) return;
    const from = project.state;
    setProblem("");
    setPressed({ action, from, isDone: false });
    const request: FromPage = { type: action.request, project: project.id };
    try {
      const [answer] = await Promise.all([send(request), sleep(SHORTEST)]);
      const failed = problemIn(answer);
      if (failed) {
        setProblem(failed[1]);
        return setPressed(undefined);
      }
    } catch {
      setProblem("The server did not answer. Look at the state, and try again.");
      return setPressed(undefined);
    }
    const done = { action, from, isDone: true };
    setPressed(done);
    await sleep(LONGEST);
    setPressed((now) => (now === done ? undefined : now));
  };

  return (
    <section class={styles.run}>
      <button
        class={styles.button}
        type="button"
        onClick={press}
        disabled={!isCurrent || !!isWaiting}
      >
        {isWaiting ? action.running : action.name}
      </button>
      <p class={COLORS.quiet}>{action.meaning}</p>
      <p class={COLORS.bad} role="alert">{problem}</p>
    </section>
  );
}
