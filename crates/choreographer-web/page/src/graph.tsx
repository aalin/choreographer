// The graph of the tasks: what both of its modes share, and the boxes from left to right with lines to
// what waits for them, which the server arranges. `graph-rows.tsx` has one task per row. The boxes are elements, so they look like the cards of the board and the browser
// breaks their texts. The lines are on a canvas behind them that is only as large as the screen.
//
// Nothing is rendered while the graph moves: `draw` puts everything in its place.

import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ask } from "./api";
import * as bars from "./bar.module.css";
import { Camera } from "./camera";
import { Disc } from "./disc";
import * as styles from "./graph.module.css";
import { GraphRows } from "./graph-rows";
import { AllIcon, GraphIcon, type Look, MinusIcon, PlusIcon, RowsIcon, type Sign, SIGNS } from "./icons";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { type GraphMode, keepGraphMode, knownGraphMode } from "./known";
import { PageLink } from "./links";
import type { Heard } from "./live";
import { LARGE, useMedia } from "./media";
import { TaskNumber, TaskNumbers } from "./number";
import { followAll } from "./pinch";
import { countOf, type Direction, nameOf, type Related, relatedTo, type Relation } from "./related.ts";
import { keyOf, milestoneOf, type Shown, shownOf } from "./shown";
import * as states from "./states.module.css";
import { COLORS, colorOf, problemIn } from "./status";
import { colors } from "./theme";
import type { Arrangement, ProjectId, TaskBox, TaskId } from "./types";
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
import { type ViewState, ViewPart } from "./views";

type Props = ViewState & {
  isReplaced: boolean;
  /** The user sees it. Otherwise it reads, renders and draws nothing. */
  isActive: boolean;
  project: ProjectId;
  isStopped: boolean;
  heard: Heard;
  isCurrent: boolean;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
};

type GraphProps = Pick<Props, "isActive" | "project" | "isStopped" | "heard" | "isCurrent" | "isOld">;

export function GraphPage({ isOpen, hasKeys, isReplaced, project, ...props }: Props) {
  const onKey = useRef<(event: KeyboardEvent) => void>(undefined);
  const [chosen, setChosen] = useState(knownGraphMode);
  const isLarge = useMedia(LARGE);
  const mode = chosen ?? (isLarge ? "boxes" : "rows");
  const choose = (next: GraphMode) => {
    keepGraphMode(next);
    setChosen(next);
  };
  return (
    <ViewPart
      {...{ isOpen, hasKeys, isReplaced, project }}
      name={texts.views.graph.web}
      // The boxes move in all directions.
      canSwipe={mode === "rows"}
      onKey={(event) => onKey.current?.(event)}
    >
      <Graph {...props} {...{ project, onKey, mode }} onMode={choose} />
    </ViewPart>
  );
}

/** What the first view shows: what needs the user, otherwise what works, otherwise what is next. */
function firstOf(graph: Arrangement, shown: Map<string, Shown>): TaskBox | undefined {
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
          : { ...last, problem: (answer && problemIn(answer)?.[1]) ?? texts.connection.no_answer.web }));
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

/** What the keys and the buttons around it do. */
type Handle = {
  zoomBy?: (factor: number) => void;
  showAll?: () => void;
  /** Whether it did something with the key. */
  onKey: (event: KeyboardEvent) => boolean;
};

type Div = RefObject<HTMLDivElement | null>;

/** What both modes get. */
export type ModeProps = {
  isActive: boolean;
  project: ProjectId;
  isCurrent: boolean;
  isOld: boolean;
  graph: Arrangement | undefined;
  shown: Map<string, Shown>;
  /** What the first view shows. */
  first: TaskBox | undefined;
  /** What the user has selected, also before the graph is there. */
  chosen: TaskId | undefined;
  /** The same if it is in the graph. */
  selected: TaskId | undefined;
  /** What the selected task needs and what waits for it. */
  related: Related;
  onSelect: (task: TaskId | undefined) => void;
  /** The other mode was there just now, so the selected task has to be visible. */
  isInstead: boolean;
  handle: { current: Handle | undefined };
  /** Behind the title, then what floats at the top, and at the bottom with the card in it. */
  around: { behind: Div; top: Div; low: Div };
};

