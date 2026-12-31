import { useEffect, useRef } from "preact/hooks";
import type { Card } from "./decided";
import { SIGNS, TickIcon } from "./icons";
import { PageLink } from "./links";
import * as styles from "./needs.module.css";
import { TaskNumbers } from "./number";
import type { Route } from "./route";
import { useSwipe } from "./swipe";
import type { Need, ProjectId } from "./types";

type Props = {
  project: ProjectId;
  cards: Card[];
  /** The user has swiped to this card. Nothing else calls it. */
  onSwipe: (need: Need) => void;
};

/** What waits for the user, as cards to swipe through. */
export function Needs({ project, cards, onSwipe }: Props) {
  const swipe = useSwipe((index) => cards[index] && onSwipe(cards[index].need));
  if (cards.length === 0) {
    return <h2 class={`${styles.title} ${styles.free}`}><TickIcon /> NEEDS YOU <span>Nothing right now.</span></h2>;
  }
  const hasFlat = cards.some(({ need }) => !sheetOf(project, need));
  return (
    <section>
      <h2 class={styles.title}>NEEDS YOU {cards.length}</h2>
      {/* A swipe here never changes the place, see `places.tsx`. */}
      <ul class={styles.cards} data-sideways {...swipe}>
        {cards.map((card) => (
          <NeedCard key={card.key} card={card} to={sheetOf(project, card.need)} />
        ))}
      </ul>
      {hasFlat && <p class={styles.hint}>You decide about cards without › in the TUI.</p>}
    </section>
  );
}

function NeedCard({ card, to }: { card: Card; to: Route | undefined }) {
  const { need, result, isLeaving } = card;
  const item = useRef<HTMLLIElement>(null);
  const isDecided = result !== undefined;
  useEffect(() => {
    if (isDecided) item.current?.scrollIntoView({ inline: "center", block: "nearest" });
  }, [isDecided]);
  const [, KindIcon] = SIGNS[need.icon];
  const content = (
    <>
      <p class={styles.kind}>{isDecided ? <><TickIcon />{result}</> : <><KindIcon />{need.words}</>}</p>
      {/* A note about the project is often an error. */}
      <h3 class={need.about ? undefined : "can-select"}><TaskNumbers tasks={need.tasks} />{need.title}</h3>
    </>
  );
  const look = isDecided ? `${styles.open} ${styles.decided}` : to ? styles.open : styles.flat;
  const name = `${styles.card} ${look}`;
  return (
    <li ref={item} class={`${styles.item} ${isLeaving ? styles.leaving : ""}`}>
      {to && !isDecided
        ? <PageLink class={name} to={to}>{content}</PageLink>
        : <div class={name} role={isDecided ? "status" : undefined}>{content}</div>}
    </li>
  );
}

/** Where the user decides about this. Nothing if the page cannot do that yet. */
export function sheetOf(project: ProjectId, { about }: Need): Route | undefined {
  switch (about?.type) {
    case "question":
      return { project, question: { work: about.work, id: about.id } };
    case "proposal":
      return { project, proposal: about.id };
    case "approach":
      return { project, approach: { work: about.id, version: about.version } };
    case "review":
      return { project, review: about.id };
    case "work":
      return { project, failure: about.id };
    default:
      return undefined;
  }
}
