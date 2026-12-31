// The graph of the tasks: boxes from left to right, and lines to what waits for them. The server
// arranges it. The boxes are elements, so they look like the plan and the browser breaks their
// texts. The lines are on a canvas behind them that is only as large as the screen.
//
// Nothing is rendered while the graph moves: `draw` puts everything in its place.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { ask } from "./api";
import { Camera } from "./camera";
import { Disc } from "./disc";
import * as styles from "./graph.module.css";
import { AllIcon, GraphIcon, type Look, MinusIcon, PlusIcon, type Sign, SIGNS } from "./icons";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import type { Heard } from "./live";
import { Movement } from "./motion";
import { Notice } from "./notice";
import { TaskNumber, TaskNumbers, textOf } from "./number";
import { followAll } from "./pinch";
import { goUpTo, mayMove } from "./route";
import * as states from "./states.module.css";
import { COLORS, colorOf, problemIn, type Status } from "./status";
import type { Arrangement, Item, Project, ProjectId, Section, TaskBox, TaskId } from "./types";
import {
  CELL,
  largest,
  limit,
  placeOf,
  type Point,
  reveal,
  type Room,
  type Size,
  smallest,
  startAt,
  type View,
  whole,
  zoom,
} from "./view";

/** For the plan. Without tasks, there is nothing to show. */
export function GraphButton({ project, sections }: { project: ProjectId; sections: Section[] | undefined }) {
  const hasTasks = sections?.some(({ open, finished }) => [...open, ...finished].some(({ task }) => task !== null));
  if (!hasTasks) return null;
  return <PageLink class={styles.open} to={{ project, isGraph: true }}><GraphIcon />Graph</PageLink>;
}

type Props = {
  isOpen: boolean;
  project: Project;
  heard: Heard;
  isCurrent: boolean;
  status: Status;
};

/** Stays until it has faded out. */
export function GraphPage(props: Props) {
  const { isOpen } = props;
  const [isThere, setThere] = useState(isOpen);
  useLayoutEffect(() => {
    if (isOpen) setThere(true);
  }, [isOpen]);
  return isOpen || isThere ? <Graph {...props} onGone={() => setThere(false)} /> : null;
}

/** What a box says about its task: the same as the stop in the plan. */
type Shown = { item: Item; icon: Sign; state: string };

function shownOf({ sections, overview }: Heard): Map<TaskId, Shown> {
  const shown = new Map<TaskId, Shown>();
  for (const { open, finished } of sections ?? []) {
    for (const item of [...open, ...finished]) {
      if (item.task === null) continue;
      const agent = overview?.agents.find(({ work, task }) => work !== null && work === item.work && task !== null);
      const words = textOf(item.words);
      const [icon, state] = !agent
        ? [item.icon, words]
        : agent.task === item.task ? [agent.icon, agent.does] : [item.icon, `${words}, together with ${agent.task}`];
      shown.set(item.task, { item, icon, state });
    }
  }
  return shown;
}

/** What the first view shows: what needs the user, otherwise what works, otherwise what is next. */
function firstOf(graph: Arrangement, shown: Map<TaskId, Shown>): TaskBox | undefined {
  const boxes = new Map(graph.boxes.map((box) => [box.task, box]));
  const there = [...shown.values()].filter(({ item }) => boxes.has(item.task!));
  const find = (is: (look: Look, icon: Sign) => boolean) =>
    there.find(({ item: { icon } }) => is(SIGNS[icon][0], icon));
  const first = find((look) => look === "you" || look === "bad") ??
    find((look) => look === "working") ??
    find((_, icon) => icon === "waits_for_turn") ??
    find((look) => look !== "good");
  return first ? boxes.get(first.item.task!) : graph.boxes[0];
}

/** The task itself, and what it is directly connected to. */
function relatedTo(task: TaskId | undefined, { ways }: Arrangement): Set<TaskId> {
  const related = new Set<TaskId>();
  if (task === undefined) return related;
  related.add(task);
  for (const { from, to } of ways) {
    if (from === task) for (const other of to) related.add(other);
    if (to.includes(task)) related.add(from);
  }
  return related;
}

