// Finds the paths of files in texts. This only calculates, so that Node can test it. `path-link.tsx`
// draws them.

import type { ListedFile, Roots } from "./types";

/** All files, prepared once so that each word is found at once, however many there are. */
export type KnownFiles = {
  paths: ReadonlySet<string>;
  /** The path of the only file with this name, or nothing if several have it. */
  names: ReadonlyMap<string, string | undefined>;
  roots: Roots;
};

/** A file, and the lines that the text names. */
export type Target = { file: string; line?: number; lastLine?: number };

export function knownFilesOf(files: ListedFile[], leftOut: number, roots: Roots): KnownFiles {
  const paths = new Set<string>();
  const names = new Map<string, string | undefined>();
  for (const { path, kind } of files) {
    if (kind === "submodule") continue;
    paths.add(path);
    const name = path.slice(path.lastIndexOf("/") + 1);
    names.set(name, names.has(name) ? undefined : path);
  }
  // Another file with the same name can be among those that are missing.
  return { paths, names: leftOut > 0 ? new Map() : names, roots };
}

/** The path in the repository of a full path on the computer. */
function inRepository(path: string, { projects, worktrees }: Roots): string | undefined {
  const worktree = worktrees.find((root) => path.startsWith(root));
  // Its first part is the name of the worktree.
  if (worktree) return path.slice(path.indexOf("/", worktree.length) + 1);
  const project = projects.find((root) => path.startsWith(root));
  return project && path.slice(project.length);
}

function fileAt(path: string, { paths, names, roots }: KnownFiles): string | undefined {
  if (!path.includes("/")) return names.get(path);
  const own = path.startsWith("/") ? inRepository(path, roots) : path;
  return own !== undefined && paths.has(own) ? own : undefined;
}

/** The file that this text names as a whole, such as `src/orders.rs:12-20`. */
export function targetOf(text: string, known: KnownFiles): Target | undefined {
  const whole = fileAt(text, known);
  if (whole !== undefined) return { file: whole };
  // Some tools name the column, too.
  const [, path, first, last] = /^(.+?):(\d{1,7})(?:[-–](\d{1,7})|:\d{1,7})?$/.exec(text) ?? [];
  const file = path === undefined ? undefined : fileAt(path, known);
  const line = Number(first);
  if (file === undefined || line === 0) return undefined;
  return Number(last) > line ? { file, line, lastLine: Number(last) } : { file, line };
}

/** Whether a text can have a path. In a sentence, a word alone such as "check" is none. */
export const canHavePath = (text: string) => /\S[/.]\S/.test(text) || /(^|\s)[/.]\w/.test(text);

/** The parts of a sentence. Those with a target name a file. */
export function piecesIn(text: string, known: KnownFiles): { text: string; target?: Target }[] {
  const pieces: { text: string; target?: Target }[] = [];
  let done = 0;
  for (const { 0: word, index } of text.matchAll(/\S+/g)) {
    if (!/[/.]/.test(word)) continue;
    const before = /^[("'[{<„“‘«]*/.exec(word)![0].length;
    const path = word.slice(before).replace(/[)"'\]}>.,;:!?…“”’»]+$/, "");
    const target = /[/.]/.test(path) ? targetOf(path, known) : undefined;
    if (!target) continue;
    const start = index + before;
    if (start > done) pieces.push({ text: text.slice(done, start) });
    pieces.push({ text: path, target });
    done = start + path.length;
  }
  if (done < text.length) pieces.push({ text: text.slice(done) });
  return pieces;
}
