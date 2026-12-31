// Cards that glide to their new places when something changes. Only what is visible moves.

import { Component, type ComponentChildren, createRef } from "preact";
import * as styles from "./gliding.module.css";
import { EASE, isCalm } from "./motion";

const TIME = { duration: 320, easing: EASE };
/** The others move into its place meanwhile. */
const LEAVING = { duration: 160, easing: "ease-out" };

type Props = {
  /** The cards only move when one of these is another one. */
  changes: unknown[];
  /** Lists with `data-list`, and in them cards with a `data-card` that stays the same. */
  children: ComponentChildren;
};

type Spot = { card: HTMLElement; list: Element | null; place: DOMRect; isVisible: boolean };
type Spots = Map<string, Spot>;

const meets = (one: DOMRect, other: DOMRect) =>
  one.left < other.right && one.right > other.left && one.top < other.bottom && one.bottom > other.top;

export class Gliding extends Component<Props> {
  private readonly stage = createRef<HTMLDivElement>();
  /** Copies of cards that leave their list, because a list cuts off what is outside of it. */
  private readonly copies = createRef<HTMLDivElement>();
  private running: Animation[] = [];

  override getSnapshotBeforeUpdate({ changes }: Props): Spots | null {
    if (changes.every((one, index) => one === this.props.changes[index]) || isCalm()) return null;
    const spots = this.spots();
    // What was on its way goes on from where it is.
    for (const copy of this.copies.current!.querySelectorAll<HTMLElement>("[data-card]")) {
      const place = copy.getBoundingClientRect();
      spots.set(copy.dataset.card!, { card: copy, list: null, place, isVisible: true });
    }
    // Without cards, it has just opened.
    return spots.size > 0 ? spots : null;
  }

  override componentDidUpdate(_props: Props, _state: unknown, before: Spots | null) {
    if (!before) return;
    for (const animation of this.running) animation.cancel();
    this.running = [];
    this.copies.current!.replaceChildren();
    const after = this.spots();
    for (const [key, to] of after) {
      const from = before.get(key);
      const isSame = from?.list === to.list;
      if (from && (isSame ? from.isVisible || to.isVisible : from.isVisible && to.isVisible)) this.glide(from, to, isSame);
      else {
        if (to.isVisible) this.play(to.card, [{ opacity: 0 }, { opacity: 1 }], TIME);
        if (from) this.leave(from);
      }
    }
    for (const [key, from] of before) if (!after.has(key)) this.leave(from);
  }

  /** Where all cards are now, also on their way. */
  private spots(): Spots {
    const spots: Spots = new Map();
    const stage = this.stage.current!.getBoundingClientRect();
    for (const list of this.stage.current!.querySelectorAll("[data-list]")) {
      const area = list.getBoundingClientRect();
      for (const card of list.querySelectorAll<HTMLElement>("[data-card]")) {
        const place = card.getBoundingClientRect();
        spots.set(card.dataset.card!, { card, list, place, isVisible: meets(place, area) && meets(place, stage) });
      }
    }
    return spots;
  }

  private glide({ place: from }: Spot, { card, place: to }: Spot, isSame: boolean) {
    const [x, y] = [from.left - to.left, from.top - to.top];
    if (x === 0 && y === 0) return;
    const way = [{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }];
    if (isSame) return this.play(card, way, TIME);
    this.play(card, [{ opacity: 0 }, { opacity: 0 }], TIME);
    const copy = this.copy(card, to);
    this.play(copy, way, TIME, () => copy.remove());
  }

  private leave({ card, place, isVisible }: Spot) {
    if (!isVisible) return;
    const copy = this.copy(card, place);
    // Nothing goes on from here.
    delete copy.dataset.card;
    this.play(copy, [{ opacity: 1 }, { opacity: 0 }], LEAVING, () => copy.remove());
  }

  private copy(card: HTMLElement, { left, top, width, height }: DOMRect): HTMLElement {
    const copy = card.cloneNode(true) as HTMLElement;
    const stage = this.stage.current!.getBoundingClientRect();
    Object.assign(copy.style, {
      position: "absolute",
      left: `${left - stage.left}px`,
      top: `${top - stage.top}px`,
      width: `${width}px`,
      height: `${height}px`,
    });
    this.copies.current!.append(copy);
    return copy;
  }

  private play(element: HTMLElement, frames: Keyframe[], time: KeyframeAnimationOptions, onEnd?: () => void) {
    const animation = element.animate(frames, time);
    if (onEnd) animation.onfinish = onEnd;
    this.running.push(animation);
  }

  override render({ children }: Props) {
    return (
      <div ref={this.stage} class={styles.stage}>
        {children}
        <div ref={this.copies} class={styles.copies} aria-hidden="true" />
      </div>
    );
  }
}