type Read = {
  graph?: Arrangement;
  /** Whether the finished tasks are part of it. */
  hasFinished: boolean;
  /** Why it could not be read the last time. */
  problem?: string;
};

/** The newest arrangement. The last one stays until there is another. */
function useArrangement(project: ProjectId, mark: number | undefined, finished: boolean, canRead: boolean) {
  const [read, setRead] = useState<Read>({ hasFinished: finished });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!canRead || mark === undefined) return;
    return ask({ type: "read_graph", project, finished }, (answer) =>
      setRead((last) =>
        answer?.type === "graph"
          ? { graph: answer.graph, hasFinished: finished }
          : { ...last, problem: (answer && problemIn(answer)?.[1]) ?? "The server did not answer." }));
  }, [project, mark, finished, canRead, attempt]);
  return [read, () => setAttempt((last) => last + 1)] as const;
}

/** How much larger it gets with a key or a button, and with a double tap. */
const STEP = 1.35;
const DOUBLE_TAP = 1.8;
/** How far a key moves it, in pixels. */
const WAY = 90;
const ARROWS: Record<string, Point> = {
  ArrowLeft: { x: WAY, y: 0 },
  ArrowRight: { x: -WAY, y: 0 },
  ArrowUp: { x: 0, y: WAY },
  ArrowDown: { x: 0, y: -WAY },
};

