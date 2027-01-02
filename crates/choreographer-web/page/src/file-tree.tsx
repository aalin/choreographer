// The tree of all files. It can have many thousand rows, so all are equally high, and only those near
// the screen have elements. `columns.tsx` draws its rows in the same way.

import type { JSX, RefObject } from "preact";
import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./file-tree.module.css";
import { FileIcon, FolderIcon, LinkIcon, SubmoduleIcon } from "./icons";
import { useKeptState } from "./kept";
import { piecesOf, type Range } from "./search.ts";
import { type Folder, parentOf, type Row, rowsOf, toggle, unfold } from "./tree.ts";
import type { ProjectId } from "./types";

export const ICONS: Record<Row["kind"], () => JSX.Element> = {
  folder: FolderIcon,
  file: FileIcon,
  link: LinkIcon,
  submodule: SubmoduleIcon,
};
export const WORDS: Partial<Record<Row["kind"], string>> = { link: ", symbolic link", submodule: ", submodule" };

/** The height of a row, in pixels and for larger texts. */
const LOWEST = 44;
const REMS = 2.75;
/** Elements only change after so many rows, and there are so many more at both ends. */
const STEP = 10;
const AHEAD = 20;
/** From this level on, each one moves its rows less to the right, so that names keep their room. */
const NEAR = 6;
/** The end of a name says more than its middle. So many characters of it always stay. */
const END = 12;

type Props = {
  project: ProjectId;
  root: Folder;
  /** What scrolls. */
  scroller: RefObject<HTMLElement | null>;
  /** The folder in the address, or the file that is open above the tree. */
  folder: string | undefined;
  file: string | undefined;
  /** It takes the place of the columns, so what is open comes into view. */
  isInstead: boolean;
  isActive: boolean;
  onFolder: (folder: string) => void;
  onFile: (file: string) => void;
};

/** What of these rows has elements while `scroller` shows only some. `all` is around the rows. */
export function useNearRows<One>(
  scroller: RefObject<HTMLElement | null>,
  all: RefObject<HTMLElement | null>,
  rows: One[],
  /** This one has an element in any case. */
  stopAt: number,
  /** The height of a row, in pixels and for larger texts. */
  lowest = LOWEST,
  rems = REMS,
): { height: number; near: { row: One; at: number }[] } {
  const [drawn, setDrawn] = useState({ height: lowest, first: 0, last: 2 * AHEAD });
  useLayoutEffect(() => {
    const element = scroller.current!;
    const look = () => {
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
      const height = Math.max(lowest, Math.round(rems * rem));
      const top = element.scrollTop - all.current!.offsetTop;
      const first = Math.floor(top / height / STEP) * STEP - AHEAD;
      const last = Math.ceil((top + element.clientHeight) / height / STEP) * STEP + AHEAD;
      setDrawn((now) => (now.height === height && now.first === first && now.last === last ? now : { height, first, last }));
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(element);
    element.addEventListener("scroll", look, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", look);
    };
  }, []);
  const { height, first, last } = drawn;
  const near = rows.slice(Math.max(0, first), Math.max(0, last)).map((row, index) => ({ row, at: Math.max(0, first) + index }));
  // The one with the focus must not disappear while the user scrolls.
  if (rows[stopAt] && !near.some(({ at }) => at === stopAt)) near.push({ row: rows[stopAt], at: stopAt });
  return { height, near };
}

export function FileTree({ project, root, scroller, folder, file, isInstead, isActive, onFolder, onFile }: Props) {
  const [paths, setPaths] = useKeptState<string[]>(`folders ${project}`, () => [], true);
  const open = useMemo(() => new Set(paths), [paths]);
  const rows = useMemo(() => rowsOf(root, open), [root, open]);
  const all = useRef<HTMLDivElement>(null);
  /** The one that the tab key stops at. */
  const [stop, setStop] = useState<{ key: string; getsFocus: boolean }>({ key: "", getsFocus: false });
  const stopAt = Math.max(0, rows.findIndex(({ key }) => key === stop.key));

  const { height, near } = useNearRows(scroller, all, rows, stopAt);

  /** What comes into view as soon as its folder is open. */
  const goal = useRef(isInstead ? file ?? folder : undefined);
  useLayoutEffect(() => {
    const path = goal.current;
    if (path === undefined) return;
    goal.current = undefined;
    // A folder can share its row with those in it.
    const index = rows.findIndex((row) => row.path === path || row.path.startsWith(`${path}/`));
    if (index < 0) return;
    setStop({ key: rows[index]!.key, getsFocus: false });
    scroller.current!.scrollTop = index * height - scroller.current!.clientHeight / 4;
  }, [rows]);
  // An address can name something in folders that are closed. What the user opens is open already.
  // This comes last, so that the goal waits for the new rows.
  useLayoutEffect(() => {
    const next = unfold(root, open, file === undefined ? folder ?? "" : parentOf(file));
    if (!next) return;
    goal.current = file ?? folder;
    setPaths([...next]);
  }, [root, folder, file]);

  // Back from a file, the keyboard and screen readers go on at its row.
  const lastFile = useRef(file);
  useLayoutEffect(() => {
    const last = lastFile.current;
    lastFile.current = file;
    if (last === undefined || file !== undefined) return;
    const isFree = !document.activeElement?.closest("nav, dialog");
    setStop({ key: last, getsFocus: isActive && isFree });
  }, [file]);
  useLayoutEffect(() => {
    if (!stop.getsFocus) return;
    const row = all.current!.querySelector<HTMLElement>('[tabindex="0"]');
    row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: "nearest" });
  }, [stop]);

  const press = (row: Row) => {
    if (row.kind !== "folder") return onFile(row.path);
    setPaths([...toggle(open, row)]);
    onFolder(row.isOpen ? row.parent : row.path);
  };
  const goTo = (index: number) => {
    const row = rows[index];
    if (row) setStop({ key: row.key, getsFocus: true });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const row = rows[stopAt];
    if (!row) return;
    const isFolder = row.kind === "folder";
    switch (event.key) {
      case "ArrowDown":
        goTo(stopAt + 1);
        break;
      case "ArrowUp":
        goTo(stopAt - 1);
        break;
      case "Home":
        goTo(0);
        break;
      case "End":
        goTo(rows.length - 1);
        break;
      case "ArrowRight":
        if (isFolder && row.isOpen) goTo(stopAt + 1);
        else if (isFolder) press(row);
        break;
      case "ArrowLeft":
        if (row.isOpen) press(row);
        else goTo(rows.findIndex(({ path }) => path === row.parent));
        break;
      case "Enter":
      case " ":
        press(row);
        break;
      default:
        return;
    }
    event.preventDefault();
  };

  return (
    <div
      ref={all}
      class={styles.tree}
      role="tree"
      aria-label={texts.places.files.web}
      style={{ height: `${rows.length * height}px` }}
      onKeyDown={onKeyDown}
      onFocusIn={({ target }) => {
        const row = target instanceof HTMLElement ? rows[Number(target.dataset.at)] : undefined;
        if (row && row.key !== stop.key) setStop({ key: row.key, getsFocus: false });
      }}
    >
      {near.map(({ row, at }) => (
        <FileRow key={row.key} {...{ row, at, height }} isStop={at === stopAt} onPress={() => press(row)} />
      ))}
    </div>
  );
}

