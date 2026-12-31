// Tabs with their contents side by side. A tap, the arrow keys and a swipe slide to another one, with
// the same feel as between the places of the page. Each content scrolls on its own and stays where
// it is while another one is in view.

import type { ComponentChildren, RefObject } from "preact";
import { useId, useLayoutEffect, useRef } from "preact/hooks";
import * as bars from "./bar.module.css";
import { markScrolled } from "./covered";
import { follow } from "./finger";
import { useKeptScroll, useKeptState } from "./kept";
import { Movement, type Part } from "./motion";
import { beyondEnds, EDGE, GIVE, give, goalOf, ungive } from "./places";
import * as styles from "./tabs.module.css";

export type Tab = {
  /** Stays the same while its content changes. */
  key: string;
  name: string;
  content: ComponentChildren;
  /** Gets the element that scrolls. Who gives it also keeps how far that is scrolled, see `kept.ts`. */
  panel?: RefObject<HTMLDivElement | null>;
};

type Props = {
  /** What they are about. */
  label: string;
  /** The only one like it on the page, for what is kept when that loads itself again. */
  name: string;
  /** Without a second one, only the content of the first is there. */
  tabs: [Tab, ...Tab[]];
  /** The key of the one to begin with. After that, only the user changes it. */
  first: string;
};

/** Whether a sideways pull from here can only mean the tabs. */
function isFree(from: Element, all: Element): boolean {
  if (getSelection()?.isCollapsed === false) return false;
  for (let one: Element | null = from; one && one !== all; one = one.parentElement) {
    if (one.scrollWidth > one.clientWidth && /auto|scroll/.test(getComputedStyle(one).overflowX)) return false;
  }
  return true;
}

/** Fills the content of a `Sheet`, which has to be a flex container with a column. */
export function Tabs({ label, name, tabs, first }: Props) {
  const id = useId();
  const [chosen, setChosen] = useKeptState(`tab ${name}`, () => first);
  const found = tabs.findIndex(({ key }) => key === chosen);
  const current = Math.max(0, found);
  const last = tabs.length - 1;
  const all = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const panels = useRef<HTMLDivElement>(null);
  const marker = useRef<HTMLSpanElement>(null);
  /** Always there, also while nothing moves. Its places count from 0. */
  const movement = useRef<Movement | undefined>(undefined);

  const goTo = (place: number, speed?: number) => {
    void movement.current!.to(place, speed);
    setChosen(tabs[place]!.key);
  };
  // The finger calls the newest.
  const newest = useRef({ goTo, current, last });
  newest.current = { goTo, current, last };

  // Also when one comes or goes beside the one in view, which then stays in view without a movement.
  useLayoutEffect(() => {
    if (found < 0) setChosen(tabs[0].key);
    movement.current?.put(current);
    const parts = [...panels.current!.children].map((panel, index): Part => [
      panel as HTMLElement,
      (at) => ({ transform: at === index ? "none" : `translateX(${(index - at) * 100}%)` }),
    ]);
    if (marker.current) parts.push([marker.current, (at) => ({ transform: `translateX(${at * 100}%)` })]);
    movement.current = new Movement(parts, current, last, GIVE);
  }, [tabs.map(({ key }) => key).join(" ")]);

  // The focus goes with the user, so that the keys scroll what is in view. Elsewhere it stays.
  useLayoutEffect(() => {
    const { activeElement } = document;
    if (!activeElement) return;
    const isInList = !!list.current?.contains(activeElement);
    if (!isInList && !all.current!.contains(activeElement) && !activeElement.contains(all.current)) return;
    const next = (isInList ? list : panels).current!.children[current] as HTMLElement;
    // Browsers can show a ring here that nobody asked for with the keyboard.
    if (!isInList) {
      next.setAttribute("data-quiet", "");
      next.addEventListener("blur", () => next.removeAttribute("data-quiet"), { once: true });
    }
    next.focus({ preventScroll: true });
  }, [tabs[current]!.key]);

  // The shadow is that of the sheet, if there is no list.
  useLayoutEffect(
    () => markScrolled(all.current!.closest("dialog")!, panels.current!.children[current] as HTMLElement),
    [tabs[current]!.key],
  );

  useLayoutEffect(() => {
    const element = panels.current!;
    let from = 0;
    const stop = follow(element, {
      axis: "x",
      isOurs: (target, _way, isMouse, start) => {
        if (isMouse || newest.current.last === 0) return false;
        if (start.clientX < EDGE || start.clientX > innerWidth - EDGE) return false;
        return isFree(target, element);
      },
      onBegin: () => (from = beyondEnds(movement.current!.now().at, newest.current.last, ungive)),
      onMove: (way) =>
        movement.current!.put(beyondEnds(from - way / element.offsetWidth, newest.current.last, give)),
      onEnd: (way, speed) => {
        const place = goalOf(movement.current!.now().at, way, speed, newest.current.last);
        newest.current.goTo(place, -speed / element.offsetWidth);
      },
      onCancel: () => newest.current.goTo(newest.current.current),
    });
    return () => {
      stop();
      movement.current!.put(newest.current.current);
    };
  }, []);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const goals: Record<string, number> = {
      ArrowLeft: current === 0 ? last : current - 1,
      ArrowRight: current === last ? 0 : current + 1,
      Home: 0,
      End: last,
    };
    const goal = goals[event.key];
    if (goal === undefined) return;
    event.preventDefault();
    goTo(goal);
  };

  const hasTabs = last > 0;
  const idOf = (kind: string, { key }: Tab) => `${id}-${kind}-${key}`;
  return (
    <div ref={all} class={styles.all}>
      {hasTabs && (
        <div key="list" ref={list} class={`${styles.list} ${bars.rising}`} role="tablist" aria-label={label} onKeyDown={onKeyDown}>
          {tabs.map((tab, index) => (
            <button
              key={tab.key}
              id={idOf("tab", tab)}
              class={styles.tab}
              type="button"
              role="tab"
              aria-selected={index === current}
              aria-controls={idOf("panel", tab)}
              tabIndex={index === current ? 0 : -1}
              onClick={() => goTo(index)}
            >
              {tab.name}
            </button>
          ))}
          <span
            key="marker"
            ref={marker}
            class={styles.marker}
            style={{ width: `${100 / tabs.length}%` }}
            aria-hidden="true"
          />
        </div>
      )}
      <div key="panels" ref={panels} class={styles.panels}>
        {tabs.map((tab, index) => (
          <Panel
            key={tab.key}
            name={`${name} ${tab.key}`}
            given={tab.panel}
            id={idOf("panel", tab)}
            tab={hasTabs ? idOf("tab", tab) : undefined}
            isCurrent={index === current}
          >
            {tab.content}
          </Panel>
        ))}
      </div>
    </div>
  );
}

type PanelProps = {
  name: string;
  given: Tab["panel"];
  id: string;
  /** The ID of its tab, if there are any. */
  tab: string | undefined;
  isCurrent: boolean;
  children: ComponentChildren;
};

function Panel({ name, given, id, tab, isCurrent, children }: PanelProps) {
  const own = useRef<HTMLDivElement>(null);
  useKeptScroll(own, name);
  return (
    <div
      ref={given ?? own}
      id={id}
      class={styles.panel}
      role={tab ? "tabpanel" : undefined}
      aria-labelledby={tab}
      tabIndex={tab ? 0 : -1}
      inert={!isCurrent}
    >
      {children}
    </div>
  );
}
