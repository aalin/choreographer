// Which images are beside an open one. This only calculates, so that Node can test it. `groups.ts` has
// the groups that the page shows.

import { addressOf } from "./history.ts";
import type { Route } from "./route";

/** Images that are shown together, such as those of one message. */
export type Group = {
  /** See `placeBelow`. */
  place: string;
  /** In their order, also those that are hidden. Each is there once. */
  images: string[];
};

/**
 * What an image is above, as a text. A sheet is the same above the Inbox and above each view of the
 * plan, and links do not always say which of them it is.
 */
export const placeBelow = (route: Route) =>
  addressOf({ ...route, isInbox: undefined, view: undefined, image: undefined, seen: undefined });

/** An agent can open the same image twice, but the address names only one. */
export const groupAt = (route: Route, images: string[]): Group =>
  ({ place: placeBelow(route), images: [...new Set(images)] });

/**
 * The images that belong to this one, which can be in several groups of the place. Then it is the
 * group that the user has opened it from. After a reload nobody knows that, so it is the first.
 * Alone if there is none.
 */
export function groupOf(groups: Map<object, Group>, opened: object | undefined, route: Route, image: string): string[] {
  const place = placeBelow(route);
  const own = opened && groups.get(opened);
  const found = [...(own ? [own] : []), ...groups.values()]
    .find((group) => group.place === place && group.images.includes(image));
  return found?.images ?? [image];
}

/** Those before and after it. There is none beyond the ends. */
export function besides(images: string[], image: string): { before?: string; after?: string } {
  const index = images.indexOf(image);
  return index < 0 ? {} : { before: images[index - 1], after: images[index + 1] };
}