function Graph({ isOpen, project, heard, isCurrent, status, onGone }: Props & { onGone: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const surface = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const world = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLElement>(null);
  const buttons = useRef<HTMLDivElement>(null);
  const bottom = useRef<HTMLDivElement>(null);

  const isStopped = project.state === "stopped";
  const [finished, setFinished] = useKeptState(`finished ${project.id}`, () => false);
  const [read, readAgain] = useArrangement(project.id, heard.mark, finished, isOpen && isCurrent && !isStopped);
  const graph = isStopped ? undefined : read.graph;
  const shown = useMemo(() => shownOf(heard), [heard.sections, heard.overview]);
  const [chosen, setChosen] = useKeptState<TaskId | undefined>(`chosen ${project.id}`, () => undefined);
  // A task that is finished meanwhile can be gone.
  const selected = graph?.boxes.some(({ task }) => task === chosen) ? chosen : undefined;
  const related = useMemo(() => (graph ? relatedTo(selected, graph) : new Set<TaskId>()), [graph, selected]);

  /** What `draw` and the fingers need, from the last rendering. */
  const now = useRef({ graph, selected, isCurrent });
  now.current = { graph, selected, isCurrent };
  const room = useRef<Room>({ left: 0, top: 0, right: 1, bottom: 1 });
  /** Of the buttons for the zoom. */
  const corner = useRef<Point | undefined>(undefined);
  const screen = useRef<Screen>({ width: 1, height: 1, rem: 16, line: "", related: "" });
  /** The boxes with their elements, and the scale at which their texts were broken into lines. */
  const placed = useRef<Placed>({ boxes: [], scale: 0, cut: new Set() });
  const settling = useRef<number | undefined>(undefined);
  /** The user wants to see everything, also if it changes. */
  const [seen] = useKeptState<{ view?: View; isWhole?: boolean }>(`graph ${project.id}`, () => ({}));
  const isWhole = useRef(!!seen.isWhole);
  /** Where the user was before the page loaded itself again, until the graph is there. */
  const back = useRef({ view: seen.view, chosen });
  const moveWorld = () => {
    const { x, y, scale } = camera.now();
    const stretch = scale / placed.current.scale;
    world.current!.style.transform = `translate(${x}px, ${y}px)${stretch === 1 ? "" : ` scale(${stretch})`}`;
  };
  const place = () => {
    const { scale } = camera.now();
    placed.current = { ...placed.current, scale, cut: new Set() };
    placeBoxes(world.current!, placed.current.boxes, now.current.graph!, scale, screen.current.rem);
    moveWorld();
  };
  /** Nothing moves any more. */
  const settle = () => {
    const { graph } = now.current;
    if (!graph || !world.current) return;
    const view = camera.now();
    if (view.scale !== placed.current.scale) place();
    cutStates(world.current, placed.current, (box) => isVisible(view, box, sizeOf(graph), screen.current));
  };
  const draw = () => {
    const { graph, selected, isCurrent } = now.current;
    if (!graph) return;
    const view = camera.now();
    Object.assign(seen, { view, isWhole: isWhole.current });
    const { boxes, scale } = placed.current;
    // To break all texts anew takes too long for each step of the fingers.
    if (view.scale > scale * STRETCH || view.scale < scale / STRETCH) place();
    else moveWorld();
    clearTimeout(settling.current);
    settling.current = setTimeout(settle, REST);
    for (const [element, box] of boxes) {
      if (element.dataset.look !== "working") continue;
      element.toggleAttribute("data-moving", isCurrent && isVisible(view, box, sizeOf(graph), screen.current));
    }
    drawWays(canvas.current!, graph, view, selected, screen.current);
  };
  const [camera] = useState(() => new Camera(() => newest.current.draw()));

  const measure = () => {
    const { offsetWidth: width, offsetHeight: height } = surface.current!;
    const card = bottom.current?.offsetHeight ?? 0;
    room.current = { left: 0, top: top.current!.offsetHeight, right: width, bottom: height - card };
    const place = buttons.current?.getBoundingClientRect();
    corner.current = place && { x: place.left, y: place.top };
    const { color, borderTopColor } = getComputedStyle(canvas.current!);
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    if (rem !== screen.current.rem) placed.current.scale = 0;
    screen.current = { width, height, rem, line: color, related: borderTopColor };
  };
  const kept = (view: View) => limit(view, now.current.graph!, room.current);
  const zoomed = (view: View, at: Point, factor: number): View => {
    const graph = now.current.graph!;
    const most = largest(sizeOf(graph), room.current);
    return kept(zoom(view, at, factor, smallest(graph, room.current), most));
  };
  const zoomBy = (factor: number) => {
    const { graph, selected } = now.current;
    if (!graph) return;
    isWhole.current = false;
    const view = camera.now();
    const { left, top, right, bottom } = room.current;
    const box = graph.boxes.find(({ task }) => task === selected);
    // Around the selected task if it is visible, as in the TUI.
    const isAround = box && isVisible(view, box, sizeOf(graph), screen.current);
    const { width, height } = sizeOf(graph);
    const at = isAround
      ? placeOf(view, { x: box.x + width / 2, y: box.y + height / 2 })
      : { x: (left + right) / 2, y: (top + bottom) / 2 };
    const next = zoomed(view, at, factor);
    camera.glide(isAround ? reveal(next, box, sizeOf(graph), room.current) : next);
  };
  const showAll = () => {
    if (!graph) return;
    isWhole.current = true;
    camera.glide(whole(graph, room.current, corner.current));
  };
  const show = (box: TaskBox) => {
    const { graph } = now.current;
    const view = camera.now();
    const next = reveal(view, box, sizeOf(graph!), room.current);
    if (next.x === view.x && next.y === view.y) return;
    isWhole.current = false;
    camera.glide(next);
  };
  // The finger and the next frame call the newest.
  const newest = useRef({ draw, measure, kept, zoomed });
  newest.current = { draw, measure, kept, zoomed };

  const movement = useRef<Movement | undefined>(undefined);
  const leave = () => isOpen && goUpTo({ project: project.id });
  useLayoutEffect(() => {
    const element = dialog.current!;
    // It covers everything, so nobody can use what is behind, and a finger cannot change the place.
    if (isOpen && !element.open) element.showModal();
    if (!isOpen) element.close();
    movement.current ??= new Movement(
      [[page.current!, (at) => ({ opacity: `${1 - at}`, transform: at === 0 ? "none" : `scale(${1 - at * 0.04})` })]],
      isOpen && mayMove() ? 1 : 0,
    );
    if (!isOpen && !mayMove()) return onGone();
    void movement.current.to(isOpen ? 0 : 1).then((hasArrived) => hasArrived && !isOpen && onGone());
  }, [isOpen]);

  // The boxes that were rendered now are not in their places yet.
  useLayoutEffect(() => {
    const boxes = new Map(graph?.boxes.map((box) => [`${box.task}`, box]));
    const elements = [...world.current!.querySelectorAll<HTMLElement>("[data-task]")];
    placed.current = { boxes: elements.map((element) => [element, boxes.get(element.dataset.task!)!]), scale: 0, cut: new Set() };
    measure();
    camera.request();
  });

  const before = useRef<Arrangement | undefined>(undefined);
  useLayoutEffect(() => {
    const last = before.current;
    before.current = graph;
    const { view: earlier } = back.current;
    if (graph && earlier) {
      back.current.view = undefined;
      return camera.put(isWhole.current ? whole(graph, room.current, corner.current) : zoomed(earlier, { x: 0, y: 0 }, 1));
    }
    if (!graph || !last) {
      const first = graph && firstOf(graph, shown);
      if (first) camera.put(startAt(first, sizeOf(graph), graph, room.current));
      return;
    }
    if (isWhole.current) return camera.put(whole(graph, room.current, corner.current));
    const view = camera.now();
    const next = follow(view, last, graph, selected, room.current);
    camera.put(zoomed(next, { x: 0, y: 0 }, 1));
  }, [graph]);

  useLayoutEffect(() => {
    const box = graph?.boxes.find(({ task }) => task === selected);
    // The user may have moved away from it.
    const wasChosen = box && box.task === back.current.chosen;
    if (box) back.current.chosen = undefined;
    if (box && !wasChosen) show(box);
  }, [selected]);

  useLayoutEffect(() => {
    const update = () => {
      newest.current.measure();
      const { graph } = now.current;
      if (graph) {
        const view = camera.now();
        camera.put(isWhole.current ? whole(graph, room.current, corner.current) : newest.current.zoomed(view, { x: 0, y: 0 }, 1));
      }
    };
    const observer = new ResizeObserver(update);
    observer.observe(surface.current!);
    const dark = matchMedia("(prefers-color-scheme: dark)");
    dark.addEventListener("change", update);
    const stop = followAll(surface.current!, {
      onBegin: () => {
        camera.end();
        isWhole.current = false;
      },
      onMove: (from, to, factor) => {
        if (!now.current.graph) return;
        const { zoomed, kept } = newest.current;
        const view = zoomed(camera.now(), from, factor);
        camera.put(kept({ ...view, x: view.x + to.x - from.x, y: view.y + to.y - from.y }));
      },
      onEnd: (speed) => now.current.graph && camera.push(speed, (view) => newest.current.kept(view)),
      onDoubleTap: (at) => {
        if (!now.current.graph) return;
        isWhole.current = false;
        camera.glide(newest.current.zoomed(camera.now(), at, DOUBLE_TAP));
      },
    });
    return () => {
      observer.disconnect();
      dark.removeEventListener("change", update);
      stop();
      camera.end();
      clearTimeout(settling.current);
    };
  }, []);

  const onKey = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const arrow = ARROWS[event.key];
    if (event.key === "Escape" && selected !== undefined) setChosen(undefined);
    else if (!graph) return;
    else if (arrow) {
      isWhole.current = false;
      const { x, y, scale } = camera.now();
      camera.glide(kept({ scale, x: x + arrow.x, y: y + arrow.y }));
    } else if (event.key === "+" || event.key === "=") zoomBy(STEP);
    else if (event.key === "-") zoomBy(1 / STEP);
    else if (event.key === "0") showAll();
    else return;
    event.preventDefault();
  };
  const boxOf = (target: EventTarget | null) => {
    const element = target instanceof Element ? target.closest<HTMLElement>("[data-task]") : null;
    return graph?.boxes.find(({ task }) => `${task}` === element?.dataset.task);
  };

  const count = heard.sections?.reduce((sum, one) => sum + one.finished.filter(({ task }) => task !== null).length, 0);
  const isReading = finished !== read.hasFinished;
  const text = isStopped
    ? "The project is stopped. Start it to see its tasks."
    : graph
      ? graph.boxes.length === 0 && (read.hasFinished || !count ? "There are no tasks yet." : "All tasks are finished.")
      : !isCurrent
        ? "The graph is here as soon as the page is connected."
        : !read.problem && "Reading the graph...";
  const chosenOne = selected === undefined ? undefined : shown.get(selected);
  return (
    <dialog
      ref={dialog}
      class={`${styles.place} ${isOpen ? "" : styles.leaving}`}
      aria-label="Graph"
      inert={!isOpen}
      onKeyDown={onKey}
      // The back gesture where it closes dialogs, and Esc if nothing is selected.
      onCancel={(event) => {
        event.preventDefault();
        leave();
      }}
      onClose={(event) => !event.currentTarget.open && leave()}
    >
      <div ref={page} class={styles.page}>
        <div
          ref={surface}
          class={`${styles.surface} ${isCurrent ? "" : states.old}`}
          tabIndex={-1}
          autofocus
          onClick={({ target }) => setChosen(boxOf(target)?.task)}
          onFocusIn={({ target }) => {
            const box = target instanceof Element && target.matches(":focus-visible") && boxOf(target);
            if (box) show(box);
          }}
        >
          <canvas ref={canvas} class={styles.ways} aria-hidden="true" />
          <div ref={world} class={`${styles.world} ${selected === undefined ? "" : styles.selecting}`}>
            {graph?.boxes.map(({ task }) => {
              const one = shown.get(task);
              return one && (
                <Box key={task} {...one} task={task} isSelected={task === selected} isRelated={related.has(task)} />
              );
            })}
          </div>
        </div>
        <header ref={top} class={styles.top}>
          <button class={styles.pill} type="button" onClick={leave}><span aria-hidden="true">‹</span> Plan</button>
          {!!count && graph && (
            <button
              class={styles.pill}
              type="button"
              disabled={!isCurrent || isReading}
              onClick={() => setFinished(!finished)}
            >
              {read.hasFinished ? "Hide" : "Show"} {count} finished
            </button>
          )}
          <div class={styles.notice}><Notice status={status} /></div>
          {read.problem && isCurrent && !isStopped && (
            <div class={styles.problem}>
              <p class={COLORS.bad} role="alert">The graph could not be read. {read.problem}</p>
              <button class={keys.key} type="button" onClick={readAgain}>Try again</button>
            </div>
          )}
        </header>
        {text && <p class={`${styles.empty} ${COLORS.quiet}`} role="status">{text}</p>}
        <div class={styles.low}>
          {graph && graph.boxes.length > 0 && (
            <div ref={buttons} class={styles.zoom}>
              <Round name="Zoom in" onClick={() => zoomBy(STEP)}><PlusIcon /></Round>
              <Round name="Zoom out" onClick={() => zoomBy(1 / STEP)}><MinusIcon /></Round>
              <Round name="Show all" onClick={showAll}><AllIcon /></Round>
            </div>
          )}
          <div ref={bottom} class={styles.bottom} aria-live="polite">
            {chosenOne && <Chosen project={project.id} task={selected!} {...chosenOne} />}
          </div>
        </div>
      </div>
    </dialog>
  );
}

