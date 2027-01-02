// Follows fingers, the mouse and the wheel that move and zoom something in all directions.
// `finger.ts` is for what moves in only one.

import type { Pull } from "./swipe";
import type { Point } from "./view";

export type Mover = {
  /** Something begins to pull, so everything else has to stop. Without `pull`, it is two fingers or the wheel. */
  onBegin: (pull?: Pull) => void;
  /** What was at `from` is at `to` now, and `factor` times as large. */
  onMove: (from: Point, to: Point, factor: number) => void;
  /** The speed is in pixels for one millisecond. The browser can also take the finger away. */
  onEnd: (speed: Point, isCancelled: boolean) => void;
  onDoubleTap: (at: Point) => void;
};

/** Less than this can also be a tap. A finger is less exact. */
const SLOP = { mouse: 4, touch: 8 };
/** The speed is that of the last moment: a finger that rests before it leaves has none. */
const MOMENT = 80;
/** Two taps so soon after each other and so close together are a double tap. */
const DOUBLE = { time: 320, way: 30 };
/** How much one pixel of a wheel zooms. Two fingers on a trackpad send much smaller steps. */
const WHEEL = 0.0016;
const PINCH = 0.01;
/** One step of a wheel, whatever it sends. */
const LONGEST = 120;
/** The height of a line, for a wheel that counts them. */
const LINE = 20;

/** Returns what ends it. */
export function followAll(element: HTMLElement, mover: Mover): () => void {
  const pointers = new Map<number, Point>();
  /** Where it began, until it is no tap any more. */
  let start: Point | undefined;
  let isMoving = false;
  /** The click that follows is not meant. */
  let hasMoved = false;
  let last: { time: number; at: Point }[] = [];
  let tap: { time: number; at: Point } | undefined;

  const pointOf = (event: MouseEvent): Point => {
    const { left, top } = element.getBoundingClientRect();
    return { x: event.clientX - left, y: event.clientY - top };
  };
  /** The middle of the fingers, and how far they are from each other. */
  const grip = (): { at: Point; size: number } => {
    const [one, other = one] = [...pointers.values()] as [Point, Point?];
    const at = { x: (one.x + other.x) / 2, y: (one.y + other.y) / 2 };
    // Fingers that nearly touch would zoom much too fast.
    return { at, size: Math.max(24, Math.hypot(one.x - other.x, one.y - other.y)) };
  };
  const begin = (pull?: Pull) => {
    isMoving = hasMoved = true;
    tap = undefined;
    // Otherwise it would end where the pointer leaves the element.
    for (const id of pointers.keys()) element.setPointerCapture(id);
    mover.onBegin(pull);
  };

  const onDown = (event: PointerEvent) => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (pointers.size === 0) {
      hasMoved = false;
      start = pointOf(event);
    }
    // A third finger changes nothing.
    if (pointers.size === 2) return;
    pointers.set(event.pointerId, pointOf(event));
    last = [];
    if (pointers.size === 2) begin();
  };
  const onMove = (event: PointerEvent) => {
    if (!pointers.has(event.pointerId)) return;
    const point = pointOf(event);
    if (!isMoving) {
      const slop = event.pointerType === "mouse" ? SLOP.mouse : SLOP.touch;
      if (Math.hypot(point.x - start!.x, point.y - start!.y) < slop) return;
      // From here, so that nothing jumps.
      pointers.set(event.pointerId, point);
      return begin({ from: start!, way: { x: point.x - start!.x, y: point.y - start!.y } });
    }
    const before = grip();
    pointers.set(event.pointerId, point);
    const now = grip();
    mover.onMove(before.at, now.at, now.size / before.size);
    if (pointers.size > 1) return;
    const time = event.timeStamp;
    last = [...last.filter((one) => time - one.time < MOMENT), { time, at: now.at }];
  };
  const onUp = (event: PointerEvent) => {
    if (!pointers.delete(event.pointerId)) return;
    if (pointers.size > 0) return void (last = []);
    const time = event.timeStamp;
    if (isMoving) {
      isMoving = false;
      const [oldest, newest] = [last.find((one) => time - one.time < MOMENT), last.at(-1)];
      const took = oldest && newest ? newest.time - oldest.time : 0;
      const speed = (axis: "x" | "y") => (took > 0 ? (newest!.at[axis] - oldest!.at[axis]) / took : 0);
      return mover.onEnd({ x: speed("x"), y: speed("y") }, event.type === "pointercancel");
    }
    if (event.type === "pointercancel") return;
    const at = pointOf(event);
    const isDouble = tap && time - tap.time < DOUBLE.time &&
      Math.hypot(at.x - tap.at.x, at.y - tap.at.y) < DOUBLE.way;
    tap = isDouble ? undefined : { time, at };
    if (!isDouble) return;
    // Its first tap has selected something already.
    hasMoved = true;
    mover.onDoubleTap(at);
  };
  const onClick = (event: MouseEvent) => {
    // One of the keyboard has no pointer before it.
    if (!hasMoved || event.detail === 0) return;
    hasMoved = false;
    event.stopPropagation();
    event.preventDefault();
  };
  const onWheel = (event: WheelEvent) => {
    event.preventDefault();
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 1 : LINE;
    const [x, y] = [event.deltaX * unit, event.deltaY * unit];
    const at = pointOf(event);
    mover.onBegin();
    // To the side it moves, as in the TUI. Shift with the wheel is also that.
    if (Math.abs(x) > Math.abs(y)) return mover.onMove(at, { x: at.x - x, y: at.y }, 1);
    if (event.shiftKey) return mover.onMove(at, { x: at.x - y, y: at.y }, 1);
    const way = Math.max(-LONGEST, Math.min(LONGEST, y));
    mover.onMove(at, at, Math.exp(-way * (event.ctrlKey ? PINCH : WHEEL)));
  };

  element.addEventListener("pointerdown", onDown);
  element.addEventListener("pointermove", onMove);
  element.addEventListener("pointerup", onUp);
  element.addEventListener("pointercancel", onUp);
  element.addEventListener("click", onClick, { capture: true });
  // Only this can keep the browser from zooming the page.
  element.addEventListener("wheel", onWheel, { passive: false });
  return () => {
    element.removeEventListener("pointerdown", onDown);
    element.removeEventListener("pointermove", onMove);
    element.removeEventListener("pointerup", onUp);
    element.removeEventListener("pointercancel", onUp);
    element.removeEventListener("click", onClick, { capture: true });
    element.removeEventListener("wheel", onWheel);
  };
}