/** What `ViewPart` calls. */
type OnKey = { current: ((event: KeyboardEvent) => void) | undefined };
type ModeChoice = { mode: GraphMode; onMode: (mode: GraphMode) => void };

function Graph({ isActive, project, isStopped, heard: newestHeard, isCurrent, isOld, onKey, mode, onMode }: GraphProps & ModeChoice & { onKey: OnKey }) {
  const lastHeard = useRef(newestHeard);
  if (isActive) lastHeard.current = newestHeard;
  const heard = lastHeard.current;
  const behind = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const buttons = useRef<HTMLDivElement>(null);
  const low = useRef<HTMLDivElement>(null);
  const bottom = useRef<HTMLDivElement>(null);
  const handle = useRef<Handle>(undefined);

  const [finished, setFinished] = useKeptState(`finished ${project}`, () => false, true);
  const [read, readAgain] = useArrangement(project, heard.mark, finished, isActive && isCurrent && !isStopped);
  const graph = isStopped ? undefined : read.graph;
  const shown = useMemo(() => shownOf(heard), [heard.sections, heard.overview]);
  const [chosen, setChosen] = useKeptState<TaskId | undefined>(`chosen ${project}`, () => undefined, true);
  // A task that is finished meanwhile can be gone.
  const selected = graph?.boxes.some(({ task }) => task === chosen) ? chosen : undefined;
  const related = useMemo(() => relatedTo(selected, graph?.ways ?? []), [graph, selected]);
  const first = useMemo(() => graph && firstOf(graph, shown), [graph, shown]);
  const lastMode = useRef(mode);
  const hasChanged = useRef(false);
  if (lastMode.current !== mode) hasChanged.current = true;
  lastMode.current = mode;

  onKey.current = (event) => {
    if (event.key === "Escape" && selected !== undefined) setChosen(undefined);
    else if (!handle.current?.onKey(event)) return;
    event.preventDefault();
  };

  const count = heard.sections?.reduce((sum, one) => sum + one.finished.filter(({ task }) => task !== null).length, 0);
  const isReading = finished !== read.hasFinished;
  const text = isStopped
    ? texts.plan.stopped.web
    : graph
      ? graph.boxes.length === 0 && (read.hasFinished || !count ? texts.plan.empty.web : texts.graph.all_finished.web)
      : !isCurrent
        ? texts.graph.not_connected.web
        : !read.problem && texts.graph.reading.web;
  const chosenOne = selected === undefined ? undefined : shown.get(keyOf(selected, null));
  const around = { behind, top, low };
  const modeProps: ModeProps = {
    ...{ isActive, project, isCurrent, isOld, graph, shown, first, chosen, selected, related, handle, around },
    onSelect: setChosen,
    isInstead: hasChanged.current,
  };
  const other = mode === "rows" ? "boxes" : "rows";
  return (
    <>
      {mode === "rows" ? <GraphRows {...modeProps} /> : <Boxes {...modeProps} buttons={buttons} bottom={bottom} />}
      <div ref={behind} class={`${bars.rowGround} ${styles.behind}`} />
      <div ref={top} class={styles.top}>
        {graph && (!!count || graph.boxes.length > 0) && (
          <div class={styles.controls}>
            {!!count && (
              <button
                class={`${keys.small} ${styles.control} ${styles.finished}`}
                type="button"
                disabled={!isCurrent || isReading}
                onClick={() => setFinished(!finished)}
              >
                {read.hasFinished ? "Hide" : "Show"} {count} finished
              </button>
            )}
            <Round
              name={other === "rows" ? texts.graph.as_rows_button.web : texts.graph.as_boxes_button.web}
              onClick={() => onMode(other)}
            >
              {other === "rows" ? <RowsIcon /> : <GraphIcon />}
            </Round>
          </div>
        )}
        {read.problem && isCurrent && !isStopped && (
          <div class={styles.problem}>
            <p class={COLORS.bad} role="alert">The graph could not be loaded. {read.problem}</p>
            <button class={keys.key} type="button" onClick={readAgain}>{texts.buttons.try_again}</button>
          </div>
        )}
      </div>
      {text && <p class={`${styles.empty} ${COLORS.quiet}`} role="status">{text}</p>}
      <div ref={low} class={styles.low}>
        {mode === "boxes" && graph && graph.boxes.length > 0 && (
          <div ref={buttons} class={styles.zoom}>
            <Round name={texts.graph.zoom_in_button} onClick={() => handle.current?.zoomBy?.(STEP)}><PlusIcon /></Round>
            <Round name={texts.graph.zoom_out_button} onClick={() => handle.current?.zoomBy?.(1 / STEP)}><MinusIcon /></Round>
            <Round name={texts.graph.show_all_button} onClick={() => handle.current?.showAll?.()}><AllIcon /></Round>
          </div>
        )}
        <div ref={bottom} class={styles.bottom} aria-live="polite">
          {chosenOne && <Chosen project={project} task={selected!} {...chosenOne} related={related} />}
        </div>
      </div>
    </>
  );
}