function Round({ name, onClick, children }: { name: string; onClick: () => void; children: ComponentChildren }) {
  return <button class={styles.round} type="button" aria-label={name} title={name} onClick={onClick}>{children}</button>;
}

const LOOKS: Record<Look, string> = {
  good: styles.good,
  bad: styles.bad,
  working: styles.working,
  you: styles.you,
  rest: styles.rest,
  hold: styles.hold,
};

type BoxProps = Shown & { task: TaskId; isSelected: boolean; isRelated: boolean };

/** Has all its texts. The styles show those for which there is room, see `placeBoxes`. */
function Box({ item: { icon: sign, title }, icon, state, task, isSelected, isRelated }: BoxProps) {
  const [look] = SIGNS[sign];
  const relation = isSelected ? styles.selected : isRelated ? styles.related : "";
  return (
    <button
      class={`${styles.box} ${LOOKS[look]} ${relation}`}
      type="button"
      data-task={task}
      data-look={look}
      aria-label={`${task} ${title}, ${state}`}
      aria-pressed={isSelected}
    >
      <span class={styles.strip} />
      <span class={styles.only}>{task}</span>
      <span class={styles.text}>
        <span class={styles.title} data-title>
          <span class={styles.icon}><Disc icon={sign} /></span>
          <span class={styles.number}><TaskNumber task={task} /></span> {title}
        </span>
        <span class={`${styles.state} ${colorOf(icon)}`}>{state}</span>
      </span>
    </button>
  );
}

