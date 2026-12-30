// A page that grows out of its card in the list below it, and shrinks back into it.

import type { ComponentChildren } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import * as styles from "./growing.module.css";
import { Movement, type Part } from "./motion";
import { mayMove } from "./route";

/** Like that of the card. */
const CORNER = 22;

type Props = {
  /** The ID of the element with the card as its only child. */
  card: string;
  /** Otherwise it shrinks. */
  isOpen: boolean;
  onGone: () => void;
  children: ComponentChildren;
};

export function Growing({ card, isOpen, onGone, children }: Props) {
  const place = useRef<HTMLDivElement>(null);
  const window = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const face = useRef<HTMLDivElement>(null);
  /** From 0, the card, to 1, the page. Only while it moves. */
  const moving = useRef<{ movement: Movement; onRest: () => void } | undefined>(undefined);

  const begin = (at: number) => {
    const elements: Elements = [place.current!, window.current!, page.current!, face.current!];
    const item = document.getElementById(card);
    const parts = item ? partsOf(item, elements) : [fade(elements[0])];
    // Not hidden, because the next touch can be for it.
    if (item) item.style.opacity = "0";
    const movement = new Movement(parts, at);
    const onRest = () => {
      moving.current = undefined;
      movement.put(1);
      for (const element of elements) element.removeAttribute("style");
      face.current?.replaceChildren();
      if (item) item.style.opacity = "";
    };
    return { movement, onRest };
  };

  useLayoutEffect(() => {
    const finish = () => {
      moving.current?.onRest();
      if (isOpen) return;
      onGone();
      // For the keyboard and screen readers, which go on where they were.
      document.getElementById(card)?.querySelector("a")?.focus({ preventScroll: true });
    };
    if (!mayMove()) return finish();
    if (isOpen) page.current!.focus({ preventScroll: true });
    moving.current ??= begin(isOpen ? 0 : 1);
    void moving.current.movement.to(isOpen ? 1 : 0).then((hasArrived) => hasArrived && finish());
  }, [isOpen]);
  // Another project can take its place while it shrinks.
  useLayoutEffect(() => () => moving.current?.onRest(), []);

  return (
    <div ref={place} class={`${styles.place} ${isOpen ? "" : styles.leaving}`} inert={!isOpen}>
      <div ref={window} class={styles.window}>
        <div ref={page} class={styles.page} tabIndex={-1}>
          {children}
          <div ref={face} class={styles.face} aria-hidden="true" />
        </div>
      </div>
    </div>
  );
}

type Elements = [place: HTMLElement, window: HTMLElement, page: HTMLElement, face: HTMLElement];

/** Without a card, such as after the page was loaded again without a connection. */
function fade(place: HTMLElement): Part {
  return [place, (at) => ({ transform: at === 1 ? "none" : `scale(${0.94 + 0.06 * at})`, opacity: `${at}` })];
}

function partsOf(item: HTMLElement, [place, window, page, face]: Elements): Part[] {
  item.scrollIntoView({ block: "nearest" });
  const from = item.getBoundingClientRect();
  const to = place.getBoundingClientRect();
  const x = from.left - to.left;
  const y = from.top - to.top;
  const size = from.width / to.width;
  /** How much of the page is cut off at first. */
  const hidden = to.height - from.height / size;

  const copy = item.firstElementChild!.cloneNode(true) as HTMLElement;
  copy.removeAttribute("data-touched");
  copy.inert = true;
  copy.style.minHeight = "100%";
  face.replaceChildren(copy);
  Object.assign(face.style, {
    width: `${from.width}px`,
    height: `${from.height}px`,
    transform: `scale(${1 / size})`,
  });
  window.style.borderRadius = page.style.borderRadius = `${CORNER / size}px`;

  const moved = (transform: (left: number) => string) => (at: number) =>
    ({ transform: at === 1 ? "none" : transform(1 - at) });
  return [
    [place, moved((left) => `translate(${x * left}px, ${y * left}px) scale(${1 - (1 - size) * left})`)],
    [window, moved((left) => `translateY(${-hidden * left}px)`)],
    [page, moved((left) => `translateY(${hidden * left}px)`)],
    [face, (at) => ({ opacity: `${Math.max(0, 1 - at / 0.4)}` })],
  ];
}
