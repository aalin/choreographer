// The plan has three views: the list, the board and the graph. This is the switch between them, and
// the part of the page in which the board and the graph are. The title above it and the bar below it
// stay, and only this part fades.

import type { ComponentChildren, JSX } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { BoardIcon, GraphIcon, ListIcon } from "./icons";
import { PageLink } from "./links";
import { Movement } from "./motion";
import { goBeside, mayMove, type ViewName } from "./route";
import type { ProjectId } from "./types";
import * as styles from "./views.module.css";

const VIEWS: [ViewName | undefined, string, () => JSX.Element][] = [
  [undefined, texts.views.list.web, ListIcon],
  ["board", texts.buttons.board, BoardIcon],
  ["graph", texts.views.graph.web, GraphIcon],
];

export function ViewSwitch({ project, view }: { project: ProjectId; view: ViewName | undefined }) {
  const nav = useRef<HTMLElement>(null);
  // The focus was in the view that the user has left with a key.
  useLayoutEffect(() => {
    if (!document.activeElement?.closest("[data-view][inert]")) return;
    nav.current!.querySelector<HTMLElement>("[aria-current]")!.focus({ preventScroll: true });
  }, [view]);
  return (
    <nav ref={nav} class={styles.switch} aria-label={texts.views.label.web}>
      {VIEWS.map(([one, name, ViewIcon]) => (
        <PageLink key={name} class={styles.link} to={{ project, view: one }} isBeside isCurrent={one === view}>
          <ViewIcon />{name}
        </PageLink>
      ))}
    </nav>
  );
}

/** What the board and the graph get from the page. */
export type ViewState = {
  /** It is the view of the plan, also while the user is at another place. */
  isOpen: boolean;
  /** Nothing is above it, so the keys are for it. */
  hasKeys: boolean;
};

/** Longer than fading takes. */
const COVERED = 400;

type Props = ViewState & {
  project: ProjectId;
  name: string;
  /** Another view opens in its place, and not the list. */
  isReplaced: boolean;
  /** A finger that moves sideways changes the place, as in the list. */
  canSwipe?: boolean;
  /** Prevents the default if it does something with the key. */
  onKey?: (event: KeyboardEvent) => void;
  children: ComponentChildren;
};

/** Around the board or the graph. Its children are there until it has faded out. */
export function ViewPart({ isOpen, ...props }: Props) {
  const [isThere, setThere] = useState(isOpen);
  useLayoutEffect(() => {
    if (isOpen) setThere(true);
  }, [isOpen]);
  return isOpen || isThere ? <Fading {...props} isOpen={isOpen} onGone={() => setThere(false)} /> : null;
}

function Fading({ isOpen, hasKeys, project, name, isReplaced, canSwipe, onKey, children, onGone }: Props & { onGone: () => void }) {
  const part = useRef<HTMLElement>(null);
  const movement = useRef<Movement | undefined>(undefined);
  useLayoutEffect(() => {
    movement.current ??= new Movement(
      [[part.current!, (at) => ({ opacity: `${1 - at}` })]],
      isOpen && mayMove() ? 1 : 0,
    );
    if (!isOpen && !mayMove()) return onGone();
    if (isReplaced) {
      // It stays until the other one covers it, or the list would shine through both.
      const timer = setTimeout(onGone, COVERED);
      return () => clearTimeout(timer);
    }
    void movement.current.to(isOpen ? 0 : 1).then((hasArrived) => hasArrived && !isOpen && onGone());
  }, [isOpen, isReplaced]);

  const newest = useRef(onKey);
  newest.current = onKey;
  // Everywhere, because the focus can also be on the switch or on nothing.
  useEffect(() => {
    if (!hasKeys) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
      newest.current?.(event);
      if (event.defaultPrevented || event.key !== "Escape") return;
      event.preventDefault();
      goBeside({ project });
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, [hasKeys, project]);
  return (
    // A finger that moves sideways here never changes the place, unless it can swipe.
    <section
      ref={part}
      class={`${styles.part} ${isOpen ? styles.open : ""}`}
      aria-label={name}
      inert={!isOpen}
      data-view
      data-sideways={!canSwipe || undefined}
    >
      {children}
    </section>
  );
}