/** The selected task, with the way to its details. */
function Chosen({ project, task, item, icon, state }: Shown & { project: ProjectId; task: TaskId }) {
  return (
    <PageLink class={styles.card} to={{ project, isGraph: true, task }}>
      <Disc icon={item.icon} />
      <span class={styles.about}>
        <b><TaskNumbers tasks={[task]} />{item.title}</b>
        <span class={colorOf(icon)}>{state}</span>
        <span class={styles.more}>Details ›</span>
      </span>
    </PageLink>
  );
}

const sizeOf = (graph: Arrangement): Size => ({ width: graph.box_width, height: graph.box_height });

/** The size of the screen and of the texts, and the colors of the lines. */
type Screen = { width: number; height: number; rem: number; line: string; related: string };

function isVisible(view: View, box: TaskBox, size: Size, { width, height }: Screen): boolean {
  const start = placeOf(view, box);
  const end = placeOf(view, { x: box.x + size.width, y: box.y + size.height });
  return end.x > 0 && end.y > 0 && start.x < width && start.y < height;
}

/**
 * The view of a new arrangement in which the selected task is where it was. Without one, this is the
 * task nearest to the middle that is still there.
 */
function follow(view: View, last: Arrangement, next: Arrangement, selected: TaskId | undefined, room: Room): View {
  const boxes = new Map(next.boxes.map((box) => [box.task, box]));
  const middle = { x: (room.left + room.right) / 2, y: (room.top + room.bottom) / 2 };
  let nearest: { way: number; from: TaskBox; to: TaskBox } | undefined;
  for (const from of last.boxes) {
    const to = boxes.get(from.task);
    if (!to) continue;
    const at = placeOf(view, { x: from.x + last.box_width / 2, y: from.y + last.box_height / 2 });
    const way = from.task === selected ? -1 : Math.hypot(at.x - middle.x, at.y - middle.y);
    if (!nearest || way < nearest.way) nearest = { way, from, to };
  }
  if (!nearest) return view;
  const { from, to } = nearest;
  return {
    scale: view.scale,
    x: view.x + (from.x - to.x) * CELL.x * view.scale,
    y: view.y + (from.y - to.y) * CELL.y * view.scale,
  };
}

