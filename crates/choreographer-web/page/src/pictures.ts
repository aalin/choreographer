// Loads the images of the conversation. An address cannot carry the secret of this device, so the
// bytes are read with `fetch` and shown as a `blob:`.

import { useEffect, useReducer } from "preact/hooks";
import { readImage } from "./api";
import type { ImageId, ProjectId } from "./types";

/** How many are loaded at the same time. */
const AT_ONCE = 2;
/** How many stay in memory that nobody looks at. */
const MOST = 20;

type Picture = {
  project: ProjectId;
  image: ImageId;
  url?: string;
  isLoading?: boolean;
  hasFailed?: boolean;
  /** Draws again what shows it. */
  shown: Set<() => void>;
};

/** Those that were wanted last are at the end. */
const all = new Map<string, Picture>();
let loading = 0;

function pictureOf(project: ProjectId, image: ImageId): Picture {
  const key = `${project} ${image}`;
  const picture = all.get(key) ?? { project, image, shown: new Set() };
  all.delete(key);
  all.set(key, picture);
  return picture;
}

function change(picture: Picture, change: Partial<Picture>) {
  Object.assign(picture, change);
  for (const draw of picture.shown) draw();
}

function loadNext() {
  for (const picture of all.values()) {
    if (loading >= AT_ONCE) return;
    const { url, isLoading, hasFailed, shown } = picture;
    if (!url && !isLoading && !hasFailed && shown.size > 0) void load(picture);
  }
}

async function load(picture: Picture) {
  loading += 1;
  picture.isLoading = true;
  const blob = await readImage(picture.project, picture.image).catch(() => undefined);
  loading -= 1;
  picture.isLoading = false;
  // It can be there already, see `give`.
  if (!picture.url) change(picture, blob ? { url: URL.createObjectURL(blob) } : { hasFailed: true });
  tidy();
  loadNext();
}

function tidy() {
  const unused = [...all].filter(([, { shown, isLoading }]) => shown.size === 0 && !isLoading);
  for (const [key, { url }] of unused.slice(0, Math.max(0, unused.length - MOST))) {
    if (url) URL.revokeObjectURL(url);
    all.delete(key);
  }
}

/** An image that this page has sent itself. */
export function give(project: ProjectId, image: ImageId, blob: Blob) {
  const picture = pictureOf(project, image);
  if (!picture.url) change(picture, { url: URL.createObjectURL(blob), hasFailed: false });
  tidy();
}

type Shown = {
  url?: string;
  hasFailed: boolean;
  onRetry: () => void;
  /** The browser cannot show it. */
  onBroken: () => void;
};

/** The image, as long as it `isWanted`. Then it also stays in memory. */
export function usePicture(project: ProjectId, image: ImageId, isWanted: boolean): Shown {
  const [, draw] = useReducer((count: number, _: void) => count + 1, 0);
  useEffect(() => {
    if (!isWanted) return;
    const picture = pictureOf(project, image);
    const drawThis = () => draw();
    // Perhaps there was no connection the last time.
    if (picture.shown.size === 0) picture.hasFailed = false;
    picture.shown.add(drawThis);
    drawThis();
    loadNext();
    return () => {
      picture.shown.delete(drawThis);
      tidy();
    };
  }, [project, image, isWanted]);
  const picture = isWanted ? all.get(`${project} ${image}`) : undefined;
  return {
    url: picture?.url,
    hasFailed: !!picture?.hasFailed,
    onRetry: () => {
      change(pictureOf(project, image), { hasFailed: false });
      loadNext();
    },
    onBroken: () => {
      const picture = pictureOf(project, image);
      if (picture.url) URL.revokeObjectURL(picture.url);
      change(picture, { url: undefined, hasFailed: true });
    },
  };
}
