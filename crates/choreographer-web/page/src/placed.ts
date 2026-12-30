// Comments of the user on lines and files of finished work.

import type { EarlierComment, FromPage, PlacedComment } from "./types";

/** What a comment is about. Never has any code, because it is kept in the browser. */
export type Place = {
  /** The positions are those in this commit. In others, the same line can be somewhere else. */
  commit: string;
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

export const keyOf = ({ commit, file, line }: Place) => `${commit} ${file} ${line}`;

/** Such as `src/review.rs:12`, as in the TUI. */
export const nameOf = ({ name, number }: Place) => (number === null ? name : `${name}:${number}`);

export const find = (all: Placed[], place: Place) => all.find((one) => keyOf(one) === keyOf(place));

/** An empty comment is removed. */
export function put(all: Placed[], comment: Placed): Placed[] {
  const text = comment.text.trim();
  const others = all.filter((one) => keyOf(one) !== keyOf(comment));
  return text ? [...others, { ...comment, text }] : others;
}

/** In the order of the changes. */
export function sorted(all: Placed[]): Placed[] {
  return [...all].sort((a, b) => a.file - b.file || (a.line ?? -1) - (b.line ?? -1));
}

export const isSame = (some: Placed[], others: Placed[]) =>
  some.length === others.length && some.every((one, index) => one === others[index]);

export const count = (comments: number) => `${comments} ${comments === 1 ? "comment" : "comments"}`;

/** What the request says about them. */
export function requested(all: Placed[], commit: string): { placed: PlacedComment[]; earlier: EarlierComment[] } {
  const now = all.filter((one) => one.commit === commit);
  const earlier = sorted(all.filter((one) => one.commit !== commit));
  return {
    placed: now.map(({ file, line, text }) => ({ file, line, text })),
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
