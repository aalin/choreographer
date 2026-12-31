// Movements that a finger can take over at any time, and that go on with its speed. All others are
// animations in the styles. Only `transform` and `opacity` change, so that they stay smooth.

import { hold } from "./latest";

/** How fast it gets there, in one millisecond. It never swings beyond its goal. */
const PULL = 0.035;
const FRAME = 1000 / 60;
const LONGEST = 1_500;
/** Nobody sees a smaller part of the way. */
const SMALLEST = 0.0005;

/** Like `--ease` in `base.css`, for movements that a script begins. */
export const EASE = "cubic-bezier(0.22, 0.9, 0.24, 1)";

/** The user has turned movement off. The styles know it themselves. */
export const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export type Look = { transform?: string; opacity?: string };

/** An element, and how it looks at each place on the way. */
export type Part = [element: HTMLElement, look: (at: number) => Look];

type Place = { at: number; speed: number };

/** Where something is on a way from 0 to `end`, such as a sheet from open to closed. */
export class Movement {
  private running?: { animations: Animation[]; path: (time: number) => Place; stop: () => void };

  constructor(
    private readonly parts: Part[],
    private at: number,
    private readonly end = 1,
    /** How far beyond both ends it can be put. */
    private readonly give = 0,
  ) {
    this.put(at);
  }

  /** Also while it moves. The speed is for one millisecond. */
  now(): Place {
    if (!this.running) return { at: this.at, speed: 0 };
    const { animations, path } = this.running;
    const { at, speed } = path(Number(animations[0]?.currentTime ?? 0));
    return { at: this.limit(at), speed };
  }

  /** Puts it somewhere at once, such as below the finger. */
  put(at: number) {
    this.running?.stop();
    this.at = this.limit(at);
    for (const [element, look] of this.parts) Object.assign(element.style, look(this.at));
  }

  /**
   * Lets it move on to `goal` with the speed that it has, or that the finger had. A goal beyond the
   * end makes it leave without slowing down there. Returns whether it arrived: something else can
   * take it over on the way.
   */
  to(goal: number, speed = this.now().speed): Promise<boolean> {
    const from = this.now().at;
    const end = this.limit(goal);
    this.put(end);
    if (from === end || isCalm()) {
      return Promise.resolve(true);
    }
    const path = spring(from, speed, goal);
    const places = [from];
    for (let time = FRAME; time < LONGEST; time += FRAME) {
      const at = this.limit(path(time).at);
      const left = (end - at) * Math.sign(end - from);
      if (left < SMALLEST) break;
      places.push(at);
    }
    places.push(end);
    const duration = (places.length - 1) * FRAME;
    const animations = this.parts.map(([element, look]) =>
      element.animate(places.map((at) => look(at) as Keyframe), duration),
    );
    const release = hold();
    return new Promise((resolve) => {
      const finish = (hasArrived: boolean) => {
        if (this.running !== running) return;
        this.running = undefined;
        release();
        for (const animation of animations) animation.cancel();
        resolve(hasArrived);
      };
      const running = { animations, path, stop: () => finish(false) };
      this.running = running;
      for (const animation of animations) animation.finished.catch(() => {});
      animations[0]?.finished.then(() => finish(true), () => {});
    });
  }

  private limit(at: number): number {
    return Math.min(this.end + this.give, Math.max(-this.give, at));
  }
}

/** Where something is after a time that a spring pulls to `goal`, without swinging. */
function spring(from: number, speed: number, goal: number): (time: number) => Place {
  const way = from - goal;
  const push = speed + PULL * way;
  return (time) => {
    const rest = Math.exp(-PULL * time);
    const left = way + push * time;
    return { at: goal + left * rest, speed: (push - PULL * left) * rest };
  };
}