/** The size of a title in the plan, and of its lines, see `map.module.css`. */
const TITLE = 1.0625;
const LINE = 1.32;
/** From this scale on, a box is like a stop in the plan. */
const READABLE = 0.62;
/** Nobody can read less, in pixels. */
const LEAST = 8;

/** Puts the boxes into their places, and chooses what they show. Texts only grow up to `TITLE`. */
function placeBoxes(world: HTMLElement, boxes: [HTMLElement, TaskBox][], graph: Arrangement, scale: number, rem: number) {
  const width = graph.box_width * CELL.x * scale;
  const height = graph.box_height * CELL.y * scale;
  const usual = TITLE * rem;
  const isLarge = scale >= READABLE;
  let size = isLarge ? "large" : "small";
  let font = isLarge ? usual * Math.min(1, scale) : Math.min(Math.max(LEAST + 1, usual * scale), height * 0.62);
  const line = font * (isLarge ? LINE : 1.2);
  // For less than about six letters, the number alone is larger.
  if (font < LEAST || width < font * 7) {
    font = Math.min(height * 0.72, width * 0.3);
    size = font < LEAST ? "none" : "least";
  }
  const free = height - (isLarge ? 9 * Math.min(1, scale) : 4);
  const { style } = world;
  world.dataset.size = size;
  style.setProperty("--width", `${width}px`);
  style.setProperty("--height", `${height}px`);
  style.setProperty("--font", `${font}px`);
  style.setProperty("--line", `${line}px`);
  style.setProperty("--lines", `${Math.max(1, Math.floor(free / line))}`);
  for (const [element, { x, y }] of boxes) {
    element.style.transform = `translate(${x * CELL.x * scale}px, ${y * CELL.y * scale}px)`;
  }
}

