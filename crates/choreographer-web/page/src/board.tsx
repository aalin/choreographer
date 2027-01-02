// The board: all tasks as cards, in the columns of the TUI. The server says which card is where, and
// the texts are those of the plan. It only shows them.

import { useLayoutEffect, useMemo, useRef } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as bars from "./bar.module.css";
import * as styles from "./board.module.css";
import { useCovered } from "./covered";
import { Disc } from "./disc";
import { ElapsedTime } from "./elapsed";
import { Gliding } from "./gliding";
import { SIGNS } from "./icons";
import { useKeptScroll, useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import type { Heard } from "./live";
import { isCalm } from "./motion";
import { TaskNumbers } from "./number";
import { keyOf, milestoneOf, type Shown, shownOf } from "./shown";
import * as states from "./states.module.css";
import { COLORS, colorOf } from "./status";
import type { BoardCard, BoardColumn, Column, ProjectId } from "./types";
import { type ViewState, ViewPart } from "./views";

type BoardProps = {
  project: ProjectId;
  isStopped: boolean;
  heard: Heard;
  isCurrent: boolean;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
};

type Props = BoardProps & ViewState & { isReplaced: boolean };

export function BoardPage({ isOpen, hasKeys, isReplaced, project, isStopped, heard, isCurrent, isOld }: Props) {
  return (
    <ViewPart {...{ isOpen, hasKeys, isReplaced, project }} name={texts.buttons.board}>
      <Board {...{ project, isStopped, heard, isCurrent, isOld }} />
    </ViewPart>
  );
}

function Board({ project, isStopped, heard, isCurrent, isOld }: BoardProps) {
  const page = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const board = isStopped ? undefined : heard.board;
  const hasCards = !!board?.columns.some(({ cards }) => cards.length > 0);
  const shown = useMemo(() => shownOf(heard), [heard.sections, heard.overview]);
  const { list, inView, show, onScroll, release } = useColumns(project, hasCards ? board?.first : undefined);
  // The page itself never scrolls: only the height of the title with the row is needed.
  useCovered({ page, title: top });
  const text = isStopped
    ? texts.plan.stopped.web
    : board
      ? !hasCards && texts.plan.empty.web
      : isCurrent ? texts.board.reading.web : texts.board.not_connected.web;
  return (
    <div ref={page} class={styles.page} onKeyDown={release}>
      <div ref={top} class={`${bars.rowGround} ${styles.top}`}>
        {board && hasCards && <Row columns={board.columns} inView={inView} onShow={show} />}
      </div>
      <div class={`${styles.content} ${isOld ? states.old : ""}`}>
        {board && hasCards && (
          <Gliding changes={[board, heard.sections]}>
            <div
              ref={list}
              class={styles.columns}
              onScroll={onScroll}
              onScrollEnd={release}
              onTouchStart={release}
              onWheel={release}
              onPointerDown={release}
            >
              {board.columns.map((column) => (
                <ColumnOf key={column.column} project={project} column={column} shown={shown} />
              ))}
            </div>
          </Gliding>
        )}
      </div>
      {text && <p class={`${styles.empty} ${COLORS.quiet}`} role="status">{text}</p>}
    </div>
  );
}

/** Which column is in view. It begins with `first`, and then only the user changes it. */
function useColumns(project: ProjectId, first: Column | undefined) {
  const list = useRef<HTMLDivElement>(null);
  const [inView, setInView] = useKeptState<Column | undefined>(`board ${project}`, () => undefined, true);
  /** What it scrolls to by itself. What it passes on the way does not count. */
  const goal = useRef<Column | undefined>(undefined);
  const current = useRef(inView);
  current.current = inView;
  const elementOf = (column: Column) => list.current!.querySelector<HTMLElement>(`[data-column="${column}"]`)!;
  const wayTo = (element: HTMLElement) => element.offsetLeft - parseFloat(getComputedStyle(list.current!).paddingLeft);

  const put = (column: Column, behavior: ScrollBehavior) => {
    goal.current = column;
    list.current!.scrollTo({ left: wayTo(elementOf(column)), behavior });
  };
  const show = (column: Column) => {
    setInView(column);
    put(column, isCalm() ? "instant" : "smooth");
  };
  const onScroll = () => {
    if (goal.current) return;
    const { scrollLeft } = list.current!;
    const columns = [...list.current!.querySelectorAll<HTMLElement>("[data-column]")];
    const far = (element: HTMLElement) => Math.abs(wayTo(element) - scrollLeft);
    const nearest = columns.reduce((best, one) => (far(one) < far(best) ? one : best));
    setInView(nearest.dataset.column as Column);
  };
  const release = () => (goal.current = undefined);

  const isThere = first !== undefined;
  useLayoutEffect(() => {
    if (!isThere) return;
    const column = inView ?? first;
    setInView(column);
    put(column, "instant");
    // Such as when the phone is turned.
    let width = list.current!.clientWidth;
    const observer = new ResizeObserver(() => {
      if (!list.current || list.current.clientWidth === width) return;
      width = list.current.clientWidth;
      if (current.current) put(current.current, "instant");
    });
    observer.observe(list.current!);
    return () => observer.disconnect();
  }, [isThere]);
  return { list, inView, show, onScroll, release };
}

type RowProps = { columns: BoardColumn[]; inView: Column | undefined; onShow: (column: Column) => void };

/** All columns with the number of their cards, for a screen that shows only one of them. */
function Row({ columns, inView, onShow }: RowProps) {
  const row = useRef<HTMLUListElement>(null);
  const isFirst = useRef(true);
  useLayoutEffect(() => {
    const element = row.current!.querySelector<HTMLElement>("[aria-current]");
    if (!element) return;
    const left = element.offsetLeft - (row.current!.clientWidth - element.offsetWidth) / 2;
    row.current!.scrollTo({ left, behavior: isFirst.current || isCalm() ? "instant" : "smooth" });
    isFirst.current = false;
  }, [inView]);
  return (
    <nav class={styles.row} aria-label={texts.board.columns.web}>
      <ul ref={row}>
        {columns.map(({ column, name, cards }) => (
          <li key={column}>
            <button
              class={`${styles.stop} ${lookOf(column, cards)}`}
              type="button"
              aria-current={column === inView ? "true" : undefined}
              aria-label={`${name}, ${cards.length}`}
              onClick={() => onShow(column)}
            >
              <span class={styles.count}>{cards.length}</span>
              <span class={styles.name}>{name}</span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}

const QUIET = `${states.rest} ${styles.plain}`;
const LOOKS: Record<Column, string> = {
  on_hold: QUIET,
  next: QUIET,
  working: states.working,
  needs_you: states.you,
  done: states.good,
};

/** An empty column has nothing to say. */
const lookOf = (column: Column, cards: BoardCard[]) => (cards.length > 0 ? LOOKS[column] : QUIET);

/** So many finished tasks are there at first. */
const NEWEST = 20;

type ColumnProps = { project: ProjectId; column: BoardColumn; shown: Map<string, Shown> };

function ColumnOf({ project, column: { column, name, nothing, cards }, shown }: ColumnProps) {
  const [isAll, setAll] = useKeptState(`board ${project} ${column} all`, () => false, true);
  const list = useRef<HTMLDivElement>(null);
  useKeptScroll(list, `board ${project} ${column}`, () => true, true);
  const isCut = column === "done" && !isAll && cards.length > NEWEST;
  return (
    <section class={styles.column} data-column={column} aria-label={name}>
      <h2 class={`${styles.heading} ${lookOf(column, cards)}`}>{name} <span class={styles.number}>{cards.length}</span></h2>
      <div ref={list} class={styles.scroller} data-list>
        {cards.length === 0 && <p class={COLORS.quiet}>{nothing}</p>}
        <ul class={`${styles.cards} ${column === "done" ? styles.small : ""}`}>
          {(isCut ? cards.slice(0, NEWEST) : cards).map((card) => {
            const key = keyOf(card.task, card.work);
            // The texts of a new task can arrive a moment before or after its card.
            const one = shown.get(key);
            return one && (
              <li key={key} data-card={key}>
                <Card {...{ project, column, card }} {...one} />
              </li>
            );
          })}
        </ul>
        {isCut && <button class={keys.key} type="button" onClick={() => setAll(true)}>Show all {cards.length}</button>}
      </div>
    </section>
  );
}

type CardProps = Shown & { project: ProjectId; column: Column; card: BoardCard };

function Card({ project, column, card, item, section, icon, state, after, time }: CardProps) {
  const { task, place } = card;
  const isDone = column === "done";
  const title = (
    <span class={styles.title}>
      {place && <><span class={styles.place}>{place}</span> </>}
      <TaskNumbers tasks={task === null ? [] : [task]} />
      {item.title}
    </span>
  );
  const about = aboutOf(card, section);
  const content = (
    <>
      <Disc icon={item.icon} isSmall={isDone} />
      {isDone ? <span class={styles.ended}>{title}<ElapsedTime time={time} /></span> : (
        <span class={styles.text}>
          {title}
          {about && <span class={styles.about}>{about}</span>}
          <span class={`${styles.says} ${column === "working" ? styles.line : ""} ${colorOf(icon)}`}>
            <span class={styles.state}>{state}</span>
            <ElapsedTime time={time} after={after} />
          </span>
        </span>
      )}
    </>
  );
  // Other work has no details.
  if (task === null) return <div class={styles.card}>{content}</div>;
  const [look] = SIGNS[item.icon];
  const line = look === "you" ? styles.you : look === "bad" ? styles.bad : "";
  return (
    <PageLink class={`${styles.card} ${styles.link} ${line}`} to={{ project, view: "board", task }}>{content}</PageLink>
  );
}

/** The group of a task, and its milestone. */
function aboutOf({ task, with: others }: BoardCard, section: Shown["section"]): string {
  if (task === null) return texts.board.not_in_plan;
  const group = others.length > 0 && `with ${others.join(", ")}`;
  return [group, milestoneOf(section)].filter(Boolean).join(", ");
}