/** The boxes from left to right. */
function Boxes(props: ModeProps & { buttons: Div; bottom: Div }) {
  const { isActive, project, isCurrent, isOld, graph, shown, first, chosen, selected, related, onSelect, isInstead } = props;
  const { handle, around: { behind, top, low }, buttons, bottom } = props;
  const surface = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const world = useRef<HTMLDivElement>(null);

  /** What `draw` and the fingers need, from the last rendering. */
  const now = useRef({ graph, selected, related, isCurrent });
  now.current = { graph, selected, related, isCurrent };
  const room = useRef<Room>({ left: 0, top: 0, right: 1, bottom: 1 });
  /** Of the buttons for the zoom. */
  const corner = useRef<Point | undefined>(undefined);
  const screen = useRef<Screen>({ width: 1, height: 1, rem: 16, line: "", needs: "", waits: "" });
  /** The boxes with their elements, and the scale at which their texts were broken into lines. */
  const placed = useRef<Placed>({ boxes: [], scale: 0, cut: new Set() });
  const settling = useRef<number | undefined>(undefined);
  /** The user wants to see everything, also if it changes. */
  const [seen] = useKeptState<{ view?: View; isWhole?: boolean }>(`graph ${project}`, () => ({}), true);
  const isWhole = useRef(!!seen.isWhole);
  /** Where the user was before, until the graph is there. */
  const back = useRef({ view: seen.view, chosen: isInstead ? undefined : chosen });
  /** Instead of the other mode, it begins where the selected task is. To measure it would end a movement. */
  const begins = useRef(isInstead);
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
    const { graph, related, isCurrent } = now.current;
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
    drawWays(canvas.current!, related, view, screen.current);
  };
  const [camera] = useState(() => new Camera(() => newest.current.draw()));

  const measure = () => {
    const { offsetWidth: width, offsetHeight: height } = surface.current!;
    const { left: x, top: y } = surface.current!.getBoundingClientRect();
    // The card of the selected task, or else the bar.
    const card = bottom.current!.firstElementChild?.getBoundingClientRect().top;
    const end = card ?? low.current!.getBoundingClientRect().bottom;
    room.current = { left: 0, top: top.current!.offsetTop + top.current!.offsetHeight, right: width, bottom: end - y };
    const place = buttons.current?.getBoundingClientRect();
    corner.current = place && { x: place.left - x, y: place.top - y };
    const { color, borderLeftColor, borderRightColor } = getComputedStyle(canvas.current!);
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    if (rem !== screen.current.rem) placed.current.scale = 0;
    screen.current = { width, height, rem, line: color, needs: borderLeftColor, waits: borderRightColor };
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
  const show = (box: TaskBox, isAtOnce = false) => {
    const { graph } = now.current;
    const view = camera.now();
    const next = reveal(view, box, sizeOf(graph!), room.current);
    if (next.x === view.x && next.y === view.y) return;
    isWhole.current = false;
    if (isAtOnce) camera.put(next);
    else camera.glide(next);
  };
  // The finger and the next frame call the newest.
  const newest = useRef({ draw, measure, kept, zoomed });
  newest.current = { draw, measure, kept, zoomed };

  // The boxes that were rendered now are not in their places yet.
  useLayoutEffect(() => {
    if (!isActive) return;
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
      if (graph && first) camera.put(startAt(first, sizeOf(graph), graph, room.current));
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
    if (box && !wasChosen) show(box, begins.current);
    begins.current = false;
  }, [selected]);

  useLayoutEffect(() => {
    if (!isActive) return;
    const update = () => {
      newest.current.measure();
      const { graph } = now.current;
      if (graph) {
        const view = camera.now();
        camera.put(isWhole.current ? whole(graph, room.current, corner.current) : newest.current.zoomed(view, { x: 0, y: 0 }, 1));
      }
    };
    const observer = new ResizeObserver(update);
    // The height of the title, which can get a notice, and of what is below it.
    for (const element of [surface, behind, top]) observer.observe(element.current!);
    // The canvas does not follow the styles by itself.
    const forget = colors.listen(update);
    return () => {
      observer.disconnect();
      forget();
      camera.end();
    };
  }, [isActive]);

  useLayoutEffect(() => {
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
      stop();
      camera.end();
      clearTimeout(settling.current);
    };
  }, []);

  handle.current = {
    zoomBy,
    showAll,
    onKey: (event) => {
      const arrow = ARROWS[event.key];
      if (!graph) return false;
      if (arrow) {
        isWhole.current = false;
        const { x, y, scale } = camera.now();
        camera.glide(kept({ scale, x: x + arrow.x, y: y + arrow.y }));
      } else if (event.key === "+" || event.key === "=") zoomBy(STEP);
      else if (event.key === "-") zoomBy(1 / STEP);
      else if (event.key === "0") showAll();
      else return false;
      return true;
    },
  };
  const boxOf = (target: EventTarget | null) => {
    const element = target instanceof Element ? target.closest<HTMLElement>("[data-task]") : null;
    return graph?.boxes.find(({ task }) => `${task}` === element?.dataset.task);
  };

  return (
    <div
      ref={surface}
      class={`${styles.surface} ${isOld ? states.old : ""}`}
      onClick={({ target }) => onSelect(boxOf(target)?.task)}
      onFocusIn={({ target }) => {
        const box = target instanceof Element && target.matches(":focus-visible") && boxOf(target);
        if (box) show(box);
      }}
    >
      <canvas ref={canvas} class={styles.ways} aria-hidden="true" />
      <div ref={world} class={`${styles.world} ${selected === undefined ? "" : styles.selecting}`}>
        {graph?.boxes.map(({ task }) => {
          const one = shown.get(keyOf(task, null));
          return one && (
            <Box key={task} {...one} task={task} isSelected={task === selected} relation={related.tasks.get(task)} />
          );
        })}
      </div>
    </div>
  );
}