type Placed = {
  boxes: [HTMLElement, TaskBox][];
  scale: number;
  /** Those that `cutStates` has seen at this scale. */
  cut: Set<HTMLElement>;
};

/** While the scale changes by less than this factor, the boxes are only stretched. */
const STRETCH = 1.3;
/** Nothing has moved for so long, in milliseconds. */
const REST = 100;

/**
 * Ends a state that is cut off with an ellipsis. Only the browser knows how many lines the title
 * above it has, and to ask costs too much while the graph moves.
 */
function cutStates(world: HTMLElement, { boxes, cut }: Placed, isShown: (box: TaskBox) => boolean) {
  if (world.dataset.size !== "large") return;
  const lines = Number(world.style.getPropertyValue("--lines"));
  const line = parseFloat(world.style.getPropertyValue("--line"));
  const elements = boxes.filter(([element, box]) => !cut.has(element) && isShown(box)).map(([element]) => element);
  const titles = elements.map((element) => element.querySelector<HTMLElement>("[data-title]")!.offsetHeight);
  elements.forEach((element, index) => {
    cut.add(element);
    element.style.setProperty("--below", `${Math.max(1, lines - Math.round(titles[index]! / line))}`);
  });
}

/** The size of an arrow, and how round the lines turn, at the scale 1. */
const ARROW = { length: 9, half: 5 };
const ROUND = 9;

function drawWays(canvas: HTMLCanvasElement, graph: Arrangement, view: View, selected: TaskId | undefined, screen: Screen) {
  const { width, height } = screen;
  const ratio = devicePixelRatio;
  const [wide, high] = [Math.round(width * ratio), Math.round(height * ratio)];
  if (canvas.width !== wide) canvas.width = wide;
  if (canvas.height !== high) canvas.height = high;
  const context = canvas.getContext("2d")!;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  const { scale } = view;
  // Small lines and arrows have to stay visible.
  const thick = Math.max(0.35, Math.min(1.3, scale));
  const [length, half] = [ARROW.length * thick, ARROW.half * thick];
  const isRelated = ({ from, to }: Arrangement["ways"][number]) =>
    selected !== undefined && (from === selected || to.includes(selected));
  // What belongs to the selected task is above the others.
  for (const isStrong of [false, true]) {
    context.strokeStyle = context.fillStyle = isStrong ? screen.related : screen.line;
    context.lineWidth = (isStrong ? 4 : 2.5) * thick;
    context.globalAlpha = selected !== undefined && !isStrong ? 0.3 : 1;
    context.beginPath();
    const arrows = new Path2D();
    for (const way of graph.ways) {
      if (isRelated(way) !== isStrong) continue;
      // A line begins and ends at the edge of a cell, and turns in the middle of one.
      const points = way.points.map(([x, y], index): Point => {
        const part = index === 0 ? 0 : index === way.points.length - 1 ? 1 : 0.5;
        return placeOf(view, { x: x + part, y: y + 0.5 });
      });
      const [first, last] = [points[0]!, points.at(-1)!];
      const [low, up] = [Math.max(first.y, last.y), Math.min(first.y, last.y)];
      if (last.x < -length || first.x > width + length || low < -length || up > height + length) continue;
      if (way.arrives) {
        arrows.moveTo(last.x, last.y);
        arrows.lineTo(last.x - length, last.y - half);
        arrows.lineTo(last.x - length, last.y + half);
        arrows.closePath();
        // The line would be visible beside the tip.
        last.x -= length * 0.8;
      }
      context.moveTo(first.x, first.y);
      points.slice(1, -1).forEach((corner, index) => {
        const [from, to] = [points[index]!, points[index + 2]!];
        const way = (one: Point) => Math.abs(one.x - corner.x) + Math.abs(one.y - corner.y);
        // Half of the way between two corners is for each of them.
        context.arcTo(corner.x, corner.y, to.x, to.y, Math.min(ROUND * scale, way(from) / 2, way(to) / 2));
      });
      context.lineTo(last.x, last.y);
    }
    context.stroke();
    context.fill(arrows);
  }
  context.globalAlpha = 1;
}
