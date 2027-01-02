// The graph with one task per row, for narrow screens: each is below everything it needs, and the lines
// at the left say what waits for what. `rows.ts` says where everything is. The browser scrolls it.

import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { Disc } from "./disc";
import type { ModeProps } from "./graph";
import * as styles from "./graph-rows.module.css";
import { type Look, SIGNS } from "./icons";
import { useKeptState } from "./kept";
import { isCalm } from "./motion";
import { TaskNumber } from "./number";
import { type Direction, nameOf, type Related, type Relation, RELATIONS } from "./related.ts";
import { linksOf, type Rows, rowsOf, type Trace, traced } from "./rows.ts";
import { keyOf, milestoneOf, type Shown } from "./shown";
import * as states from "./states.module.css";
import { colorOf } from "./status";
import type { TaskId } from "./types";

/** The height of a row: for two lines of text, and for a finger. */
const HEIGHT = { rem: 3.25, least: 44 };
/** From the left edge to the lanes, and how far these are from each other. All is in pixels. */
const EDGE = 6;
const GAP = { least: 9, most: 16 };
/** The lines take no more than this part of the width. */
const PART = 1 / 3;
/** How far a key scrolls. */
const WAY = 90;
const ARROWS: Record<string, number> = { ArrowUp: -WAY, ArrowDown: WAY };

/** The width of all rows, the height of each, and that of the screen. */
type Size = { width: number; row: number; height: number };

const heightOf = () =>
  Math.max(HEIGHT.least, Math.round(HEIGHT.rem * parseFloat(getComputedStyle(document.documentElement).fontSize)));

/** Where the user was: how many rows were above, and which ones there were. */
type Seen = { top?: number; tasks?: TaskId[] };

