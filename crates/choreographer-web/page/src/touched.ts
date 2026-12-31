// How the whole page reacts to a touch. `base.css` has the styles.

/** All of these react, also those of later pages. */
const REACTS = "a, button:enabled, summary, label:has(input:enabled), " +
  '[role="treeitem"], [role="button"]:not([aria-disabled="true"] *)';
/** What somebody may want to copy or write. The same as in `base.css`. */
const TEXTS = ".can-select, code, input, textarea";
/** A finger that moves on wants to scroll. */
const SLOP = 8;
/** Otherwise nobody would see a quick tap. */
const SHORTEST = 90;

let touched: { element: HTMLElement; x: number; y: number; time: number } | undefined;
let isTouch = false;

function release() {
  if (!touched) return;
  const { element, time } = touched;
  touched = undefined;
  const isOver = () => touched?.element !== element && element.removeAttribute("data-touched");
  setTimeout(isOver, Math.max(0, SHORTEST - (performance.now() - time)));
}

const isText = (event: Event) => event.target instanceof Element && !!event.target.closest(TEXTS);

/** `:active` comes late on phones, and stays while the finger scrolls. */
export function reactToTouches() {
  const passive = { capture: true, passive: true };
  addEventListener("pointerdown", (event) => {
    isTouch = event.pointerType !== "mouse";
    if (!event.isPrimary || event.button !== 0 || !(event.target instanceof Element)) return;
    release();
    const element = event.target.closest<HTMLElement>(REACTS);
    if (!element) return;
    touched = { element, x: event.clientX, y: event.clientY, time: performance.now() };
    element.setAttribute("data-touched", "");
  }, passive);
  addEventListener("pointermove", (event) => {
    if (!touched || !event.isPrimary) return;
    if (Math.hypot(event.clientX - touched.x, event.clientY - touched.y) > SLOP) release();
  }, passive);
  addEventListener("pointerup", release, passive);
  addEventListener("pointercancel", release, passive);
  // A long press opens the menu of the browser only for texts. A mouse keeps its menu.
  addEventListener("contextmenu", (event) => isTouch && !isText(event) && event.preventDefault());
  addEventListener("dragstart", (event) => !isText(event) && event.preventDefault());
}
