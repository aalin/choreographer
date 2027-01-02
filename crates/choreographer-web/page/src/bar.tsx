// The bar at the top: back or the sign of the project, the title with a line for the state, and the
// buttons, always in this order. All stops share one, see `header.tsx`. An open idea or file has its
// own, with its title. Below it is what belongs to the stop, such as its switch.

import type { ComponentChildren, RefObject } from "preact";
import * as styles from "./bar.module.css";
import type { OwnButton } from "./header";
import { BackIcon, ChooseIcon } from "./icons";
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
  /** It is that of all stops. */
  isShared?: boolean;
  /** The title with its line is a button. */
  onSwitch?: () => void;
  /** The logo is beside the title, and not the color of the state. */
  hasLogo?: boolean;
  back?: { label: string; onBack: () => void };
  /** The button that only this place has. */
  own?: OwnButton | undefined;
  /** The project that the button pauses or starts. Without it, there is no button. */
  runs?: Project | undefined;
  limits?: ComponentChildren;
  /** The row below. */
  children?: ComponentChildren;
};

export function Bar(props: Props) {
  const { bar, title, canSelect, state, stateColor = COLORS.quiet, status, onSwitch, hasLogo, back, own, runs, limits, children } = props;
  const run = useRun(runs, status[0] === "good");
  const [color, words] = run.running
    ? [COLORS.quiet, run.running]
    : status[0] === "quiet" ? [COLORS.quiet, status[1]] : [stateColor, state];
  const line = <span class={`${styles.state} ${color}`}>{words}</span>;
  return (
    <header ref={bar} class={`${styles.bar} ${styles.ground} ${props.isShared ? styles.shared : styles.own}`}>
      <div class={`${styles.parts} ${children ? styles.withRow : ""}`}>
        {hasLogo && <img class={styles.logo} src="/icon-192.png" alt="" width="40" height="40" />}
        {back && (
          <button class={styles.back} type="button" aria-label={back.label} onClick={back.onBack}><BackIcon /></button>
        )}
        {onSwitch
          ? (
            <h1 class={styles.switching}>
              <button
                class={styles.names}
                type="button"
                aria-haspopup="dialog"
                aria-label={`Switch the project: ${title}, ${words}`}
                onClick={onSwitch}
              >
                {!hasLogo && <span class={`${styles.dot} ${stateColor}`} aria-hidden="true" />}
                <span class={styles.title}><span>{title}</span><ChooseIcon /></span>
                {line}
              </button>
            </h1>
          )
          : (
            <div class={`${styles.names} ${canSelect ? "can-select" : ""}`}>
              <h1 class={styles.title}>{title}</h1>
              {line}
            </div>
          )}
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

type RowProps = {
  /** For `useCovered`. */
  bar: RefObject<HTMLElement | null>;
  /** The stop draws what is behind it itself. */
  hasOwnGround?: boolean;
  children?: ComponentChildren;
};

/** At each stop: the room that the shared header covers, and the row below it, which moves with the stop. */
export function BarRow({ bar, hasOwnGround, children }: RowProps) {
  return (
    <header ref={bar} class={`${styles.bar} ${styles.room} ${hasOwnGround ? "" : styles.rowGround}`}>
      {children && <div class={styles.row}>{children}</div>}
    </header>
  );
}
