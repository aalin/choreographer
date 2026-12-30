// Follows a finger that pulls something along one direction. The browser scrolls with all others.

/** Less than this can also be a tap. */
const SLOP = 4;
/** The speed is that of the last moment: a finger that rests before it leaves has none. */
const MOMENT = 80;

export type Follower = {
  axis: "x" | "y";
  /**
   * Whether a movement that begins on this element is for us. `way` is its first step, and says the
   * direction, and `start` is where the finger was put down. It is asked once, so scrolling never
   * turns into pulling.
   */
  isOurs: (from: Element, way: number, isMouse: boolean, start: Point) => boolean;
  onBegin: () => void;
  /** How far the finger is from where it began, in pixels. */
  onMove: (way: number) => void;
  /** The speed is in pixels for one millisecond. */
  onEnd: (way: number, speed: number) => void;
  /** Something else has interrupted it, such as a second finger. */
  onCancel: () => void;
};

type Point = { clientX: number; clientY: number };

/** Returns what ends it. */
export function follow(element: HTMLElement, follower: Follower): () => void {
  const { axis, isOurs, onBegin, onMove, onEnd, onCancel } = follower;
  let from: { target: Element; point: Point; isMouse: boolean } | undefined;
  /** Where it became ours, so that nothing jumps. */
  let start: number | undefined;
  let last: { time: number; place: number }[] = [];

  const placeOf = (point: Point) => (axis === "x" ? point.clientX : point.clientY);

  const move = (point: Point, time: number): boolean => {
    if (!from) return false;
    const place = placeOf(point);
    if (start === undefined) {
      const x = point.clientX - from.point.clientX;
      const y = point.clientY - from.point.clientY;
      const [way, other] = axis === "x" ? [x, y] : [y, x];
      if (Math.max(Math.abs(way), Math.abs(other)) < SLOP) return false;
      if (Math.abs(way) <= Math.abs(other) || !isOurs(from.target, way, from.isMouse, from.point)) {
        from = undefined;
        return false;
      }
      start = place;
      onBegin();
    }
    last = [...last.filter((one) => time - one.time < MOMENT), { time, place }];
    onMove(place - start);
    return true;
  };
  const end = (time?: number) => {
    const began = start;
    from = start = undefined;
    const newest = last.at(-1);
    const oldest = last.find((one) => time !== undefined && time - one.time < MOMENT);
    last = [];
    if (began === undefined || !newest) return;
    if (time === undefined) return onCancel();
    const speed = oldest && time > oldest.time ? (newest.place - oldest.place) / (time - oldest.time) : 0;
    onEnd(newest.place - began, speed);
  };

  const onTouchStart = (event: TouchEvent) => {
    const touch = event.touches[0];
    if (event.touches.length !== 1 || !touch) return end();
    const target = event.target as Element;
    from = { target, point: touch, isMouse: false };
    // Here, because the page can replace the element meanwhile.
    const over = (event: Event) => {
      target.removeEventListener("touchend", over);
      target.removeEventListener("touchcancel", over);
      end(event.type === "touchend" ? event.timeStamp : undefined);
    };
    target.addEventListener("touchend", over);
    target.addEventListener("touchcancel", over);
  };
  const onTouchMove = (event: TouchEvent) => {
    const touch = event.touches[0];
    if (touch && move(touch, event.timeStamp) && event.cancelable) event.preventDefault();
  };

  const onMouseMove = (event: PointerEvent) => void move(event, event.timeStamp);
  const onMouseUp = (event: PointerEvent) => {
    removeEventListener("pointermove", onMouseMove);
    removeEventListener("pointerup", onMouseUp);
    end(event.timeStamp);
  };
  const onMouseDown = (event: PointerEvent) => {
    if (event.pointerType !== "mouse" || event.button !== 0) return;
    from = { target: event.target as Element, point: event, isMouse: true };
    addEventListener("pointermove", onMouseMove);
    addEventListener("pointerup", onMouseUp);
  };

  element.addEventListener("touchstart", onTouchStart, { passive: true });
  // Only this can keep the browser from scrolling, and only with the first movement.
  element.addEventListener("touchmove", onTouchMove, { passive: false });
  element.addEventListener("pointerdown", onMouseDown);
  return () => {
    element.removeEventListener("touchstart", onTouchStart);
    element.removeEventListener("touchmove", onTouchMove);
    element.removeEventListener("pointerdown", onMouseDown);
    removeEventListener("pointermove", onMouseMove);
    removeEventListener("pointerup", onMouseUp);
  };
}