export function GraphRows(props: ModeProps) {
  const { isActive, project, isCurrent, graph, shown, first, chosen, selected, related, onSelect, isInstead } = props;
  const { handle, around: { behind, top, low } } = props;
  const scroller = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Size>(() => ({ width: innerWidth, row: heightOf(), height: 0 }));
  const most = Math.max(3, Math.floor((size.width * PART - EDGE) / GAP.least));
  const all = useMemo(
    () => graph && rowsOf(graph.boxes.map(({ task }) => task), linksOf(graph.ways), most),
    [graph, most],
  );
  const gap = Math.max(GAP.least, Math.min(GAP.most, (size.width * PART - EDGE) / (all?.lanes ?? 1)));
  const lines = EDGE + gap * (all?.lanes ?? 0);
  const [seen] = useKeptState<Seen>(`rows ${project}`, () => ({}), true);
  const place = all?.rows.findIndex(({ task }) => task === selected) ?? -1;
  /** The user may have moved away from it. */
  const wasChosen = useRef(isInstead ? undefined : chosen);
  /** The rows are there, and the user has seen them. */
  const wasThere = useRef(false);

  const measure = () => {
    const { style } = scroller.current!;
    style.setProperty("--above", `${top.current!.offsetTop + top.current!.offsetHeight}px`);
    style.setProperty("--below", `${low.current!.offsetHeight}px`);
    style.setProperty("--row", `${size.row}px`);
    style.setProperty("--lines", `${lines}px`);
  };
  /** What is not covered, in rows. */
  const free = () => {
    const { scrollPaddingTop, scrollPaddingBottom } = getComputedStyle(scroller.current!);
    return (scroller.current!.clientHeight - parseFloat(scrollPaddingTop) - parseFloat(scrollPaddingBottom)) / size.row;
  };
  const scrollTo = (place: number, isSmooth = false) => {
    scroller.current!.scrollTo({ top: place * size.row, behavior: isSmooth && !isCalm() ? "smooth" : "instant" });
  };
  /** Above the card, and with a part of the row next to it. */
  const reveal = (place: number, isSmooth: boolean) => {
    const now = scroller.current!.scrollTop / size.row;
    const lowest = place + 1.5 - free();
    if (place < now) scrollTo(place - 0.5, isSmooth);
    else if (lowest > now) scrollTo(lowest, isSmooth);
  };
  /** Whether the user saw the selected task when the rows last moved. */
  const isInView = useRef(false);
  const remember = () => {
    const now = scroller.current!.scrollTop / size.row;
    isInView.current = place >= 0 && place + 1 > now && place < now + free();
    if (all) Object.assign(seen, { top: now, tasks: all.rows.map(({ task }) => task) });
  };
  const newest = useRef(measure);
  newest.current = measure;

  // Before everything below, which needs the sizes.
  useLayoutEffect(() => {
    if (isActive) measure();
  });
  useLayoutEffect(() => {
    if (!isActive) return;
    const update = () => {
      newest.current();
      const next = { width: list.current!.clientWidth, row: heightOf(), height: scroller.current!.clientHeight };
      const isSame = (last: Size) => last.width === next.width && last.row === next.row && last.height === next.height;
      setSize((last) => (isSame(last) ? last : next));
    };
    const observer = new ResizeObserver(update);
    for (const element of [scroller, behind, top, low]) observer.observe(element.current!);
    return () => observer.disconnect();
  }, [isActive]);

  useLayoutEffect(() => {
    if (!all) return;
    const tasks = all.rows.map(({ task }) => task);
    if (seen.tasks) scrollTo(follow(seen, tasks, selected, free()));
    else {
      const start = tasks.indexOf(selected ?? first?.task ?? -1);
      // With some of what it needs above it.
      if (start >= 0) scrollTo(start - (free() - 1) / 3);
    }
    // The same stays visible, also if there is less room now: see below.
    const wasInView = isInView.current;
    remember();
    isInView.current = wasInView;
  }, [all, size.row]);

  useLayoutEffect(() => {
    // Only what the user sees can move. After a switch, the way can be very long.
    const isSmooth = wasThere.current;
    wasThere.current = !!all;
    if (place < 0) return;
    const isOld = selected === wasChosen.current;
    wasChosen.current = undefined;
    if (isOld) return;
    reveal(place, isSmooth);
    isInView.current = true;
  }, [selected, !all]);

  // Such as when the phone is turned. The selected task stays visible if it was.
  useLayoutEffect(() => {
    if (place >= 0 && isInView.current) reveal(place, false);
  }, [size.height]);

  handle.current = {
    onKey: ({ key, repeat }) => {
      const way = ARROWS[key];
      if (way === undefined) return false;
      // While a key is held, the next step would begin before the last one has arrived.
      scroller.current!.scrollBy({ top: way, behavior: repeat || isCalm() ? "instant" : "smooth" });
      return true;
    },
  };

  const drawn = useMemo(() => all && <Lines all={all} gap={gap} row={size.row} />, [all, gap, size.row]);
  const traces = useMemo(() => all && traced(all, related.links), [all, related]);
  return (
    <div
      ref={scroller}
      class={`${styles.scroller} ${isCurrent ? "" : states.old}`}
      onScroll={remember}
      onClick={({ target }) => {
        const row = target instanceof Element ? target.closest<HTMLElement>("[data-task]") : null;
        const task = row ? Number(row.dataset.task) : undefined;
        onSelect(task === selected ? undefined : task);
      }}
    >
      <div ref={list} class={`${styles.list} ${selected === undefined ? "" : styles.selecting}`}>
        {all?.rows.map(({ task }) => {
          const one = shown.get(keyOf(task, null));
          // The texts of a new task can arrive a moment after its row, which keeps its place.
          return one
            ? <TaskRow key={task} {...one} task={task} isSelected={task === selected} relation={related.tasks.get(task)} />
            : <div key={task} class={styles.row} />;
        })}
        {all && all.rows.length > 0 && (
          <svg class={styles.lines} width={lines} height={all.rows.length * size.row} aria-hidden="true">
            {drawn}
            {selected !== undefined && (
              <RelatedLines {...{ all, gap, selected, related }} traces={traces!} row={size.row} />
            )}
          </svg>
        )}
      </div>
    </div>
  );
}

const DIRECTIONS: Record<Direction, string> = { needs: styles.needs, waits: styles.waits };

const LOOKS: Partial<Record<Look, string>> = { rest: styles.rest, hold: styles.hold };

type TaskRowProps = Shown & { task: TaskId; isSelected: boolean; relation: Relation | undefined };

function TaskRow({ item: { icon: sign, title }, section, icon, state, task, isSelected, relation }: TaskRowProps) {
  const milestone = milestoneOf(section);
  const place = isSelected
    ? styles.selected
    : relation ? `${DIRECTIONS[relation.direction]} ${relation.level === 1 ? styles.first : styles.second}` : "";
  return (
    <button
      class={`${styles.row} ${LOOKS[SIGNS[sign][0]] ?? ""} ${place}`}
      type="button"
      data-task={task}
      aria-label={`${task} ${title}, ${state}${milestone ? `, ${milestone}` : ""}${relation ? `, ${nameOf(relation)}` : ""}`}
      aria-pressed={isSelected}
    >
      <Disc icon={sign} />
      <span class={styles.text}>
        <span class={styles.title}><TaskNumber task={task} /> {title}</span>
        <span class={styles.about}>
          <span class={`${styles.state} ${colorOf(icon)}`}>{state}</span>
          {milestone && <span class={styles.milestone}>{milestone}</span>}
        </span>
      </span>
    </button>
  );
}

