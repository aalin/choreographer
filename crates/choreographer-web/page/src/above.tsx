// What fills the page above the plan: the board and the graph. It fades in and out.

import type { ComponentChildren } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import * as styles from "./above.module.css";
import { Movement } from "./motion";
import { mayMove } from "./route";

/** Whether it is there: it stays until it has faded out, which `Above` says with `onGone`. */
export function useStaying(isOpen: boolean): [boolean, () => void] {
  const [isThere, setThere] = useState(isOpen);
  useLayoutEffect(() => {
    if (isOpen) setThere(true);
  }, [isOpen]);
  return [isOpen || isThere, () => setThere(false)];
}

/** Longer than fading takes. */
const COVERED = 400;

type Props = {
  isOpen: boolean;
  /** Another one opens in its place. */
  isReplaced: boolean;
  name: string;
  /** Changes nothing if it is closed already. */
  onLeave: () => void;
  onGone: () => void;
  onKey?: (event: KeyboardEvent) => void;
  children: ComponentChildren;
};

export function Above({ isOpen, isReplaced, name, onLeave, onGone, onKey, children }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const movement = useRef<Movement | undefined>(undefined);
  useLayoutEffect(() => {
    const element = dialog.current!;
    // It covers everything, so nobody can use what is behind, and a finger cannot change the place.
    if (isOpen && !element.open) element.showModal();
    if (!isOpen) element.close();
    movement.current ??= new Movement(
      [[page.current!, (at) => ({ opacity: `${1 - at}`, transform: at === 0 ? "none" : `scale(${1 - at * 0.04})` })]],
      isOpen && mayMove() ? 1 : 0,
    );
    if (!isOpen && !mayMove()) return onGone();
    if (isReplaced) {
      // It stays until the other one covers it, or the plan would shine through both.
      const timer = setTimeout(onGone, COVERED);
      return () => clearTimeout(timer);
    }
    void movement.current.to(isOpen ? 0 : 1).then((hasArrived) => hasArrived && !isOpen && onGone());
  }, [isOpen, isReplaced]);
  return (
    <dialog
      ref={dialog}
      class={`${styles.place} ${isOpen ? "" : styles.leaving}`}
      aria-label={name}
      inert={!isOpen}
      onKeyDown={onKey}
      // The back gesture where it closes dialogs, and Esc if `onKey` does nothing with it.
      onCancel={(event) => {
        event.preventDefault();
        onLeave();
      }}
      onClose={(event) => !event.currentTarget.open && onLeave()}
    >
      <div ref={page} class={styles.page}>{children}</div>
    </dialog>
  );
}
