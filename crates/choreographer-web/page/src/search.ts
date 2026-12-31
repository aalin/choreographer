// Finds files by parts of their paths. This only calculates, so that Node can test it.
// `found-files.tsx` draws it.

import type { FileKind, ListedFile } from "./types";

/** A file, prepared once so that each search is quick. */
export type Searchable = {
  /** The only one like it, also if two paths became the same text. */
  key: string;
  path: string;
  /** The path as it is shown. It is what is searched. */
  shown: string;
  /** The same in lower case, with each letter at the same place. */
  low: string;
  /** Where its name begins. */
  nameAt: number;
  kind: FileKind;
};

/** From where to where, in the path as it is shown. */
export type Range = [start: number, end: number];

/** A few letters get longer in lower case. They stay as they are, or all after them would move. */
function lower(text: string): string {
  const low = text.toLowerCase();
  if (low.length === text.length) return low;
  return Array.from(text, (letter) => {
    const small = letter.toLowerCase();
    return small.length === letter.length ? small : letter;
  }).join("");
}

export const searchableOf = (files: ListedFile[]): Searchable[] =>
  files.map(({ path, shown = path, kind = "file" }, index) =>
    ({ key: path === files[index - 1]?.path ? `${path}\0${index}` : path, path, shown, low: lower(shown), nameAt: shown.lastIndexOf("/") + 1, kind }));

/** What the user has written, as the parts that must all occur. */
export const wordsIn = (text: string): string[] => lower(text).split(/\s+/).filter(Boolean);

/** Where a word reaches into the name, also if it begins in the folder. -1 if it does not. */
const inName = ({ low, nameAt }: Searchable, word: string) =>
  low.indexOf(word, Math.max(0, nameAt - word.length + 1));

/**
 * All files with all words in their paths. First those with the most words in their names, then the
 * shorter paths. Otherwise they keep their order.
 */
export function search(files: Searchable[], words: string[]): Searchable[] {
  /** By how many words are not in the name, then by the length of the path. */
  const groups: Searchable[][][] = words.map(() => []);
  groups.push([]);
  next: for (const file of files) {
    let missing = 0;
    for (const word of words) {
      if (inName(file, word) >= 0) continue;
      if (!file.low.includes(word)) continue next;
      missing += 1;
    }
    (groups[missing]![file.low.length] ??= []).push(file);
  }
  // `flat` leaves out the lengths that no path has.
  return groups.flat(2);
}

/** What to mark in a file that was found: one place for each word, in the name if it is there. */
export function marksIn(file: Searchable, words: string[]): Range[] {
  const ranges = words.map((word): Range => {
    const at = inName(file, word);
    const start = at >= 0 ? at : file.low.indexOf(word);
    return [start, start + word.length];
  });
  const marks: Range[] = [];
  for (const [start, end] of ranges.sort(([one], [other]) => one - other)) {
    const last = marks.at(-1);
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else marks.push([start, end]);
  }
  return marks;
}

/** A part of a text cut at its marks. The ranges count from the beginning of the whole text. */
export function piecesOf(text: string, from: number, marks: Range[]): { text: string; isMarked: boolean }[] {
  const pieces: { text: string; isMarked: boolean }[] = [];
  let done = 0;
  const add = (end: number, isMarked: boolean) => {
    if (end > done) pieces.push({ text: text.slice(done, end), isMarked });
    done = Math.max(done, end);
  };
  for (const [start, end] of marks) {
    add(Math.min(text.length, start - from), false);
    add(Math.min(text.length, end - from), true);
  }
  add(text.length, false);
  return pieces;
}
