// Where the user looks in the graph, and how that moves: at once below a finger, or on its own.

import { between, type Point, type View } from "./view";

/** How long a movement on its own takes, in milliseconds. */
const DURATION = 260;
/** How quickly the graph slows down after a finger has pushed it, in one millisecond. */
const FRICTION = 0.004;
/** Pixels in one millisecond. Slower ones are over. */
const SLOWEST = 0.02;

const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export class Camera {
  private at: View = { scale: 1, x: 0, y: 0 };
  private frame = 0;
  /** What moves on its own. Returns whether it goes on. */
  private step?: (time: number) => boolean;
  private readonly draw: () => void;

  /** `draw` is called at most once for each frame. */
  constructor(draw: () => void) {
    this.draw = draw;
  }

  now(): View {
    return this.at;
  }

  /** Is there at once, and ends every other movement. */
  put(view: View) {
    this.step = undefined;
    this.at = view;
    this.request();
  }

  /** Goes there on its own. */
  glide(to: View) {
    if (isCalm()) return this.put(to);
    const from = this.at;
    let start: number | undefined;
    this.step = (time) => {
      start ??= time;
      const part = Math.min(1, (time - start) / DURATION);
      this.at = part === 1 ? to : between(from, to, 1 - (1 - part) ** 3);
      return part < 1;
    };
    this.request();
  }

  /** Goes on with the speed of the finger. `limit` keeps it where it can be. */
  push(speed: Point, limit: (view: View) => View) {
    if (isCalm()) return;
    let { x, y } = speed;
    let last: number | undefined;
    this.step = (time) => {
      const passed = time - (last ?? time);
      last = time;
      const next = { ...this.at, x: this.at.x + x * passed, y: this.at.y + y * passed };
      this.at = limit(next);
      // At an end, it does not go on.
      if (this.at.x !== next.x) x = 0;
      if (this.at.y !== next.y) y = 0;
      const rest = Math.exp(-FRICTION * passed);
      [x, y] = [x * rest, y * rest];
      return Math.hypot(x, y) > SLOWEST;
    };
    this.request();
  }

  /** Draws it again where it is, such as in another size of the window. */
  request() {
    this.frame ||= requestAnimationFrame((time) => {
      this.frame = 0;
      if (this.step && !this.step(time)) this.step = undefined;
      this.draw();
      if (this.step) this.request();
    });
  }

  end() {
    cancelAnimationFrame(this.frame);
    // Otherwise the next request would wait for it forever.
    this.frame = 0;
    this.step = undefined;
  }
}