type RowProps = {
  row: Row;
  at: number;
  height: number;
  isStop: boolean;
  /** In a column, whether it is open. */
  isSelected?: boolean;
  onPress: () => void;
};

export function FileRow({ row, at, height, isStop, isSelected, onPress }: RowProps) {
  const { name, level, position, count, kind } = row;
  const isInColumn = isSelected !== undefined;
  const isFolder = kind === "folder";
  const KindIcon = ICONS[kind];
  const above = level - 1;
  return (
    <div
      class={`${styles.row} ${isFolder ? styles.folder : ""}`}
      role="treeitem"
      tabIndex={isStop ? 0 : -1}
      aria-label={`${name}${WORDS[kind] ?? ""}`}
      aria-level={level}
      aria-posinset={position}
      aria-setsize={count}
      aria-expanded={isFolder ? isSelected ?? row.isOpen : undefined}
      aria-selected={isSelected}
      data-at={at}
      style={{ top: `${at * height}px`, height: `${height}px` }}
      onClick={onPress}
    >
      {above > 0 && <span class={styles.near} style={{ "--levels": Math.min(above, NEAR) }} />}
      {above > NEAR && <span class={styles.far} style={{ "--levels": above - NEAR }} />}
      {!isInColumn && <span class={styles.sign}>{isFolder ? "›" : ""}</span>}
      <KindIcon />
      <ShortName name={name} />
      {isInColumn && isFolder && <span class={styles.next}>›</span>}
    </div>
  );
}

type NameProps = {
  name: string;
  /** What to mark in it. The ranges count from so many letters before the name. */
  marks?: Range[];
  from?: number;
};

/** In one line. If it is too long, its middle is missing. */
export function ShortName({ name, marks = [], from = 0 }: NameProps) {
  const letters = [...name];
  const start = letters.length > 2 * END ? letters.slice(0, -END).join("") : name;
  return (
    <span class={styles.name}>
      <span class={styles.start}>{draw(start, from, marks)}</span>
      {start !== name && (
        <span class={styles.end}>{draw(name.slice(start.length), from + start.length, marks)}</span>
      )}
    </span>
  );
}

const draw = (text: string, from: number, marks: Range[]) =>
  marks.length === 0
    ? text
    : piecesOf(text, from, marks).map(({ text, isMarked }) => (isMarked ? <mark class={styles.mark}>{text}</mark> : text));
