// Tells which card is in front after the user has swiped. A list also scrolls by itself, such as
// when a card goes away, and that is no swipe.

import { useRef } from "preact/hooks";

const HAS_END = "onscrollend" in window;
/** After this time without scrolling, it rests. Browsers without `scrollend` need it. */
const QUIET = HAS_END ? 500 : 150;
/** A wheel or a trackpad scrolls right after its event, in milliseconds. */
const WHEEL = 200;

/** The card at the start, or the last one if the list cannot scroll any further. */
function frontOf(list: HTMLElement): Element | undefined {
  const cards = [...list.children];
  if (list.scrollLeft > 0 && list.scrollLeft >= list.scrollWidth - list.clientWidth - 1) return cards.at(-1);
  const start = list.getBoundingClientRect().left + parseFloat(getComputedStyle(list).paddingLeft);
  const wayTo = (card: Element) => Math.abs(card.getBoundingClientRect().left - start);
  return cards.sort((a, b) => wayTo(a) - wayTo(b))[0];
}

/** What a list needs to call `onFront` with the number of its card in front, once it rests. */
export function useSwipe(onFront: (index: number) => void) {
  const newest = useRef(onFront);
  newest.current = onFront;
  const swipe = useRef({
    isHeld: false,
    isSwiped: false,
    wheel: -WHEEL,
    /** What was in front before. */
    front: undefined as Element | undefined,
    timer: 0,
  }).current;

  const begin = (list: HTMLElement) => {
    if (!swipe.isSwiped) swipe.front = frontOf(list);
  };
  const rest = (list: HTMLElement) => {
    if (!swipe.isSwiped || swipe.isHeld) return;
    clearTimeout(swipe.timer);
    swipe.isSwiped = false;
    const front = frontOf(list);
    if (front && front !== swipe.front) newest.current([...list.children].indexOf(front));
  };
  const restSoon = (list: HTMLElement) => {
    clearTimeout(swipe.timer);
    swipe.timer = setTimeout(() => rest(list), QUIET);
  };
  type On<Kind extends Event> = Kind & { currentTarget: HTMLElement };
  const release = ({ currentTarget, touches }: On<TouchEvent>) => {
    swipe.isHeld = touches.length > 0;
    // If it rests already, nothing else says so.
    restSoon(currentTarget);
  };
  return {
    onTouchStart: ({ currentTarget }: On<TouchEvent>) => {
      begin(currentTarget);
      swipe.isHeld = true;
    },
    onTouchEnd: release,
    onTouchCancel: release,
    onWheel: ({ currentTarget }: On<WheelEvent>) => {
      begin(currentTarget);
      swipe.wheel = performance.now();
    },
    onScroll: ({ currentTarget }: On<Event>) => {
      if (swipe.isHeld || performance.now() - swipe.wheel < WHEEL) swipe.isSwiped = true;
      if (swipe.isSwiped) restSoon(currentTarget);
    },
    onScrollEnd: ({ currentTarget }: On<Event>) => rest(currentTarget),
  };
}
