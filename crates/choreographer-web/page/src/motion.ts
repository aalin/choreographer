// Movements that need a script. All others are animations in the styles, and `base.css` ends those
// at once for people who want no movement.

const EASE = "cubic-bezier(0.22, 0.9, 0.24, 1)";

export function move(element: Element, frames: Keyframe[], duration: number) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  element.animate(frames, { duration, easing: EASE });
}

let tapped: DOMRect | undefined;

/** The next page grows out of this element. */
export function growFrom(element: Element) {
  tapped = element.getBoundingClientRect();
}

/** Lets a page grow out of what was tapped, if something was. */
export function grow(page: Element) {
  if (!tapped) return;
  const from = tapped;
  const to = page.getBoundingClientRect();
  tapped = undefined;
  const sides = [from.top - to.top, to.right - from.right, to.bottom - from.bottom, from.left - to.left];
  const inset = sides.map((side) => `${Math.max(0, side)}px`).join(" ");
  move(page, [{ clipPath: `inset(${inset} round 22px)` }, { clipPath: "inset(0 0 0 0 round 0)" }], 380);
}
