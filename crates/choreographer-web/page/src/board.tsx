// The board: all tasks as cards, in the columns of the TUI. The server says which card is where, and
// the texts are those of the plan. It only shows them.

import { useLayoutEffect, useMemo, useRef } from "preact/hooks";
import { Above, useStaying } from "./above";
import * as styles from "./board.module.css";
import { useCovered } from "./covered";
import { Disc } from "./disc";
import { Gliding } from "./gliding";
import { useKeptScroll, useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import type { Heard } from "./live";
import { isCalm } from "./motion";
import { Notice } from "./notice";
import { TaskNumbers } from "./number";
import { goUpTo } from "./route";
import { keyOf, type Shown, shownOf } from "./shown";
import * as states from "./states.module.css";
import { COLORS, colorOf, type Status } from "./status";
import type { BoardCard, BoardColumn, Column, Project, ProjectId } from "./types";
import { ViewBar } from "./views";

type Props = {
  isOpen: boolean;
  isReplaced: boolean;
  project: Project;
  heard: Heard;
  isCurrent: boolean;
  status: Status;
};

export function BoardPage(props: Props) {
  const [isThere, onGone] = useStaying(props.isOpen);
  return isThere ? <Board {...props} onGone={onGone} /> : null;
}

function Board({ isOpen, isReplaced, project, heard, isCurrent, status, onGone }: Props & { onGone: () => void }) {
  const page = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLElement>(null);
  const isStopped = project.state === "stopped";
  const board = isStopped ? undefined : heard.board;
  const hasCards = !!board?.columns.some(({ cards }) => cards.length > 0);
  const shown = useMemo(() => shownOf(heard), [heard.sections, heard.overview]);
  const { list, inView, show, onScroll, release } = useColumns(project.id, hasCards ? board?.first : undefined);
  // The page itself never scrolls: only the height of the bar is needed.
  useCovered({ page, list: page, title: top });
  const text = isStopped
    ? "The project is stopped. Start it to see its tasks."
    : board
      ? !hasCards && "There are no tasks yet."
      : isCurrent ? "Reading the board..." : "The board is here as soon as the page is connected.";
  return (
    <Above {...{ isOpen, isReplaced, onGone }} name="Board" onLeave={() => isOpen && goUpTo({ project: project.id })}>
      <div ref={page} class={styles.page} tabIndex={-1} autofocus onKeyDown={release}>
        <header ref={top} class={styles.top}>
          <div class={styles.ways}>
            <ViewBar project={project.id} other="graph" onLeave={() => isOpen && goUpTo({ project: project.id })} />
          </div>
          <div class={styles.notice}><Notice status={status} /></div>
          {board && hasCards && <Row columns={board.columns} inView={inView} onShow={show} />}
        </header>
        <div class={`${styles.content} ${isCurrent ? "" : states.old}`}>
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
                  <ColumnOf key={column.column} project={project.id} column={column} shown={shown} />
                ))}
              </div>
            </Gliding>
          )}
        </div>
        {text && <p class={`${styles.empty} ${COLORS.quiet}`} role="status">{text}</p>}
      </div>
    </Above>
  );
}

/** Which column is in view. It begins with `first`, and then only the user changes it. */
function useColumns(project: ProjectId, first: Column | undefined) {
  const list = useRef<HTMLDivElement>(null);
  const [inView, setInView] = useKeptState<Column | undefined>(`board ${project}`, () => undefined);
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
    <nav class={styles.row} aria-label="Columns">
      <ul ref={row}>
        {columns.map(({ column, name, cards }) => (
          <li key={column}>
            <button
              class={`${styles.stop} ${LOOKS[column]}`}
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

const LOOKS: Record<Column, string> = {
  on_hold: states.rest,
  next: states.rest,
  working: states.working,
  needs_you: states.you,
  done: states.good,
};

/** So many finished tasks are there at first. */
const NEWEST = 20;

type ColumnProps = { project: ProjectId; column: BoardColumn; shown: Map<string, Shown> };

function ColumnOf({ project, column: { column, name, nothing, cards }, shown }: ColumnProps) {
  const [isAll, setAll] = useKeptState(`board ${project} ${column} all`, () => false);
  const list = useRef<HTMLDivElement>(null);
  useKeptScroll(list, `board ${project} ${column}`);
  const isCut = column === "done" && !isAll && cards.length > NEWEST;
  return (
    <section class={styles.column} data-column={column} aria-label={name}>
      <h2 class={`${styles.heading} ${LOOKS[column]}`}>{name} <span class={styles.number}>{cards.length}</span></h2>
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

function Card({ project, column, card, item, section, icon, state }: CardProps) {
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
      {isDone ? title : (
        <span class={styles.text}>
          {title}
          {about && <span class={styles.about}>{about}</span>}
          <span class={`${styles.state} ${column === "working" ? styles.line : ""} ${colorOf(icon)}`}>{state}</span>
        </span>
      )}
    </>
  );
  // Other work has no details.
  if (task === null) return <div class={styles.card}>{content}</div>;
  return <PageLink class={`${styles.card} ${styles.link}`} to={{ project, view: "board", task }}>{content}</PageLink>;
}

/** The group of a task, and its milestone. */
function aboutOf({ task, with: others }: BoardCard, { key, title }: Shown["section"]): string {
  if (task === null) return "Not in the plan";
  const group = others.length > 0 && `with ${others.join(", ")}`;
  return [group, key.startsWith("milestone ") && title].filter(Boolean).join(", ");
}
