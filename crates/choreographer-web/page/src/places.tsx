// The places of the page, side by side, and the bar with a stop for each. Swiping and tapping a stop
// slide to another place.

import type { ComponentChildren, JSX } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import { follow } from "./finger";
import { useIsKeyboardOpen } from "./keyboard";
import { isCalm, Movement, type Part } from "./motion";
import { pulled, sent } from "./pill";
import * as styles from "./places.module.css";
import { usePulse } from "./pulse";
import { addressOf, goBeside, mayMove, type Route } from "./route";
import type { ProjectId } from "./types";
import * as shimmer from "./shimmer.module.css";
import { needYou } from "./status";

/** How much waits for the user there. */
export type Count = {
  number: number;
  /** Otherwise it is only what was known last. */
  isCurrent: boolean;
};

export type Stop = {
  name: string;
  route: Route;
  /** Where a tap leads if the user is there already. */
  again?: Route;
  count?: Count;
  /** The count pulses when this changes. */
  pulse: number;
  isWorking?: boolean;
  Icon: () => JSX.Element;
};

/** Pixels in one millisecond. A quicker finger changes the place, however short its way is. */
const FLICK = 0.4;
/** But not one that only trembles. */
const SHORTEST = 16;
/** A slow finger has to pull a place by this part of its width. */
const FAR = 1 / 3;
/** The back gesture of Android begins in this strip at both edges, in pixels. */
export const EDGE = 32;
/** The first and the last place give way by less than this part of their width. */
export const GIVE = 0.12;
/** The part of the finger's way that they follow at first. */
const LOOSE = 0.35;


/** Where a finger that pulls beyond an end has it. */
export const give = (over: number) => (GIVE * over) / (over + GIVE / LOOSE);
/** The other way round, so that nothing jumps when a finger takes it over there. */
export const ungive = (given: number) => (given * GIVE) / LOOSE / (GIVE - given);

export function beyondEnds(at: number, last: number, change: (over: number) => number): number {
  if (at < 0) return -change(-at);
  return at > last ? last + change(at - last) : at;
}

/**
 * Where the header of all places is, in widths of the page. It stays, except beside a place with a bar
 * of its own: then it comes and leaves with the place next to it. It is 1 or -1 when it is gone.
 */
export function headerAt(at: number, own: boolean[]): number {
  const inside = Math.min(own.length - 1, Math.max(0, at));
  const [before, after] = [Math.floor(inside), Math.ceil(inside)];
  if (!own[before] && !own[after]) return 0;
  if (own[before]) return own[after] ? 1 : after - inside;
  return before - inside;
}

/** The place to go to when the finger leaves. Its way and speed are pixels to the right. */
export function goalOf(at: number, way: number, speed: number, last: number): number {
  const isFlick = Math.abs(speed) > FLICK && Math.abs(way) > SHORTEST;
  const isOnward = (isFlick ? speed : way) < 0;
  const before = Math.floor(at);
  const part = at - before;
  const needed = isFlick ? 0 : FAR;
  const goal = isOnward ? (part > needed ? before + 1 : before) : part < 1 - needed ? before : before + 1;
  return Math.min(last, Math.max(0, goal));
}

const FIELDS = "input, textarea";

/** Whether a sideways pull from here can only mean the places. */
function isFree(from: Element, all: Element): boolean {
  // A sheet is above the places. What scrolls sideways never moves them, also if all of it is visible.
  if (from.closest("dialog, [data-sideways]")) return false;
  const field = from.closest(FIELDS);
  // There it moves the cursor.
  if (field && field === document.activeElement) return false;
  if (getSelection()?.isCollapsed === false) return false;
  for (let one: Element | null = from; one && one !== all; one = one.parentElement) {
    // The columns of the files: a finger never scrolls them sideways.
    if (one.hasAttribute("data-yields")) continue;
    if (one.scrollWidth > one.clientWidth && /auto|scroll/.test(getComputedStyle(one).overflowX)) return false;
  }
  return true;
}

type Props = {
  /** The first is the Inbox, and all others belong to the project. */
  stops: Stop[];
  /** Counts from 0. */
  current: number;
  /** That of the stops. Another one has places of its own. */
  project: ProjectId | undefined;
  /** For each place, whether what is open there has a bar of its own. */
  own: boolean[];
  /** The user is there, and nothing moves any more. */
  onArrive: (place: number) => void;
  /** The header, and a `Place` for each stop. Sheets can be next to them. */
  children: ComponentChildren;
};

