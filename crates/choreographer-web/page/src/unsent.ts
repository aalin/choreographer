// The images that the user has added and that are not sent yet. The drafts in `drafts.ts` only have
// their keys, and the images themselves are in IndexedDB: phones drop pages in the background, also
// while the camera is open.

import { hold } from "./latest";

export type Unsent = {
  /** Nobody else has the same, also not another tab. */
  key: string;
  name: string;
};

type Record = { blob: Blob; at: number };

const DATABASE = "unsent images";
const IMAGES = "images";
/** A draft goes with its tab, and nothing says so. Its images stay for this time, in milliseconds. */
const LIFETIME = 7 * 24 * 60 * 60 * 1000;

const here = new Map<string, { blob: Blob; url: string }>();
/** Those that are only in this page. It must not load itself again until they are gone. */
const unstored = new Map<string, () => void>();

export const blobOf = (key: string) => here.get(key)?.blob;
/** An address to show it, as long as it is there. */
export const urlOf = (key: string) => here.get(key)?.url;

function finished<Result>(request: IDBRequest<Result>): Promise<Result> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

let opened: Promise<IDBDatabase> | undefined;

/** Fails if the browser stores nothing, such as in a private window. */
async function open(): Promise<IDBDatabase> {
  const request = indexedDB.open(DATABASE, 1);
  request.onupgradeneeded = () => request.result.createObjectStore(IMAGES);
  const database = await finished(request);
  // The browser can close it. The next use opens it again.
  database.onclose = () => (opened = undefined);
  removeOld(database.transaction(IMAGES, "readwrite").objectStore(IMAGES));
  return database;
}

function removeOld(images: IDBObjectStore) {
  const request = images.openCursor();
  request.onsuccess = () => {
    const cursor = request.result;
    if (!cursor) return;
    if ((cursor.value as Record).at < Date.now() - LIFETIME) cursor.delete();
    cursor.continue();
  };
}

/** Does something with the stored images, and waits until it is really done. */
async function use<Result>(work: (images: IDBObjectStore) => IDBRequest<Result>): Promise<Result> {
  opened ??= open();
  const failed = () => (opened = undefined);
  const database = await opened.catch((error) => {
    failed();
    throw error;
  });
  const transaction = database.transaction(IMAGES, "readwrite");
  const request = work(transaction.objectStore(IMAGES));
  await new Promise<void>((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onabort = transaction.onerror = () => reject(transaction.error);
  });
  return request.result;
}

function put(key: string, blob: Blob) {
  if (!here.has(key)) here.set(key, { blob, url: URL.createObjectURL(blob) });
}

/** Everything works without the storage, but only until the page is loaded again. */
export async function keepImage(key: string, blob: Blob) {
  put(key, blob);
  try {
    await use((images) => images.put({ blob, at: Date.now() } satisfies Record, key));
  } catch {
    if (here.has(key)) unstored.set(key, hold());
  }
}

export function dropImage(key: string) {
  const image = here.get(key);
  if (image) URL.revokeObjectURL(image.url);
  here.delete(key);
  unstored.get(key)?.();
  unstored.delete(key);
  // If this fails, it goes when it is old.
  use((images) => images.delete(key)).catch(() => {});
}

/** Reads those that are not here from the storage. Returns those that are gone. */
export async function bringBack(keys: string[]): Promise<Set<string>> {
  const missing = new Set<string>();
  for (const key of keys) {
    if (here.has(key)) continue;
    const found = await use((images) => images.get(key) as IDBRequest<Record | undefined>).catch(() => undefined);
    if (found) put(key, found.blob);
    else missing.add(key);
  }
  return missing;
}
