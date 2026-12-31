// A place that grows out of a card in the list below it, and shrinks back into it.

import type { ComponentChildren } from "preact";
import * as styles from "./growing.module.css";
import type { Part } from "./motion";

/** Like that of the card. */
const CORNER = 22;

/** What is in the element of a place. `growOutOf` finds its parts. */
export function Growing({ children }: { children: ComponentChildren }) {
  return (
    <div class={styles.window}>
      <div class={styles.page} tabIndex={-1}>
        {children}
        <div class={styles.face} aria-hidden="true" />
      </div>
    </div>
  );
}

/** From 0, the card, to 1, the place. `card` is the ID of the element with the card as its only child. */
export function growOutOf(card: string, place: HTMLElement): { parts: Part[]; onRest: () => void } {
  const window = place.firstElementChild as HTMLElement;
  const page = window.firstElementChild as HTMLElement;
  const face = page.lastElementChild as HTMLElement;
  const elements: Elements = [place, window, page, face];
  const item = document.getElementById(card);
  const parts = item ? partsOf(item, elements) : [fade(place)];
  // Not hidden, because the next touch can be for it.
  if (item) item.style.opacity = "0";
  const onRest = () => {
    for (const element of elements) element.removeAttribute("style");
    face.replaceChildren();
    if (item) item.style.opacity = "";
  };
  return { parts, onRest };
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
  // In a wide window, the page is a column in the middle of its place, and the card becomes that.
  const width = Math.min(to.width, parseFloat(getComputedStyle(place).getPropertyValue("--column")));
  const side = (to.width - width) / 2;
  const size = from.width / width;
  const x = from.left - to.left - side * size;
  const y = from.top - to.top;
  /** How much of the page is cut off at first. */
  const hidden = to.height - from.height / size;

  const copy = item.firstElementChild!.cloneNode(true) as HTMLElement;
  copy.removeAttribute("data-touched");
  copy.inert = true;
  copy.style.minHeight = "100%";
  face.replaceChildren(copy);
  Object.assign(face.style, {
    left: `${side}px`,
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
