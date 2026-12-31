// What opens above a project. Its address says which one is open, see `route.ts`. A page has
// `useSheet` once, and gives the frame to the component of its sheet, which draws a `Sheet`.

import type { ComponentChildren, RefObject } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import * as bars from "./bar.module.css";
import { markScrolled } from "./covered";
import { Disc } from "./disc";
import { follow } from "./finger";
import { CrossIcon, type Sign } from "./icons";
import { useKeptScroll } from "./kept";
import { useKeyboard } from "./keyboard";
import { Movement } from "./motion";
import { Notice } from "./notice";
import { addressOf, goUpTo, mayMove, type Route } from "./route";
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

/**
 * An open sheet was just taken away, because something in it leads to another one. That is there at
 * once, or the page would be visible between both.
 */
let isReplaced = false;

/** Pixels in one millisecond. A quicker finger closes the sheet, however short its way is. */
const FLICK = 0.5;
/** But not one that only trembles. */
const SHORTEST = 16;
/** A slow finger has to pull it down by this part of its height. */
const FAR = 1 / 3;
/** Beyond the lower end, so that it does not slow down before it is gone. */
const GONE = 1.15;

/** Whether a sheet closes when the finger leaves it. Both are pixels, down from where it was. */
function closes(way: number, speed: number, height: number): boolean {
  if (Math.abs(speed) > FLICK) return speed > 0 && way > SHORTEST;
  return way > height * FAR;
}

const FIELDS = 'textarea, input:not([type="radio"], [type="checkbox"])';

/** Whether a pull from here can only mean the sheet, and not its text or a list in it. */
function isFree(from: Element, sheet: Element): boolean {
  const { activeElement } = document;
  if (activeElement?.matches(FIELDS) && sheet.contains(activeElement)) return false;
  if (getSelection()?.isCollapsed === false) return false;
  // More of a list comes above its beginning in a moment.
  if (sheet.querySelector("[data-reading]")) return false;
  for (let one: Element | null = from; one && one !== sheet; one = one.parentElement) {
    if (one.scrollTop > 0) return false;
  }
  return true;
}

type Props = {
  frame: Frame;
  /** The same as on its card, with its name. */
  icon: Sign;
  name: string;
  /** Texts and buttons that stay at the bottom, in reach of the thumb. */
  actions?: ComponentChildren;
  /** What stays above the content while that scrolls. */
  top?: ComponentChildren;
  /** The content fills the sheet and scrolls inside, such as `Tabs`, which then calls `markScrolled`. */
  isFilled?: boolean;
  /** Coming back from what is below it in the history leads to the same lines. Opening it again does not. */
  isPlaceKept?: boolean;
  /** Gets the element around the content. */
  content?: RefObject<HTMLDivElement | null>;
  children: ComponentChildren;
};

export function Sheet({ frame, icon, name, actions, top, isFilled, isPlaceKept, content: given, children }: Props) {
  const { isOpen, onLeave, onGone, status } = frame;
  const dialog = useRef<HTMLDialogElement>(null);
  const shade = useRef<HTMLDivElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const head = useRef<HTMLElement>(null);
  const own = useRef<HTMLDivElement>(null);
  const content = given ?? own;
  // Its address says what is in it. When it is closed, the address is that of something else.
  const address = useRef(location.hash);
  if (isOpen) address.current = location.hash;
  useKeptScroll(content, `sheet ${address.current}`, () => !isPlaceKept || isOpen, isPlaceKept);
  /** From 0, open, to 1, below the page. */
  const movement = useRef<Movement | undefined>(undefined);
  useKeyboard(sheet);
  /** How far it was scrolled when it was closed. It can be opened again, see `project.tsx`. */
  const scrolled = useRef<number>(undefined);

  useLayoutEffect(() => {
    const element = dialog.current!;
    if (isOpen) {
      // The browser keeps the focus in it, and nobody can use what is behind.
      if (!element.open) {
        element.showModal();
        if (scrolled.current !== undefined) content.current!.scrollTop = scrolled.current;
      }
      movement.current ??= new Movement([
        [sheet.current!, (at) => ({ transform: at === 0 ? "none" : `translateY(${at * 100}%)` })],
        [shade.current!, (at) => ({ opacity: `${1 - at}` })],
      ], mayMove() && !isReplaced ? 1 : 0);
      void movement.current.to(0);
      return;
    }
    scrolled.current = content.current!.scrollTop;
    // This gives the focus back to what has opened it, and the next touch is for the page.
    element.close();
    if (!mayMove()) return onGone();
    void movement.current!.to(GONE).then((hasArrived) => hasArrived && onGone());
  }, [isOpen]);

  useLayoutEffect(() => (isFilled ? undefined : markScrolled(dialog.current!, content.current!)), [isFilled]);

  const wasOpen = useRef(isOpen);
  wasOpen.current = isOpen;
  useLayoutEffect(() => () => {
    isReplaced = wasOpen.current;
    queueMicrotask(() => (isReplaced = false));
  }, []);

  // The finger calls the newest.
  const leave = useRef(onLeave);
  leave.current = onLeave;
  useLayoutEffect(() => {
    const element = sheet.current!;
    const moving = movement.current!;
    let from = 0;
    let height = 1;
    const stop = follow(element, {
      axis: "y",
      isOurs: (target, way, isMouse) => {
        if (!dialog.current!.open) return false;
        if (head.current!.contains(target)) return !isMouse || !target.closest("button");
        return !isMouse && way > 0 && isFree(target, element);
      },
      onBegin: () => {
        from = moving.now().at;
        height = element.offsetHeight;
      },
      onMove: (way) => moving.put(from + way / height),
      onEnd: (way, speed) => {
        if (!closes(way + from * height, speed, height)) return void moving.to(0, speed / height);
        void moving.to(GONE, speed / height);
        leave.current();
      },
      onCancel: () => void moving.to(0),
    });
    return () => {
      stop();
      moving.put(1);
    };
  }, []);

  return (
    <dialog
      ref={dialog}
      class={`${styles.place} ${isOpen ? "" : styles.leaving}`}
      aria-label={name}
      inert={!isOpen}
      // Esc, and the back gesture where it closes dialogs.
      onCancel={(event) => {
        event.preventDefault();
        onLeave();
      }}
      // A browser may close it without asking. It can also be open again already.
      onClose={(event) => !event.currentTarget.open && onLeave()}
    >
      <div ref={shade} class={styles.shade} onClick={onLeave} />
      <div ref={sheet} class={styles.sheet}>
        <div class={`${styles.above} ${bars.rising}`}>
          <header ref={head} class={styles.head}>
            <p class={styles.name}><Disc icon={icon} />{name}</p>
            <button class={styles.close} type="button" aria-label="Close" onClick={onLeave}>
              <CrossIcon />
            </button>
          </header>
          <div class={styles.notice}><Notice status={status} /></div>
          {top && <div class={styles.top}>{top}</div>}
        </div>
        <div ref={content} class={`${styles.content} ${isFilled ? styles.filled : ""}`} tabIndex={-1} autofocus>
          {children}
        </div>
        {actions && <div class={styles.actions}>{actions}</div>}
      </div>
    </dialog>
  );
}
