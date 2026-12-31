// What fills the whole page above everything else: an image. It fades in and out.

import type { ComponentChildren } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import * as styles from "./above.module.css";
import { Movement } from "./motion";
import { mayMove } from "./route";

type Props = {
  isOpen: boolean;
  name: string;
  /** Changes nothing if it is closed already. */
  onLeave: () => void;
  onGone: () => void;
  onKey?: (event: KeyboardEvent) => void;
  children: ComponentChildren;
};

export function Above({ isOpen, name, onLeave, onGone, onKey, children }: Props) {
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
    void movement.current.to(isOpen ? 0 : 1).then((hasArrived) => hasArrived && !isOpen && onGone());
  }, [isOpen]);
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
