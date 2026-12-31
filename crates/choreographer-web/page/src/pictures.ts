// Loads the images of the conversation, of the repository, and those that agents opened. An address
// cannot carry the secret of this device, so the bytes are read with `fetch` and shown as a `blob:`.

import { useEffect, useReducer } from "preact/hooks";
import { Gone, readFileImage, readImage } from "./api";
import type { ImageId, ProjectId } from "./types";

/** How many are loaded at the same time. */
const AT_ONCE = 2;
/** How many stay in memory that nobody looks at. */
const MOST = 20;

export type Source = {
  /** The only one like it. */
  key: string;
  read: () => Promise<Blob>;
  /** Another one can have another content. Without it, any is good enough. */
  version?: string;
};

/** An image of the conversation. It never changes. */
export const sentImage = (project: ProjectId, image: ImageId): Source =>
  ({ key: `${project} ${image}`, read: () => readImage({ type: "sent", project, image }) });

/** An image that an agent opened. Its name comes from its content. */
export const seenImage = (project: ProjectId, file: string): Source =>
  ({ key: `${project} seen ${file}`, read: () => readImage({ type: "seen", project, file }) });

/** An image of the repository, as it is in this commit or a newer one. */
export const fileImage = (project: ProjectId, path: string, commit?: string | null): Source =>
  ({ key: `${project} file ${path}`, read: () => readFileImage(project, path), version: commit ?? undefined });

type Picture = {
  source: Source;
  version?: string;
  /** There is a newer version. This one is shown until that is there. */
  isOld?: boolean;
  url?: string;
  /** Of the content behind `url`, such as `image/png`. */
  type?: string;
  isLoading?: boolean;
  hasFailed?: boolean;
  isGone?: boolean;
  /** Draws again what shows it. */
  shown: Set<() => void>;
};

/** Those that were wanted last are at the end. */
const all = new Map<string, Picture>();
let loading = 0;

function pictureOf(source: Source): Picture {
  const { key } = source;
  const picture = all.get(key) ?? { source, version: source.version, shown: new Set() };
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
    const { url, isOld, isLoading, hasFailed, isGone, shown } = picture;
    if ((!url || isOld) && !isLoading && !hasFailed && !isGone && shown.size > 0) void load(picture);
  }
}

async function load(picture: Picture) {
  loading += 1;
  picture.isLoading = true;
  const isNewer = picture.isOld;
  picture.isOld = false;
  const read = await picture.source.read().then(
    (blob) => ({ url: URL.createObjectURL(blob), type: blob.type }),
    (error: unknown) => (error instanceof Gone ? { isGone: true } : { hasFailed: true }),
  );
  loading -= 1;
  picture.isLoading = false;
  // Then the next that shows it tries again.
  if (isNewer && !("url" in read)) picture.version = undefined;
  if (isNewer && "url" in read && picture.url) {
    URL.revokeObjectURL(picture.url);
    picture.url = undefined;
  }
  // It can be there already, see `give`.
  if (!picture.url) change(picture, read);
  else if ("url" in read) URL.revokeObjectURL(read.url);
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
  const picture = pictureOf(sentImage(project, image));
  if (!picture.url) change(picture, { url: URL.createObjectURL(blob), type: blob.type, hasFailed: false });
  tidy();
}

type Shown = {
  url?: string;
  /** Of its content, such as `image/png`. */
  type?: string;
  hasFailed: boolean;
  /** It is not kept any more. */
  isGone: boolean;
  onRetry: () => void;
  /** The browser cannot show it. */
  onBroken: () => void;
};

/** The image, as long as it `isWanted`. Then it also stays in memory. */
export function usePicture(source: Source, isWanted: boolean): Shown {
  const { key, version } = source;
  const [, draw] = useReducer((count: number, _: void) => count + 1, 0);
  useEffect(() => {
    if (!isWanted) return;
    const picture = pictureOf(source);
    if (version && picture.version !== version) {
      picture.version = version;
      picture.isOld = !!picture.url || picture.isLoading;
      picture.hasFailed = false;
    }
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
  }, [key, version, isWanted]);
  const picture = isWanted ? all.get(key) : undefined;
  return {
    url: picture?.url,
    type: picture?.type,
    hasFailed: !!picture?.hasFailed,
    isGone: !!picture?.isGone,
    onRetry: () => {
      change(pictureOf(source), { hasFailed: false });
      loadNext();
    },
    onBroken: () => {
      const picture = pictureOf(source);
      if (picture.url) URL.revokeObjectURL(picture.url);
      change(picture, { url: undefined, hasFailed: true });
    },
  };
}
