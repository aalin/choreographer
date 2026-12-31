// The tree of all files, its rows that are visible, and the columns down to a folder. This only
// calculates, so that Node can test it. `file-tree.tsx` and `columns.tsx` draw it.

import type { FileKind, ListedFile } from "./types";

export type Folder = {
  path: string;
  /** To show. The path can contain anything. */
  name: string;
  /** By the names in their paths. */
  folders: Map<string, Folder>;
  files: File[];
  /** Whether both are in their order. A folder is only sorted when somebody opens it. */
  isSorted: boolean;
};

export type File = { path: string; name: string; kind: FileKind };

export type Row = {
  /** The only one like it, also if two paths became the same text. */
  key: string;
  path: string;
  /** The folder that it is in. Empty for the root. */
  parent: string;
  /** Of several folders in one row, such as `src/main/java`. */
  name: string;
  /** From 1. */
  level: number;
  /** Its place in its folder from 1, and how many are there. */
  position: number;
  count: number;
  kind: FileKind | "folder";
  isOpen: boolean;
};

/** Upper and lower case together, and numbers by their value. */
const { compare } = new Intl.Collator("en", { numeric: true });
const byName = (one: { name: string }, other: { name: string }) => compare(one.name, other.name);

const newFolder = (path: string, name: string): Folder =>
  ({ path, name, folders: new Map(), files: [], isSorted: false });

/** The folder that a path is in. Empty for the root. */
export const parentOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf("/")));

/** Returns the root. */
export function treeOf(files: ListedFile[]): Folder {
  const root = newFolder("", "");
  // Git has the files of a folder one after the other.
  let last = root;
  for (const { path, shown = path, kind = "file" } of files) {
    const parent = parentOf(path);
    if (last.path !== parent) last = folderAt(root, parent, parentOf(shown));
    last.files.push({ path, name: shown.slice(shown.lastIndexOf("/") + 1), kind });
  }
  return root;
}

function folderAt(root: Folder, path: string, shown: string): Folder {
  if (path === "") return root;
  const names = shown.split("/");
  let folder = root;
  for (const [index, part] of path.split("/").entries()) {
    let next = folder.folders.get(part);
    if (!next) {
      next = newFolder(folder === root ? part : `${folder.path}/${part}`, names[index] ?? part);
      folder.folders.set(part, next);
    }
    folder = next;
  }
  return folder;
}

function sort(folder: Folder) {
  if (folder.isSorted) return;
  folder.isSorted = true;
  folder.files.sort(byName);
  folder.folders = new Map([...folder.folders].sort(([, one], [, other]) => byName(one, other)));
}

/** The folder with those that are shown in the same row: each contains only the next one. */
function rowOf(folder: Folder): Folder[] {
  const all = [folder];
  for (let last = folder; last.files.length === 0 && last.folders.size === 1;) {
    [last] = [...last.folders.values()] as [Folder];
    all.push(last);
  }
  return all;
}

/** All rows of the root and of the open folders: folders first, then files, both by name. */
export function rowsOf(root: Folder, open: ReadonlySet<string>): Row[] {
  const rows: Row[] = [];
  const add = (folder: Folder, level: number) => {
    sort(folder);
    const count = folder.folders.size + folder.files.length;
    let position = 0;
    let before = "";
    const row = (path: string, name: string, kind: Row["kind"], isOpen: boolean) => {
      position += 1;
      const key = path === before ? `${path}\0${position}` : path;
      before = path;
      rows.push({ key, path, parent: folder.path, name, level, position, count, kind, isOpen });
    };
    for (const one of folder.folders.values()) {
      const all = rowOf(one);
      const last = all.at(-1)!;
      const isOpen = open.has(last.path);
      row(last.path, all.map(({ name }) => name).join("/"), "folder", isOpen);
      if (isOpen) add(last, level + 1);
    }
    for (const { path, name, kind } of folder.files) row(path, name, kind, false);
  };
  add(root, 1);
  return rows;
}

/** Opens or closes the folder of a row, with all others in that row: a new file can part them. */
export function toggle(open: ReadonlySet<string>, { path, parent, isOpen }: Row): Set<string> {
  const now = new Set(open);
  for (let one = path; one !== parent && one !== ""; one = parentOf(one)) {
    if (isOpen) now.delete(one);
    else now.add(one);
  }
  return now;
}

/**
 * Opens a folder and all around it. Nothing if they are open already, or if there is no such
 * folder. One that is shown in a row with others opens that row.
 */
export function unfold(root: Folder, open: ReadonlySet<string>, path: string): Set<string> | undefined {
  if (path === "") return undefined;
  const now = new Set(open);
  let folder = root;
  for (const part of path.split("/")) {
    const next = folder.folders.get(part);
    if (!next) return undefined;
    now.add(next.path);
    folder = next;
  }
  for (const { path } of rowOf(folder)) now.add(path);
  return now.size === open.size ? undefined : now;
}

const NONE: ReadonlySet<string> = new Set();

/** What is directly in this folder. */
export const rowsIn = (folder: Folder) => rowsOf(folder, NONE);

/** One folder in Miller columns. */
export type Column = {
  folder: Folder;
  /** As in the row that leads to it. Empty for the root. */
  name: string;
  /** The path of the row that is open: that of the next column, or of the open file. */
  selected: string | undefined;
};

/**
 * The columns from the root to an open folder, or to the folder of an open file. If it is gone, they
 * end at what is left of the way to it.
 */
export function columnsOf(root: Folder, folder: string | undefined, file: string | undefined): Column[] {
  const goal = file === undefined ? folder ?? "" : parentOf(file);
  let last: Column = { folder: root, name: "", selected: undefined };
  const columns = [last];
  while (last.folder.path === "" ? goal !== "" : goal.startsWith(`${last.folder.path}/`)) {
    const rest = last.folder.path === "" ? goal : goal.slice(last.folder.path.length + 1);
    const next = last.folder.folders.get(rest.split("/", 1)[0]!);
    if (!next) break;
    const all = rowOf(next);
    const end = all.at(-1)!;
    last.selected = end.path;
    last = { folder: end, name: all.map(({ name }) => name).join("/"), selected: undefined };
    columns.push(last);
  }
  last.selected = file;
  return columns;
}