export function Places({ stops, current, project, own, onArrive, children }: Props) {
  const all = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLSpanElement>(null);
  const stretch = useRef(pulled(current, 0));
  /** Always there, also while nothing moves. Its places count from 0. */
  const moving = useRef<Movement | undefined>(undefined);
  /** Where it moves to, or is. */
  const goal = useRef(current);
  const shownProject = useRef(project);
  const isKeyboardOpen = useIsKeyboardOpen();

  const elements = () => [...all.current!.querySelectorAll<HTMLElement>(":scope > [data-place]")];
  // Two pills that part, and an area between their middles. One that is stretched would have other ends.
  const pillParts = (): Part[] =>
    [...(pill.current?.children ?? [])].map((element, index) => [
      element as HTMLElement,
      (at) => {
        const half = isCalm() ? 0 : stretch.current(at);
        const place = at + [-half, half, 0][index]!;
        const width = index === 2 ? 2 * half : 1;
        return { transform: `translateX(${place * 100}%) scaleX(${width})` };
      },
    ]);

  const owned = useRef(own);
  owned.current = own;
  const headerPart = (): Part[] =>
    [...all.current!.querySelectorAll<HTMLElement>(":scope > [data-header]")].map((element) => [
      element,
      (at) => {
        const way = headerAt(at, owned.current);
        return { transform: way === 0 ? "none" : `translateX(${way * 100}%)` };
      },
    ]);

  const slideFrom = (at: number) => {
    moving.current?.put(at);
    stretch.current = pulled(at, 0);
    const parts = elements().map((element, index): Part => [
      element,
      (at) => ({ transform: at === index ? "none" : `translateX(${(index - at) * 100}%)` }),
    ]);
    moving.current = new Movement([...parts, ...headerPart(), ...pillParts()], at, Math.max(0, stops.length - 1), GIVE);
  };

  const arrive = (place: number) => {
    slideFrom(place);
    onArrive(place);
    // For the keyboard and screen readers, which go on there. A stop that was used keeps the focus.
    const { activeElement } = document;
    if (activeElement?.closest("nav") || elements()[place]?.contains(activeElement)) return;
    elements()[place]?.querySelector<HTMLElement>("[tabindex]")?.focus({ preventScroll: true });
  };
  const moveTo = (place: number, speed?: number) => {
    goal.current = place;
    const movement = moving.current!;
    const { at } = movement.now();
    stretch.current = sent(at, place, stretch.current(at));
    void movement.to(place, speed).then((hasArrived) => hasArrived && newest.current.arrive(place));
  };
  const goTo = (place: number, speed?: number, isAgain = false) => {
    const stop = stops[place];
    // The project can be gone while a finger pulls.
    if (!stop) return moveTo(goal.current);
    moveTo(place, speed);
    goBeside((isAgain && stop.again) || stop.route);
  };
  // The finger and the end of a movement call the newest.
  const newest = useRef({ arrive, goTo, stops });
  newest.current = { arrive, goTo, stops };

  // Something else than the finger or a stop has changed the place: an item, or the browser.
  useLayoutEffect(() => {
    const from = goal.current;
    const isOther = shownProject.current !== project;
    shownProject.current = project;
    if (!moving.current || isOther) slideFrom(from);
    if (from === current && !isOther) return;
    goal.current = current;
    if (from === current || !mayMove()) return arrive(current);
    moveTo(current);
  }, [current, project]);

  // Something with a bar of its own was opened or closed here. A movement looks again when it ends.
  useLayoutEffect(() => {
    if (moving.current!.now().at === goal.current) slideFrom(goal.current);
  }, [own.join()]);

  useLayoutEffect(() => {
    const element = all.current!;
    let from = 0;
    const last = () => Math.max(0, newest.current.stops.length - 1);
    const stop = follow(element, {
      axis: "x",
      isOurs: (target, _way, isMouse, start) => {
        if (isMouse || newest.current.stops.length < 2) return false;
        if (start.clientX < EDGE || start.clientX > innerWidth - EDGE) return false;
        return isFree(target, element);
      },
      onBegin: () => {
        const { at } = moving.current!.now();
        stretch.current = pulled(at, stretch.current(at));
        from = beyondEnds(at, last(), ungive);
      },
      onMove: (way) =>
        moving.current!.put(beyondEnds(from - way / element.offsetWidth, last(), give)),
      onEnd: (way, speed) => {
        const place = goalOf(moving.current!.now().at, way, speed, last());
        newest.current.goTo(place, -speed / element.offsetWidth);
      },
      onCancel: () => newest.current.goTo(goal.current),
    });
    return () => {
      stop();
      moving.current!.put(goal.current);
    };
  }, []);

  return (
    <div class={styles.page}>
      <div ref={all} class={`${styles.places} ${isKeyboardOpen ? styles.withoutBar : ""}`}>{children}</div>
      {stops.length > 1 && (
        <nav class={styles.bar} aria-label="Places" hidden={isKeyboardOpen}>
          <ul class={styles.stops}>
            {stops.map((stop, index) => (
              <li key={stop.name} class={styles.stop}>
                <StopLink stop={stop} isCurrent={index === current} onOpen={() => goTo(index, undefined, index === current)} />
                {index === 0 && <span ref={pill} class={styles.pill} aria-hidden="true"><i /><i /><i /></span>}
              </li>
            ))}
          </ul>
        </nav>
      )}
    </div>
  );
}

type StopProps = { stop: Stop; isCurrent: boolean; onOpen: () => void };

function StopLink({ stop: { name, route, again, count, pulse, isWorking, Icon }, isCurrent, onOpen }: StopProps) {
  const number = usePulse<HTMLSpanElement>(pulse);
  const open = (event: Event) => {
    event.preventDefault();
    onOpen();
  };
  const shown = !isCurrent && count && count.number > 0 ? count : undefined;
  const waits = shown && `, ${shown.number} ${shown.isCurrent ? needYou(shown.number) : "needed you when last seen"}`;
  const label = `${name}${waits || ""}${isWorking ? ", works now" : ""}`;
  return (
    <a
      class={`${styles.link} ${isWorking ? `${shimmer.working} ${styles.working}` : ""}`}
      href={addressOf((isCurrent && again) || route)}
      aria-current={isCurrent ? "page" : undefined}
      aria-label={label === name ? undefined : label}
      onClick={open}
    >
      <span class={styles.sign}>
        <Icon />
        {isWorking && <span class={styles.light}><Icon /></span>}
      </span>
      <span class={shimmer.text}>{name}</span>
      {shown && <span ref={number} class={`${styles.count} ${shown.isCurrent ? "" : styles.old}`}>{shown.number}</span>}
    </a>
  );
}

/** One place. It stays as it is while the user is elsewhere, but nobody can use it. */
export function Place({ isCurrent, children }: { isCurrent: boolean; children: ComponentChildren }) {
  return (
    <div class={styles.place} data-place inert={!isCurrent}>
      <div class={styles.inside} tabIndex={-1}>{children}</div>
    </div>
  );
}
