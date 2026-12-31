// The files in Miller columns: a column for each folder from the root to the open one. A wide screen
// has them side by side, and a phone only shows the last one, which slides over the others.

import type { ComponentChildren, RefObject } from "preact";
import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import * as styles from "./columns.module.css";
import { FileRow, ShortName, useNearRows } from "./file-tree";
import { BackIcon } from "./icons";
import { useKeptScroll } from "./kept";
import { useMedia } from "./media";
import { isCalm } from "./motion";
import { mayMove } from "./route";
import { type Column, parentOf, type Row, rowsIn } from "./tree.ts";
import type { ProjectId } from "./types";

/** A row that gets the focus as soon as its column is there. Without a row, it is the first one. */
type Goal = { folder: string; row?: string };

type Props = {
  project: ProjectId;
  columns: Column[];
  file: string | undefined;
  isActive: boolean;
  /** They are side by side. */
  isWide: boolean;
  /** Something is above them. */
  isCovered: boolean;
  /** Gets the element of the last column. */
  newest: RefObject<HTMLDivElement | null>;
  onFolder: (folder: string) => void;
  onFile: (file: string) => void;
  /** Above the rows of the last column. */
  before: ComponentChildren;
  /** Below those of the first one. */
  after: ComponentChildren;
};

export function Columns(props: Props) {
  const { project, columns, file, isActive, isWide, isCovered, newest, onFolder, onFile, before, after } = props;
  const list = useRef<HTMLDivElement>(null);
  const [, drawAgain] = useState(0);
  const goal = useRef<Goal>(undefined);
  const focus = (next: Goal) => {
    goal.current = next;
    drawAgain((last) => last + 1);
  };
  // A finger does not scroll sideways, because that leads to another place. So it needs another way.
  const hasFinger = useMedia("(any-pointer: coarse)");
  const last = columns.at(-1)!;
  const path = last.folder.path;

  const shown = useRef<{ columns: Column[]; isFirst: boolean; gone?: Column }>({ columns, isFirst: true });
  if (shown.current.columns !== columns) {
    const before = shown.current.columns.at(-1)!;
    const isAbove = before.folder.path !== path && (path === "" || before.folder.path.startsWith(`${path}/`));
    // It slides away from above the one that it was in.
    const gone = isAbove && !isWide && isActive && !isCovered && mayMove() ? before : undefined;
    shown.current = { columns, isFirst: false, gone };
  }
  const { gone, isFirst } = shown.current;

  // The last ones stay visible.
  const wasDrawn = useRef(false);
  useLayoutEffect(() => {
    if (!isWide) return;
    const element = list.current!;
    const toEnd = (behavior: ScrollBehavior) => element.scrollTo({ left: element.scrollWidth, behavior });
    toEnd(wasDrawn.current && !isCalm() ? "smooth" : "instant");
    wasDrawn.current = true;
    let width = element.clientWidth;
    const observer = new ResizeObserver(() => {
      if (element.clientWidth === width) return;
      width = element.clientWidth;
      toEnd("instant");
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [path, isWide]);

  // Back from a file, the keyboard and screen readers go on at its row.
  const lastFile = useRef(file);
  useLayoutEffect(() => {
    const before = lastFile.current;
    lastFile.current = file;
    if (before === undefined || file !== undefined || !isActive || document.activeElement !== document.body) return;
    focus({ folder: parentOf(before), row: before });
  }, [file]);

  const open = (row: Row, isKey: boolean) => {
    if (row.kind !== "folder") return onFile(row.path);
    if (isKey || !isWide) focus({ folder: row.path });
    onFolder(row.path);
  };
  const leave = (index: number, isKey: boolean) => {
    const above = columns[index - 1];
    if (!above) return;
    focus({ folder: above.folder.path, row: columns[index]!.folder.path });
    // Side by side, the keyboard only moves, and all stay open.
    if (!isKey || !isWide) onFolder(above.folder.path);
  };
  const all = gone ? [...columns, gone] : columns;
  return (
    <div ref={list} class={`${styles.columns} ${isWide ? styles.wide : ""}`} inert={isCovered} data-yields>
      {all.map((column, index) => (
        <ColumnPart
          key={`/${column.folder.path}`}
          {...{ project, column, goal }}
          newest={column === last ? newest : undefined}
          comes={!isFirst && !isWide && isActive && mayMove()}
          isGone={column === gone}
          isBelow={!isWide && column !== last && column !== gone}
          hasWayUp={index > 0 && (!isWide || hasFinger)}
          onOpen={open}
          onLeave={(isKey) => leave(index, isKey)}
          onGone={() => {
            shown.current.gone = undefined;
            drawAgain((last) => last + 1);
          }}
          before={column === last && before}
          after={index === 0 && after}
        />
      ))}
    </div>
  );
}

type PartProps = {
  project: ProjectId;
  column: Column;
  goal: RefObject<Goal | undefined>;
  newest: RefObject<HTMLDivElement | null> | undefined;
  /** It slides in when it is new. */
  comes: boolean;
  /** It slides away. */
  isGone: boolean;
  /** Another one covers it. */
  isBelow: boolean;
  hasWayUp: boolean;
  onOpen: (row: Row, isKey: boolean) => void;
  onLeave: (isKey: boolean) => void;
  onGone: () => void;
  before: ComponentChildren;
  after: ComponentChildren;
};

function ColumnPart(props: PartProps) {
  const { project, column, goal, newest, isGone, isBelow, hasWayUp, onOpen, onLeave, onGone, before, after } = props;
  const { folder, name, selected } = column;
  const [comes] = useState(props.comes);
  const scroller = useRef<HTMLDivElement>(null);
  const all = useRef<HTMLDivElement>(null);
  const rows = useMemo(() => rowsIn(folder), [folder]);
  const selectedAt = selected === undefined ? -1 : rows.findIndex(({ path }) => path === selected);
  /** The one that the tab key stops at. */
  const [stop, setStop] = useState<{ key?: string; getsFocus: boolean }>({ getsFocus: false });
  const found = rows.findIndex(({ key }) => key === stop.key);
  const stopAt = found >= 0 ? found : Math.max(0, selectedAt);
  const { height, near } = useNearRows(scroller, all, rows, stopAt);

  useLayoutEffect(() => {
    if (newest) newest.current = scroller.current;
  }, [newest]);

  useLayoutEffect(() => {
    if (selectedAt < 0) return;
    setStop({ key: rows[selectedAt]!.key, getsFocus: false });
    const element = scroller.current!;
    const top = selectedAt * height;
    const end = top + height + all.current!.offsetTop + parseFloat(getComputedStyle(element).paddingBottom);
    if (top >= element.scrollTop && end <= element.scrollTop + element.clientHeight) return;
    element.scrollTop = top - element.clientHeight / 4;
  }, [selected]);
  // After that, so that a page that loads itself again changes nothing.
  useKeptScroll(scroller, `column ${project} ${folder.path}`);

  useLayoutEffect(() => {
    if (isGone || goal.current?.folder !== folder.path) return;
    const { row } = goal.current;
    goal.current = undefined;
    setStop({ key: row ?? rows[selectedAt]?.key ?? rows[0]?.key, getsFocus: true });
  });
  useLayoutEffect(() => {
    if (!stop.getsFocus) return;
    const row = all.current!.querySelector<HTMLElement>('[tabindex="0"]');
    row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [stop]);

  const goTo = (index: number) => {
    const row = rows[index];
    if (row) setStop({ key: row.key, getsFocus: true });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const row = rows[stopAt];
    if (!row) return;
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
        if (row.kind === "folder") onOpen(row, true);
        break;
      case "ArrowLeft":
        onLeave(true);
        break;
      case "Enter":
      case " ":
        onOpen(row, true);
        break;
      default:
        return;
    }
    event.preventDefault();
  };

  const looks = [styles.column, comes && styles.coming, isGone && styles.gone, isBelow && styles.below, hasWayUp && styles.lower];
  return (
    <div
      ref={scroller}
      class={looks.filter(Boolean).join(" ")}
      inert={isBelow || isGone}
      onAnimationEnd={({ target, currentTarget }) => isGone && target === currentTarget && onGone()}
    >
      {hasWayUp && (
        <button class={styles.up} type="button" aria-label={`Up from ${name}`} onClick={() => onLeave(false)}>
          <BackIcon />
          <ShortName name={name} />
        </button>
      )}
      {before}
      <div
        ref={all}
        class={styles.rows}
        role="tree"
        aria-label={name || "Files"}
        style={{ height: `${rows.length * height}px` }}
        onKeyDown={onKeyDown}
        onFocusIn={({ target }) => {
          const row = target instanceof HTMLElement ? rows[Number(target.dataset.at)] : undefined;
          if (row && row.key !== stop.key) setStop({ key: row.key, getsFocus: false });
        }}
      >
        {near.map(({ row, at }) => (
          <FileRow
            key={row.key}
            {...{ row, at, height }}
            isStop={at === stopAt}
            isSelected={at === selectedAt}
            onPress={() => onOpen(row, false)}
          />
        ))}
      </div>
      {after}
    </div>
  );
}