/** How many rows are above, so that the selected task, or else what is in the middle, stays where it was. */
function follow({ top = 0, tasks = [] }: Seen, next: TaskId[], selected: TaskId | undefined, free: number): number {
  const places = new Map(next.map((task, place) => [task, place]));
  let nearest: { way: number; moved: number } | undefined;
  tasks.forEach((task, before) => {
    const now = places.get(task);
    if (now === undefined) return;
    const isVisible = before + 1 > top && before < top + free;
    const way = task === selected && isVisible ? -1 : Math.abs(before + 0.5 - top - free / 2);
    if (!nearest || way < nearest.way) nearest = { way, moved: now - before };
  });
  return top + (nearest?.moved ?? 0);
}

/** How large the dots are, how round the lines turn, and the space where one crosses another. */
const DOT = 4;
const ROUND = 9;
const BRIDGE = 4;

type Drawn = { all: Rows; gap: number; row: number };

const placesIn = ({ gap, row }: Drawn) => ({
  x: (lane: number) => EDGE + gap * (lane + 0.5),
  y: (index: number) => row * (index + 0.5),
});

/** From a lane, in which it comes down, into the dot of a row. */
function turn(from: number, to: number, y: number): string {
  if (from === to) return `V${y}`;
  return `V${y - ROUND}Q${from} ${y} ${from + Math.sign(to - from) * ROUND} ${y}H${to}`;
}

/** All lines and dots. Where one crosses others, those have a gap, so that they do not look connected. */
function Lines(props: Drawn) {
  const { all: { rows, lines, hidden } } = props;
  const { x, y } = placesIn(props);
  /** Lanes and rows in which another line goes across. */
  const crossed = new Set<string>();
  for (const { lane, ends } of lines) {
    for (const end of ends) {
      const [low, high] = [Math.min(lane, rows[end]!.lane), Math.max(lane, rows[end]!.lane)];
      for (const pass of rows[end]!.passes) if (low < pass && pass < high) crossed.add(`${pass} ${end}`);
    }
  }
  const more = new Set(hidden.flatMap(({ from, to }) => [from, to]));
  return (
    <g class={styles.all}>
      {lines.map(({ from, lane, start, ends }) => {
        let path = `M${x(lane)} ${y(start)}`;
        for (let index = start + 1; index < ends.at(-1)!; index += 1) {
          if (crossed.has(`${lane} ${index}`)) path += `V${y(index) - BRIDGE}M${x(lane)} ${y(index) + BRIDGE}`;
        }
        const last = ends.at(-1)!;
        path += turn(x(lane), x(rows[last]!.lane), y(last));
        // At all others, it branches off and goes on.
        for (const end of ends.slice(0, -1)) {
          path += `M${x(lane)} ${y(end) - ROUND}${turn(x(lane), x(rows[end]!.lane), y(end))}`;
        }
        return <path key={from} d={path} />;
      })}
      {rows.map(({ task, lane }, index) => (
        <Dot key={task} x={x(lane)} y={y(index)} hasMore={more.has(task)} />
      ))}
    </g>
  );
}

/** A ring says that there are more lines than those that are drawn. */
function Dot({ x, y, hasMore }: { x: number; y: number; hasMore: boolean }) {
  return <circle class={hasMore ? styles.ring : styles.dot} cx={x} cy={y} r={DOT} />;
}

/**
 * The lines of the selection above all others, also those for which there was no room, and the first
 * level above the second.
 */
function RelatedLines(props: Drawn & { selected: TaskId; related: Related; traces: Trace[] }) {
  const { all: { rows }, selected, related, traces } = props;
  const { x, y } = placesIn(props);
  const pathOf = ({ lane, start, end }: Trace) => {
    const [from, way] = [x(rows[start]!.lane), x(lane)];
    const side = Math.sign(way - from) * ROUND;
    const begin = side === 0 ? "" : `H${way - side}Q${way} ${y(start)} ${way} ${y(start) + ROUND}`;
    return `M${from} ${y(start)}${begin}${turn(way, x(rows[end]!.lane), y(end))}`;
  };
  const isOf = (one: Relation, other: Relation | undefined) =>
    one.direction === other?.direction && one.level === other.level;
  return (
    <>
      {RELATIONS.map((relation) => (
        <g
          key={nameOf(relation)}
          class={`${relation.level === 1 ? styles.strong : styles.further} ${DIRECTIONS[relation.direction]}`}
        >
          {traces.filter((trace) => isOf(relation, trace.relation)).map((trace) => (
            <path key={`${trace.start} ${trace.end}`} d={pathOf(trace)} />
          ))}
          {rows.map(({ task, lane }, index) =>
            isOf(relation, related.tasks.get(task)) && <Dot key={task} x={x(lane)} y={y(index)} hasMore={false} />)}
        </g>
      ))}
      {rows.map(({ task, lane }, index) =>
        task === selected && (
          <g key={task} class={styles.chosen}><Dot x={x(lane)} y={y(index)} hasMore={false} /></g>
        ))}
    </>
  );
}
