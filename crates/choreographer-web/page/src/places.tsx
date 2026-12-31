// The places of the page, side by side, and the bar with a stop for each. Swiping and tapping a stop
// slide to another place. A project that is opened with its card grows out of it instead, and
// shrinks back with the back gesture. One movement does either, so nobody sees both at once.

import type { ComponentChildren, JSX } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import { follow } from "./finger";
import { Growing, growOutOf } from "./growing";
import { useIsKeyboardOpen } from "./keyboard";
import { isCalm, Movement, type Part } from "./motion";
import { pulled, sent } from "./pill";
import * as styles from "./places.module.css";
import { usePulse } from "./pulse";
import { addressOf, goBeside, mayMove, type Route } from "./route";
import * as shimmer from "./shimmer.module.css";
import { needYou } from "./status";

/** How many decisions wait there. */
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

/** The pill loses this part of its height for each place that it is longer. */
const THINNER = 0.3;

/** Where a finger that pulls beyond an end has it. */
export const give = (over: number) => (GIVE * over) / (over + GIVE / LOOSE);
/** The other way round, so that nothing jumps when a finger takes it over there. */
export const ungive = (given: number) => (given * GIVE) / LOOSE / (GIVE - given);

export function beyondEnds(at: number, last: number, change: (over: number) => number): number {
  if (at < 0) return -change(-at);
  return at > last ? last + change(at - last) : at;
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
  // A sheet is above the places. The cards never move them, also if there is only one.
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

type Moving = {
  movement: Movement;
  /** Otherwise it slides. */
  isGrowing: boolean;
  onRest?: () => void;
};

type Props = {
  /** The first is the list, and all others belong to the project. */
  stops: Stop[];
  /** Counts from 0. */
  current: number;
  /** The ID of the element with the card of the project as its only child. */
  card: string | undefined;
  /** The user is there, and nothing moves any more. */
  onArrive: (place: number) => void;
  /** A `Place` for each stop. Sheets can be next to them. */
  children: ComponentChildren;
};

export function Places({ stops, current, card, onArrive, children }: Props) {
  const all = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLSpanElement>(null);
  const stretch = useRef(pulled(current, 0));
  /** Always there, also while nothing moves. Its places count from 0. */
  const moving = useRef<Moving | undefined>(undefined);
  /** Where it moves to, or is. */
  const goal = useRef(current);
  const shownCard = useRef(card);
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
        return { transform: `translateX(${place * 100}%) scale(${width}, ${1 - THINNER * 2 * half})` };
      },
    ]);

  const slideFrom = (at: number) => {
    moving.current?.movement.put(at);
    moving.current?.onRest?.();
    stretch.current = pulled(at, 0);
    const parts = elements().map((element, index): Part => [
      element,
      (at) => ({ transform: at === index ? "none" : `translateX(${(index - at) * 100}%)` }),
    ]);
    const movement = new Movement([...parts, ...pillParts()], at, Math.max(0, stops.length - 1), GIVE);
    moving.current = { movement, isGrowing: false };
  };
  const growFrom = (at: number) => {
    slideFrom(at);
    const [list, project] = elements();
    if (!list || !project || !card) return;
    list.style.transform = project.style.transform = "none";
    const { parts, onRest } = growOutOf(card, project);
    moving.current = { movement: new Movement([...parts, ...pillParts()], at), isGrowing: true, onRest };
  };

  const arrive = (place: number) => {
    slideFrom(place);
    onArrive(place);
    // For the keyboard and screen readers, which go on there. A stop that was used keeps the focus.
    const { activeElement } = document;
    if (activeElement?.closest("nav") || elements()[place]?.contains(activeElement)) return;
    const next = place === 0
      ? card && document.getElementById(card)?.querySelector("a")
      : elements()[place]?.querySelector<HTMLElement>("[tabindex]");
    if (next) next.focus({ preventScroll: true });
  };
  const moveTo = (place: number, speed?: number) => {
    goal.current = place;
    const { movement } = moving.current!;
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

  // Something else than the finger or a stop has changed the place: a card, or the browser.
  useLayoutEffect(() => {
    const from = goal.current;
    const isOther = shownCard.current !== card;
    shownCard.current = card;
    if (!moving.current || isOther) slideFrom(from);
    if (from === current && !isOther) return;
    goal.current = current;
    if (from === current || !mayMove()) return arrive(current);
    const { movement, isGrowing } = moving.current!;
    // Back from the middle of sliding goes on sliding. A card is only there to tap when that is over.
    const isResting = movement.now().at === from;
    if (from + current === 1 && !isGrowing && (current === 1 || isResting)) growFrom(from);
    moveTo(current);
  }, [current, card]);

  useLayoutEffect(() => {
    const element = all.current!;
    let from = 0;
    const last = () => (moving.current!.isGrowing ? 1 : Math.max(0, newest.current.stops.length - 1));
    const stop = follow(element, {
      axis: "x",
      isOurs: (target, _way, isMouse, start) => {
        if (isMouse || newest.current.stops.length < 2) return false;
        if (start.clientX < EDGE || start.clientX > innerWidth - EDGE) return false;
        return isFree(target, element);
      },
      onBegin: () => {
        const { at } = moving.current!.movement.now();
        stretch.current = pulled(at, stretch.current(at));
        from = beyondEnds(at, last(), ungive);
      },
      onMove: (way) =>
        moving.current!.movement.put(beyondEnds(from - way / element.offsetWidth, last(), give)),
      onEnd: (way, speed) => {
        const place = goalOf(moving.current!.movement.now().at, way, speed, last());
        newest.current.goTo(place, -speed / element.offsetWidth);
      },
      onCancel: () => newest.current.goTo(goal.current),
    });
    return () => {
      stop();
      moving.current!.movement.put(goal.current);
      moving.current!.onRest?.();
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
      <Growing>{children}</Growing>
    </div>
  );
}
