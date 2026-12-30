// Comments of the user on lines and files of finished work.

import type { ChangedFile, EarlierComment, FromPage, Line, PlacedComment } from "./types";

/** What a comment is about. Never has any code, because it is kept in the browser. */
export type Place = {
  /** The positions are those in this commit. In others, the same line can be somewhere else. */
  commit: string;
  /** And there those in what is new since the last review. Without it, in all changes. */
  isNew?: boolean;
  file: number;
  /** Nothing for the whole file. */
  line: number | null;
  /** The name of the file, and the number of the line in it, for the user. */
  name: string;
  number: number | null;
  isRemoved: boolean;
};

/** Never changes: another text makes another object, so that only its part is drawn again. */
export type Placed = Place & { text: string };

/** What the keys of all places in a file begin with. */
export const prefixOf = ({ commit, isNew, file }: Pick<Place, "commit" | "isNew" | "file">) =>
  `${commit} ${isNew ? "new " : ""}${file} `;

export const keyOf = (place: Place) => `${prefixOf(place)}${place.line}`;

/** Such as `src/review.rs:12`, as in the TUI. */
export const nameOf = ({ name, number }: Place) => (number === null ? name : `${name}:${number}`);

export const find = (all: Placed[], place: Place) => all.find((one) => keyOf(one) === keyOf(place));

/** An empty comment is removed. */
export function put(all: Placed[], comment: Placed): Placed[] {
  const text = comment.text.trim();
  const others = all.filter((one) => keyOf(one) !== keyOf(comment));
  return text ? [...others, { ...comment, text }] : others;
}

/** In the order of the changes, and those on the new changes last. */
export function sorted(all: Placed[]): Placed[] {
  return [...all].sort((a, b) =>
    Number(!!a.isNew) - Number(!!b.isNew) || a.file - b.file || (a.line ?? -1) - (b.line ?? -1));
}

/** The changes of a commit as the user sees them: all of them, or only the new ones. */
export type View = { commit: string; isNew: boolean; files: ChangedFile[] };

/** Where a view shows a place of this commit. Nothing if its line is only in the other view. */
export function placeIn<P extends Place>(view: View, other: View | undefined, place: P): P | undefined {
  if (!!place.isNew === view.isNew) return place;
  const file = view.files.findIndex((one) => one.name === place.name);
  if (file < 0) return undefined;
  const there = { ...place, isNew: view.isNew, file };
  if (place.line === null) return there;
  const { lines } = view.files[file]!;
  let line = -1;
  if (!place.isRemoved) {
    // Both lead to the same files, so the numbers are the same.
    line = lines.findIndex(({ kind, number }) => kind !== "removed" && number === place.number);
  } else {
    // The number is that of the file before, and this is not the same one.
    const others = other?.files[place.file]?.lines;
    const text = others?.[place.line]?.text;
    if (!others || text === undefined) return undefined;
    const gap = gapOf(others, place.line);
    line = lines.findIndex((one, index) => one.kind === "removed" && one.text === text && gapOf(lines, index) === gap);
  }
  return line < 0 ? undefined : { ...there, line };
}

/** Between which lines of the new file a line was removed, and how many with its text come before. */
function gapOf(lines: Line[], index: number): string {
  let same = 0;
  let first = lines[index]!;
  for (let at = index - 1; at >= 0; at--) {
    const line = lines[at]!;
    if (line.kind === "note") continue;
    if (line.kind === "hunk") break;
    if (line.kind !== "removed") return `after ${line.number}, ${same}`;
    if (line.text === lines[index]!.text) same++;
    first = line;
  }
  return `from ${first.number}, ${same}`;
}

export type Spread = {
  /** With their places in this view. */
  shown: Placed[];
  /** Those on this commit that only the other view can show. */
  hidden: Placed[];
  /** By the keys in this view: the comments of the other one, as the user wrote them. */
  originals: Map<string, Placed>;
};

/** Finds the places of all comments on the commit of this view. */
export function spread(all: Placed[], view: View, other: View | undefined): Spread {
  const result: Spread = { shown: [], hidden: [], originals: new Map() };
  const taken = new Set<string>();
  const here = all.filter((one) => one.commit === view.commit);
  const isOwn = (one: Placed) => !!one.isNew === view.isNew;
  // A line shows one comment, and its own comes first.
  for (const one of [...here.filter(isOwn), ...here.filter((one) => !isOwn(one))]) {
    const place = placeIn(view, other, one);
    if (!place || taken.has(keyOf(place))) {
      result.hidden.push(one);
      continue;
    }
    taken.add(keyOf(place));
    result.shown.push(place);
    if (place !== one) result.originals.set(keyOf(place), one);
  }
  return result;
}

export const isSame = (some: Placed[], others: Placed[]) =>
  some.length === others.length && some.every((one, index) => one === others[index]);

export const count = (comments: number) => `${comments} ${comments === 1 ? "comment" : "comments"}`;

/** What the request says about them. */
export function requested(all: Placed[], commit: string): { placed: PlacedComment[]; earlier: EarlierComment[] } {
  const now = all.filter((one) => one.commit === commit);
  const earlier = sorted(all.filter((one) => one.commit !== commit));
  return {
    placed: now.map(({ file, line, text, isNew = false }) => ({ file, line, text, is_new: isNew })),
    earlier: earlier.map(({ name, number, isRemoved, text }) => ({
      file: name,
      number,
      is_removed: isRemoved,
      text,
    })),
  };
}

/** The server takes no more. The same as `MAX_BODY` in `server.rs`. */
const LONGEST = 64 * 1024;

/** By how many bytes a request is too long. */
export const tooLongBy = (request: FromPage) =>
  Math.max(0, new TextEncoder().encode(JSON.stringify(request)).length - LONGEST);
