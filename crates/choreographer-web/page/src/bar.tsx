// The bar at the top, the same in all places: back, the title with a line for the state, and the
// buttons, always in this order. Below them is what belongs to the place, such as its switch.

import type { ComponentChildren, JSX, RefObject } from "preact";
import * as styles from "./bar.module.css";
import { BackIcon } from "./icons";
import * as keys from "./keys.module.css";
import { Notice } from "./notice";
import { RunButton, useRun } from "./run-button";
import * as signs from "./run-button.module.css";
import { COLORS, type Status } from "./status";
import type { Project } from "./types";

type Props = {
  /** For `useCovered`. */
  bar: RefObject<HTMLElement | null>;
  title: string;
  /** The user can copy the title. */
  canSelect?: boolean;
  /** The quiet line. Without a connection from the start, it says that instead. */
  state: ComponentChildren;
  stateColor?: string;
  status: Status;
  /** The logo is beside the title. Not together with `back`. */
  hasLogo?: boolean;
  back?: { label: string; onBack: () => void };
  /** The button that only this place has. */
  own?: { label: string; Icon: () => JSX.Element; onPress: () => void; isDisabled?: boolean } | undefined;
  /** The project that the button pauses or starts. Without it, there is no button. */
  runs?: Project | undefined;
  limits?: ComponentChildren;
  /** The place draws what is behind the bar itself. */
  hasOwnGround?: boolean;
  /** The row below. */
  children?: ComponentChildren;
};

export function Bar(props: Props) {
  const { bar, title, canSelect, state, stateColor = COLORS.quiet, status, hasLogo, back, own, runs, limits, children } = props;
  const run = useRun(runs, status[0] === "good");
  const line = run.running
    ? <p class={COLORS.quiet}>{run.running}</p>
    : status[0] === "quiet" ? <p class={COLORS.quiet}>{status[1]}</p> : <p class={stateColor}>{state}</p>;
  return (
    <header ref={bar} class={`${styles.bar} ${props.hasOwnGround ? "" : styles.ground}`}>
      <div class={`${styles.parts} ${children ? styles.withRow : ""}`}>
        {hasLogo && <img class={styles.logo} src="/icon-192.png" alt="" width="40" height="40" />}
        {back && (
          <button class={styles.back} type="button" aria-label={back.label} onClick={back.onBack}><BackIcon /></button>
        )}
        <div class={`${styles.names} ${canSelect ? "can-select" : ""}`}>
          <h1>{title}</h1>
          {line}
        </div>
        <div class={styles.buttons}>
          {own && (
            <button
              class={`${keys.small} ${signs.button}`}
              type="button"
              aria-label={own.label}
              title={own.label}
              disabled={own.isDisabled}
              // A text field keeps the focus, and gets it back when a sheet closes.
              onMouseDown={(event) => event.preventDefault()}
              onClick={own.onPress}
            >
              <own.Icon />
            </button>
          )}
          {runs && <RunButton run={run} />}
          {limits}
        </div>
        {children && <div class={styles.row}>{children}</div>}
      </div>
      <p class={`can-select ${styles.problem} ${COLORS.bad}`} role="alert">{run.problem}</p>
      <div class={styles.notice}><Notice status={status} /></div>
    </header>
  );
}
