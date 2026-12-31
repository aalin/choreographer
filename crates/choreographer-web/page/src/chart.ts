// The calculations for the chart of the usage. They need no browser, so that Node can test them.

/** The column that is nearest to a place, in pixels from the left end of all. */
export function nearest(x: number, width: number, count: number): number {
  return Math.min(count - 1, Math.max(0, Math.floor((x / width) * count)));
}

/** Where a key leads from the chosen column. Nothing if it is no key for that. */
export function columnAfter(key: string, chosen: number | undefined, count: number): number | undefined {
  const last = count - 1;
  switch (key) {
    case "ArrowLeft":
      return Math.max(0, (chosen ?? count) - 1);
    case "ArrowRight":
      return Math.min(last, (chosen ?? -1) + 1);
    case "Home":
      return 0;
    case "End":
      return last;
    default:
      return undefined;
  }
}

/** Between two names, in pixels. */
const GAP = 10;
/** More would be hard to read. */
const MOST = 7;
/** The distances that hours and days are counted in. */
const STEPS = [1, 2, 3, 4, 6, 12];

export type Label = { index: number; left: number };

/**
 * Which columns have a name below them, and where that begins: as many as have room, always with the
 * same distance. `widths` are those of all names. The last column counts first, or for hours the
 * first one.
 */
export function labelsOf(widths: number[], width: number, isFromStart: boolean): Label[] {
  const count = widths.length;
  const slot = width / count;
  const place = (index: number): Label => {
    const own = widths[index]!;
    const middle = (index + 0.5) * slot;
    return { index, left: Math.max(0, Math.min(width - own, middle - own / 2)) };
  };
  for (const step of STEPS) {
    const start = isFromStart ? 0 : (count - 1) % step;
    const labels: Label[] = [];
    for (let index = start; index < count; index += step) labels.push(place(index));
    const fits = labels.every(({ left }, at) => {
      const before = labels[at - 1];
      return !before || before.left + widths[before.index]! + GAP <= left;
    });
    if (fits && labels.length <= MOST) return labels;
  }
  return count > 0 ? [place(isFromStart ? 0 : count - 1)] : [];
}