function Round({ name, onClick, children }: { name: string; onClick: () => void; children: ComponentChildren }) {
  return (
    <button
      class={`${keys.small} ${styles.control}`}
      type="button"
      aria-label={name}
      title={name}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

const DIRECTIONS: Record<Direction, string> = { needs: styles.needs, waits: styles.waits };

const LOOKS: Record<Look, string> = {
  good: styles.good,
  bad: styles.bad,
  working: styles.working,
  you: styles.you,
  rest: styles.rest,
  hold: styles.hold,
};

type BoxProps = Shown & { task: TaskId; isSelected: boolean; relation: Relation | undefined };

/** Has all its texts. The styles show those for which there is room, see `placeBoxes`. */
function Box({ item: { icon: sign, title }, section, icon, state, task, isSelected, relation }: BoxProps) {
  const [look] = SIGNS[sign];
  const milestone = milestoneOf(section);
  const place = isSelected
    ? styles.selected
    : relation ? `${DIRECTIONS[relation.direction]} ${relation.level === 1 ? styles.first : styles.second}` : "";
  return (
    <button
      class={`${styles.box} ${LOOKS[look]} ${milestone ? styles.named : ""} ${place}`}
      type="button"
      data-task={task}
      data-look={look}
      data-named={!!milestone}
      aria-label={`${task} ${title}, ${state}${milestone ? `, ${milestone}` : ""}${relation ? `, ${nameOf(relation)}` : ""}`}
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
      {milestone && <span class={styles.milestone}>{milestone}</span>}
    </button>
  );
}

type ChosenProps = Shown & { project: ProjectId; task: TaskId; related: Related };

/** The selected task, with what the colors of the lines mean and the way to its details. */
function Chosen({ project, task, item, section, icon, state, related }: ChosenProps) {
  const milestone = milestoneOf(section);
  return (
    <PageLink class={styles.card} to={{ project, view: "graph", task }}>
      <Disc icon={item.icon} />
      <span class={styles.about}>
        <b><TaskNumbers tasks={[task]} />{item.title}</b>
        {milestone && <span class={COLORS.quiet}>{milestone}</span>}
        <span class={`${styles.does} ${colorOf(icon)}`}>{state}</span>
        <Legend related={related} />
        <span class={styles.more}>{texts.graph.details_button.web}</span>
      </span>
    </PageLink>
  );
}

/** How much the selected task needs and how much waits for it, in the colors of the lines. */
function Legend({ related }: { related: Related }) {
  if (related.tasks.size === 0) return null;
  const [needs, needsMore] = countOf(related, "needs");
  const [waits, waitsMore] = countOf(related, "waits");
  return (
    <span class={styles.legend}>
      {needs > 0 && <span class={styles.needs}>Needs {needs}{needsMore > 0 && <i> +{needsMore} more</i>}</span>}
      {/* Between the words for screen readers. */ " "}
      {waits > 0 && (
        <span class={styles.waits}>
          {waits} {waits === 1 ? "waits" : "wait"} for it{waitsMore > 0 && <i> +{waitsMore} more</i>}
        </span>
      )}
    </span>
  );
}

const sizeOf = (graph: Arrangement): Size => ({ width: graph.box_width, height: graph.box_height });

/** The size of the screen and of the texts, and the colors of the lines. */
type Screen = { width: number; height: number; rem: number; line: string; needs: string; waits: string };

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

/** The size of a title, as `--size-title` in `base.css`, and of its lines. */
const TITLE = 0.9375;
const LINE = 1.32;
/** From this scale on, a box has all its texts. */
const READABLE = 0.62;
/** Nobody can read less, in pixels. */
const LEAST = 8;
/** The size of the state and of the name of the milestone, as a part of the title's, and of its line. */
const NAME = 0.8;
const NAME_LINE = 1.15;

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
  const linesIn = (room: number) => Math.max(1, Math.floor(room / line));
  const name = Math.max(LEAST, font * NAME);
  // The name must not leave a single line for the title and the state.
  const fewer = linesIn(free - name * NAME_LINE);
  const hasNames = size === "large" && fewer > 1;
  const { style } = world;
  world.dataset.size = size;
  world.toggleAttribute("data-names", hasNames);
  style.setProperty("--width", `${width}px`);
  style.setProperty("--height", `${height}px`);
  style.setProperty("--font", `${font}px`);
  style.setProperty("--line", `${line}px`);
  style.setProperty("--lines", `${linesIn(free)}`);
  style.setProperty("--lines-named", `${hasNames ? fewer : linesIn(free)}`);
  style.setProperty("--name", `${name}px`);
  style.setProperty("--name-line", `${name * NAME_LINE}px`);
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
  const [lines, named] = ["--lines", "--lines-named"].map((key) => Number(world.style.getPropertyValue(key)));
  const line = parseFloat(world.style.getPropertyValue("--line"));
  const elements = boxes.filter(([element, box]) => !cut.has(element) && isShown(box)).map(([element]) => element);
  const titles = elements.map((element) => element.querySelector<HTMLElement>("[data-title]")!.offsetHeight);
  elements.forEach((element, index) => {
    cut.add(element);
    const all = element.dataset.named === "true" ? named! : lines!;
    element.style.setProperty("--below", `${Math.max(1, all - Math.round(titles[index]! / line))}`);
  });
}

/** The size of an arrow, and how round the lines turn, at the scale 1. */
const ARROW = { length: 9, half: 5 };
const ROUND = 9;

/** The lines of each level: how thick at the scale 1, at least how thick in pixels, and how strong. */
const LEVELS = {
  1: { thick: 3.5, least: 1.6, alpha: 1 },
  2: { thick: 2.2, least: 1.1, alpha: 0.65 },
};
const OTHERS = { thick: 2, least: 0, alpha: 0.3 };

function drawWays(canvas: HTMLCanvasElement, { layers }: Related, view: View, screen: Screen) {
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
  for (const { relation, ways } of layers) {
    const look = relation ? LEVELS[relation.level] : OTHERS;
    context.strokeStyle = context.fillStyle = relation ? screen[relation.direction] : screen.line;
    context.lineWidth = Math.max(look.least, look.thick * thick);
    // Without a selection, there is only one layer.
    context.globalAlpha = layers.length === 1 ? 1 : look.alpha;
    context.beginPath();
    const arrows = new Path2D();
    for (const way of ways) {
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
