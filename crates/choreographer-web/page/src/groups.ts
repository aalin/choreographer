// The groups of images that the page shows now. Each row of previews says what is in it, and the viewer
// above it finds the images beside the open one here.

import { useLayoutEffect, useState } from "preact/hooks";
import { type Group, groupAt, groupOf } from "./beside";
import type { Route } from "./route";
import { Store, useStore } from "./store";

class Groups extends Store {
  readonly all = new Map<object, Group>();
  /** The one from which the user has opened an image last. */
  opened?: object;

  set(key: object, group: Group) {
    this.all.set(key, group);
    this.changed();
  }

  remove(key: object) {
    this.all.delete(key);
    this.changed();
  }
}

const groups = new Groups();

/** Says that these images are shown together at this place. Call the result when one is opened. */
export function useGroup(place: Route, images: string[]): () => void {
  const [key] = useState(() => ({}));
  const group = groupAt(place, images);
  useLayoutEffect(() => groups.set(key, group), [group.place, group.images.join(" ")]);
  useLayoutEffect(() => () => groups.remove(key), []);
  return () => (groups.opened = key);
}

/** The images that belong to the one that is open here, with itself. */
export function useImagesWith(route: Route, image: string): string[] {
  useStore(groups);
  return groupOf(groups.all, groups.opened, route, image);
}
