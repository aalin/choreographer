// How far the pill in the bar is stretched on its way between two places. Both ends are this far from
// its middle, in places. It depends only on where it is and never jumps, also if a finger takes it
// over or it gets another goal on the way.

export type Stretch = (at: number) => number;

/** From one place to the next: the end in front hurries ahead, and the other one follows. */
const besides: Stretch = (at) => {
  const part = at - Math.floor(at);
  return part * (1 - part);
};

/** Below a finger that takes it over at `from`, where it was stretched by `before`. */
export function pulled(from: number, before: number): Stretch {
  const more = before - besides(from);
  return (at) => besides(at) + more * Math.max(0, 1 - 2 * Math.abs(at - from));
}

/** On its own to `goal`, in one piece, however many places are between them. */
export function sent(from: number, goal: number, before: number): Stretch {
  const way = Math.abs(goal - from);
  // A long way would make it wider than the eye can follow.
  const most = Math.min(way, Math.sqrt(way));
  return (at) => {
    const part = way === 0 ? 1 : Math.min(1, Math.max(0, (at - from) / (goal - from)));
    return (1 - part) * (before + part * most);
  };
}
