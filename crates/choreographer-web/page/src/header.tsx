// The header of all five stops. It stays where it is while they slide below it, so it belongs to none
// of them: each tells it what to show. Something open that has a title of its own, such as a file, has
// its own bar, and this one leaves with the stop beside it, see `places.tsx`.

import type { JSX } from "preact";
import { useLayoutEffect, useReducer, useRef } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { Bar } from "./bar";
import * as styles from "./bar.module.css";
import { useKeyboard } from "./keyboard";
import { LimitsButton } from "./limits";
import { goTo, type Route } from "./route";
import { COLORS, nameOf, STATES, stateOf, type Status } from "./status";
import { Store, useStore } from "./store";
import type { LimitWindow, Project } from "./types";

/** The connection that says it: that of the list, or that of the project. */
export type HeaderSource = "inbox" | "project";

export type Top = {
  project?: Project | undefined;
  title: string;
  state: string;
  stateColor?: string;
  status: Status;
  limits?: LimitWindow[] | undefined;
  /** They look as if they may be old. */
  areLimitsOld?: boolean;
};

export type OwnButton = { label: string; Icon: () => JSX.Element; onPress: () => void; isDisabled?: boolean };

class Header extends Store {
  readonly tops: Record<HeaderSource, Top> = { inbox: NOTHING, project: NOTHING };
  /** The button that only the stop of the planner has. */
  planner: OwnButton | undefined;

  tell(source: HeaderSource, top: Top) {
    this.tops[source] = top;
    this.changed();
  }

  setPlanner(own: OwnButton | undefined) {
    this.planner = own;
    this.changed();
  }
}

const NOTHING: Top = { title: "", state: "", status: ["quiet", ""] };
const header = new Header();

/** For the button of the planner. */
export const setPlannerButton = (own: OwnButton | undefined) => header.setPlanner(own);

/** Says what the header shows while the page listens to this connection. */
export function useTop(source: HeaderSource, top: Top) {
  const { project, title, state, status, limits, areLimitsOld } = top;
  useLayoutEffect(() => header.tell(source, top), [project, title, state, ...status, limits, areLimitsOld]);
}

/** The project with its state. Without it, it is not known, or gone. */
export function topOf(project: Project | undefined, status: Status): Top {
  return {
    project,
    title: project ? nameOf(project) : texts.projects.unknown.web,
    state: project ? stateOf(project) : status[1],
    stateColor: COLORS[project ? STATES[project.state][0] : "quiet"],
    status,
  };
}

type Props = {
  source: HeaderSource;
  /** Where the sheet with the projects opens. */
  place: Route;
  /** Where that with the usage opens. Nothing without a project. */
  usageAt: Route | undefined;
  isAtPlanner: boolean;
  /** What is open has a bar of its own. */
  isAway: boolean;
};

export function SharedHeader({ source, place, usageAt, isAtPlanner, isAway }: Props) {
  const layer = useRef<HTMLDivElement>(null);
  const bar = useRef<HTMLElement>(null);
  const [, draw] = useReducer((count: number, _: void) => count + 1, 0);
  useStore(header);
  // The stops can have told it something before it was listening.
  useLayoutEffect(() => draw(), []);
  useKeyboard(layer);
  // The stops leave room for it, also when a notice makes it higher.
  useLayoutEffect(() => {
    const places = layer.current!.parentElement!;
    const measure = () => places.style.setProperty("--header", `${bar.current!.offsetHeight}px`);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(bar.current!, { box: "border-box" });
    return () => observer.disconnect();
  }, []);
  const { project, limits, areLimitsOld, ...words } = header.tops[source];
  return (
    <div ref={layer} class={styles.layer} data-header inert={isAway}>
      <Bar
        bar={bar}
        {...words}
        isShared
        onSwitch={() => goTo({ ...place, projects: true })}
        hasLogo={!usageAt}
        own={isAtPlanner ? header.planner : undefined}
        runs={project}
        limits={usageAt && (
          <LimitsButton
            windows={project?.state === "stopped" ? undefined : limits}
            place={usageAt}
            isOld={!!areLimitsOld}
          />
        )}
      />
    </div>
  );
}
