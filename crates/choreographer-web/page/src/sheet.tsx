// What opens above a project. Its address says which one is open, see `route.ts`. A page has
// `useSheet` once, and gives the frame to the component of its sheet, which draws a `Sheet`.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Disc } from "./disc";
import { useKeyboard } from "./keyboard";
import { move } from "./motion";
import { Notice } from "./notice";
import { addressOf, goUpTo, type Route } from "./route";
import * as styles from "./sheet.module.css";
import type { Status } from "./status";

/** What a sheet gets from the page below it. */
export type Frame = {
  /** Otherwise it slides away. */
  isOpen: boolean;
  /** Closes it. Changes nothing if it is closed already. */
  onLeave: () => void;
  onGone: () => void;
  status: Status;
};

/** The place in the open sheet, also while it slides away, and what it needs from the page. */
export function useSheet(route: Route, above: Route, status: Status): [Route | undefined, Frame] {
  const isOpen = addressOf(route) !== addressOf(above);
  const [last, setLast] = useState<Route>();
  // Going back takes a moment, and a second time would leave the project.
  const canLeave = useRef(false);
  useLayoutEffect(() => {
    canLeave.current = isOpen;
    if (isOpen) setLast(route);
  }, [route]);
  const onLeave = () => {
    if (!canLeave.current) return;
    canLeave.current = false;
    goUpTo(above);
  };
  const onGone = () => setLast(undefined);
  return [isOpen ? route : last, { isOpen, onLeave, onGone, status }];
}

/** How far the finger has to pull a sheet down to close it. */
const FAR = 110;

type Props = {
  frame: Frame;
  /** The state of what it is about, with its name. */
  symbol: string;
  name: string;
  /** Texts and buttons that stay at the bottom, in reach of the thumb. */
  actions: ComponentChildren;
  children: ComponentChildren;
};

export function Sheet({ frame, symbol, name, actions, children }: Props) {
  const { isOpen, onLeave, onGone, status } = frame;
  const sheet = useRef<HTMLDialogElement>(null);
  const isBeside = useRef(false);
  useKeyboard(sheet);

  // The browser keeps the focus in it, and nobody can use what is behind.
  useLayoutEffect(() => sheet.current!.showModal(), []);
  useEffect(() => {
    if (isOpen) return;
    const element = sheet.current!;
    let isBack = false;
    const animations = element.getAnimations().map((animation) => animation.finished);
    void Promise.allSettled(animations).then(() => {
      if (isBack) return;
      // This gives the focus back to what has opened it.
      element.close();
      onGone();
    });
    return () => {
      // The user has opened it again meanwhile.
      isBack = true;
      element.style.transform = "";
    };
  }, [isOpen]);

  const isOutside = ({ clientX: x, clientY: y }: MouseEvent) => {
    const { left, right, top } = sheet.current!.getBoundingClientRect();
    return x < left || x > right || y < top;
  };
  return (
    <dialog
      ref={sheet}
      class={`${styles.sheet} ${isOpen ? "" : styles.leaving}`}
      aria-label={name}
      // Esc, and the back gesture where it closes dialogs.
      onCancel={(event) => {
        event.preventDefault();
        onLeave();
      }}
      // A browser may close it without asking.
      onClose={onLeave}
      // Also where it begins, because one can select a text and end beside the sheet.
      onPointerDown={(event) => (isBeside.current = isOutside(event))}
      onClick={(event) => isBeside.current && isOutside(event) && onLeave()}
    >
      <Head sheet={sheet} onLeave={onLeave}>
        <p class={styles.name}><Disc symbol={symbol} />{name}</p>
      </Head>
      <div class={styles.notice}><Notice status={status} /></div>
      <div class={styles.content} tabIndex={-1} autofocus>{children}</div>
      <div class={styles.actions}>{actions}</div>
    </dialog>
  );
}

/** The sheet can be pulled down here. */
function Head({ sheet, onLeave, children }: {
  sheet: { current: HTMLDialogElement | null };
  onLeave: () => void;
  children: ComponentChildren;
}) {
  const from = useRef<number | undefined>(undefined);
  type Pull = PointerEvent & { currentTarget: HTMLElement };
  const begin = (event: Pull) => {
    if ((event.target as Element).closest("button")) return;
    from.current = event.clientY;
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const wayOf = (event: Pull) =>
    from.current === undefined ? undefined : Math.max(0, event.clientY - from.current);
  const pull = (event: Pull) => {
    const way = wayOf(event);
    if (way !== undefined) sheet.current!.style.transform = `translateY(${way}px)`;
  };
  const end = (event: Pull, canClose: boolean) => {
    const way = wayOf(event);
    from.current = undefined;
    if (way === undefined) return;
    if (canClose && way > FAR) return onLeave();
    const { style } = sheet.current!;
    move(sheet.current!, [{ transform: style.transform }, { transform: "none" }], 200);
    style.transform = "";
  };
  return (
    <header
      class={styles.head}
      onPointerDown={begin}
      onPointerMove={pull}
      onPointerUp={(event) => end(event, true)}
      onPointerCancel={(event) => end(event, false)}
    >
      {children}
      <button class={styles.close} type="button" aria-label="Close" onClick={onLeave}>✕</button>
    </header>
  );
}
