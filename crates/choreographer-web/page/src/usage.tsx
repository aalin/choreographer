// The graphs of what the agents of a project used, below the limits. The server sends all numbers and
// texts at once, see `usage.rs`, so that every switch reacts without the network.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ask } from "./api";
import { columnAfter, type Label, labelsOf, nearest } from "./chart";
import { follow } from "./finger";
import * as headings from "./headings.module.css";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import { Problem } from "./notice";
import { TaskLinks, TaskNumbers } from "./number";
import { goTo, type Route } from "./route";
import { GraphsShape } from "./shapes";
import * as states from "./states.module.css";
import { nameOf, problemIn } from "./status";
import type { Measured, Project, ProjectId, Section, Spent, SpentColumn, SpentRow, TaskId, UsageKind } from "./types";
import * as styles from "./usage.module.css";
import * as views from "./views.module.css";

/** The last numbers of each project, for when the user comes back. */
const known = new Map<ProjectId, Spent>();

/** The newest numbers. The last ones stay until there are others. */
function useSpent({ id, usage, runs, planning }: Project, canRead: boolean) {
  const [spent, setSpent] = useState(() => known.get(id));
  /** Why they could not be read the last time. */
  const [problem, setProblem] = useState<string>();
  const newest = useRef(() => {});
  useEffect(() => {
    if (!canRead) return;
    let isReading = false;
    let isOld = false;
    let leave = () => {};
    const read = () => {
      // One after the other, because only the last answer counts.
      if (isReading) {
        isOld = true;
        return;
      }
      isReading = true;
      isOld = false;
      const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      leave = ask({ type: "read_usage", project: id, zone }, (answer) => {
        isReading = false;
        if (answer?.type === "usage") {
          known.set(id, answer.spent);
          setSpent(answer.spent);
          setProblem(undefined);
        } else {
          setProblem((answer && problemIn(answer)?.[1]) ?? texts.connection.no_answer.web);
        }
        if (isOld) read();
      });
    };
    const onVisible = () => document.visibilityState === "visible" && read();
    newest.current = read;
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      newest.current = () => {};
      document.removeEventListener("visibilitychange", onVisible);
      leave();
    };
  }, [id, canRead]);
  // One of these changes when a run has begun or ended.
  useEffect(() => newest.current(), [id, canRead, JSON.stringify(usage), runs, planning]);
  return [spent, problem, () => newest.current()] as const;
}

type Period = "today" | "week" | "all";

const PERIODS: [Period, string][] = [["today", texts.usage.today_tab], ["week", texts.usage.week_tab], ["all", texts.usage.all_tab]];

type Choices = {
  period: Period;
  inDollars: boolean;
  isMilestones: boolean;
  /** The name of the chosen column, because new numbers can move it. */
  column?: string;
};

type Props = {
  project: Project;
  /** What is below the sheet. */
  place: Route;
  isCurrent: boolean;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
  sections: Section[] | undefined;
};

export function Graphs({ project, place, isCurrent, isOld, sections }: Props) {
  const [spent, problem, readAgain] = useSpent(project, isCurrent);
  const [choices, setChoices] = useKeptState<Choices>(
    `usage ${project.id}`,
    () => ({ period: "week", inDollars: false, isMilestones: false }),
    true,
  );
  const choose = (some: Partial<Choices>) => setChoices((last) => ({ ...last, ...some }));
  const { period, inDollars, isMilestones, column } = choices;
  const shown = spent?.[period];
  const measured = inDollars ? shown?.dollars : shown?.tokens;
  return (
    <section class={styles.graphs}>
      <h2 class={headings.title}>Used in {nameOf(project)}</h2>
      {problem && isCurrent && (
        <div class={styles.problem}>
          <Problem role="alert">
            {spent ? texts.usage.older_numbers.web : texts.usage.not_read.web}{" "}
            {problem}
          </Problem>
          <button class={keys.key} type="button" onClick={readAgain}>{texts.buttons.try_again}</button>
        </div>
      )}
      {spent?.is_empty
        ? <p>{texts.usage.empty}</p>
        : (spent || !problem) && (
          <>
            <div class={styles.switches}>
              <Switch
                label={texts.usage.period.web}
                options={PERIODS}
                chosen={period}
                onChoose={(period) => choose({ period, column: undefined })}
              />
              <Switch
                label={texts.usage.unit.web}
                options={[[false, texts.usage.tokens_button], [true, texts.usage.dollars_button]]}
                chosen={inDollars}
                onChoose={(inDollars) => choose({ inDollars })}
              />
            </div>
            {!spent || !shown || !measured
              ? <GraphsShape />
              : !shown.runs
                ? <p class={styles.none}>{texts.usage.empty_period}</p>
                : (
                  <div class={isOld ? states.old : ""}>
                    <Sum measured={measured} runs={shown.runs} />
                    <p class={styles.about}>
                      {inDollars
                        ? spent.prices
                        : texts.usage.about_graphs.web}
                    </p>
                    <Chart
                      measured={measured}
                      isHours={period === "today"}
                      chosen={column}
                      onChoose={(column) => choose({ column })}
                    />
                    {measured.notes.map((note) => <p key={note} class={styles.note}>{note}</p>)}
                    <Kinds measured={measured} />
                    <div class={`${headings.part} ${headings.row} ${styles.most}`}>
                      <h3 class={headings.section}>{texts.usage.most.web}</h3>
                      <Switch
                        label={texts.usage.rows.web}
                        options={[[false, texts.usage.tasks_tab], [true, texts.usage.milestones_tab]]}
                        chosen={isMilestones}
                        onChoose={(isMilestones) => choose({ isMilestones })}
                      />
                    </div>
                    <List
                      rows={isMilestones ? measured.milestones : measured.tasks}
                      place={place}
                      sections={sections}
                    />
                  </div>
                )}
          </>
        )}
    </section>
  );
}

type SwitchProps<Value> = {
  label: string;
  options: [Value, string][];
  chosen: Value;
  onChoose: (value: Value) => void;
};

/** Looks like the one between the views of the plan. */
function Switch<Value>({ label, options, chosen, onChoose }: SwitchProps<Value>) {
  return (
    <div class={views.switch} role="group" aria-label={label}>
      {options.map(([value, name]) => (
        <button
          key={name}
          class={`${views.link} ${styles.option}`}
          type="button"
          aria-pressed={value === chosen}
          onClick={() => onChoose(value)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

/** The colors of the parts of bars and columns, from the bottom or the left. */
const TOKENS = [styles.newContext, styles.output];
const DOLLARS = [styles.cost];
const colorsOf = (parts: number[]) => (parts.length === 1 ? DOLLARS : TOKENS);

const KINDS: Record<UsageKind, string | undefined> = {
  work: styles.work,
  conflicts: styles.conflicts,
  failed_checks: styles.checks,
  requested_changes: styles.changes,
  planning: styles.planning,
  architect: styles.architect,
  reviews: styles.review,
  other: styles.other,
};

/** Those with a mark are in the graphs. */
function Sum({ measured: { amounts, columns }, runs }: { measured: Measured; runs: string }) {
  const colors = colorsOf(columns[0]?.parts ?? []);
  const [count, ...what] = runs.split(" ");
  return (
    <ul class={styles.sum}>
      {amounts.map(({ amount, name }, index) => (
        <li key={name}>
          <b>{amount}</b>
          <span>{colors[index] && <i class={`${styles.mark} ${colors[index]}`} />}{name}</span>
        </li>
      ))}
      <li key="runs"><b>{count}</b><span>{what.join(" ")}</span></li>
    </ul>
  );
}

const percent = (size: number, all: number) => `${all > 0 ? (size / all) * 100 : 0}%`;

type ChartProps = {
  measured: Measured;
  isHours: boolean;
  chosen: string | undefined;
  onChoose: (name: string | undefined) => void;
};

function Chart({ measured: { columns, top, marks }, isHours, chosen, onChoose }: ChartProps) {
  const plot = useRef<HTMLDivElement>(null);
  const found = columns.findIndex(({ name }) => name === chosen);
  const index = found < 0 ? undefined : found;
  const column = columns[found];

  const choose = (index: number) => onChoose(columns[index]?.name);
  const columnAt = (x: number) => {
    const { left, width } = plot.current!.getBoundingClientRect();
    return nearest(x - left, width, columns.length);
  };
  // The finger calls the newest.
  const newest = useRef({ choose, columnAt });
  newest.current = { choose, columnAt };
  /** A mouse also clicks when it has pulled something. */
  const hasSlid = useRef(false);
  useLayoutEffect(() => {
    let from = 0;
    const slide = (way: number) => newest.current.choose(newest.current.columnAt(from + way));
    const over = () => void setTimeout(() => (hasSlid.current = false));
    return follow(plot.current!, {
      axis: "x",
      isOurs: (_, way, __, { clientX }) => {
        from = clientX + way;
        return true;
      },
      onBegin: () => {
        hasSlid.current = true;
        // As after a tap, so that the arrow keys go on from here.
        plot.current!.focus({ preventScroll: true });
      },
      onMove: slide,
      onEnd: over,
      onCancel: over,
    });
  }, []);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const next = columnAfter(event.key, index, columns.length);
    if (next === undefined) return;
    event.preventDefault();
    choose(next);
  };
  const [first, last] = [columns[0], columns.at(-1)];
  return (
    <section class={headings.part}>
      <h3 class={headings.section}>{texts.usage.over_time}</h3>
      <div class={styles.chart}>
        <div class={styles.axis} aria-hidden="true">{marks.map((mark, at) => <span key={at}>{mark}</span>)}</div>
        <div
          ref={plot}
          class={styles.plot}
          role="slider"
          tabIndex={0}
          aria-label={`Over time, ${columns.length} columns from ${first?.name} to ${last?.name}`}
          aria-valuemin={0}
          aria-valuemax={columns.length}
          aria-valuenow={found + 1}
          aria-valuetext={column ? `${column.name}: ${column.numbers}` : texts.usage.no_column.web}
          onKeyDown={onKeyDown}
          onClick={({ clientX }) => {
            if (hasSlid.current) return;
            const next = columnAt(clientX);
            // A second tap takes the choice back.
            onChoose(next === index ? undefined : columns[next]?.name);
          }}
        >
          {columns.map((one, at) => <Column key={at} column={one} top={top} isChosen={at === index} />)}
        </div>
        <Labels columns={columns} isHours={isHours} chosen={index} />
      </div>
      <p class={styles.exact}>
        {column ? <><b>{column.name}</b><br />{column.numbers.replaceAll("≥ ", "≥\u00a0")}</> : texts.usage.choose_column.web}
      </p>
    </section>
  );
}

function Column({ column: { parts, is_unknown }, top, isChosen }: { column: SpentColumn; top: number; isChosen: boolean }) {
  const colors = colorsOf(parts);
  return (
    <div class={`${styles.column} ${isChosen ? styles.chosen : ""}`}>
      {is_unknown && <span class={styles.unknown}>?</span>}
      {parts.map((size, at) => (
        <div key={at} class={`${colors[at]} ${size > 0 ? styles.some : ""}`} style={{ height: percent(size, top) }} />
      ))}
    </div>
  );
}

/** A few names below the columns, as many as have room. */
function Labels({ columns, isHours, chosen }: { columns: SpentColumn[]; isHours: boolean; chosen: number | undefined }) {
  const line = useRef<HTMLDivElement>(null);
  const [labels, setLabels] = useState<Label[]>([]);
  const names = columns.map(({ label }) => label);
  useLayoutEffect(() => {
    const element = line.current!;
    const measure = () => {
      const pen = document.createElement("canvas").getContext("2d")!;
      pen.font = getComputedStyle(element).font;
      const widths = names.map((name) => Math.ceil(pen.measureText(name).width));
      setLabels(labelsOf(widths, element.clientWidth, isHours));
    };
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    measure();
    return () => watcher.disconnect();
  }, [names.join()]);
  return (
    <div ref={line} class={styles.labels} aria-hidden="true">
      {labels.map(({ index, left }) => (
        <span key={index} class={index === chosen ? styles.current : ""} style={{ left: `${left}px` }}>
          {names[index]}
        </span>
      ))}
    </div>
  );
}

function Kinds({ measured: { kinds } }: { measured: Measured }) {
  const all = kinds.reduce((sum, { size }) => sum + size, 0);
  return (
    <section class={headings.part}>
      <h3 class={headings.section}>{texts.usage.by_kind}</h3>
      <div class={styles.whole} aria-hidden="true">
        {kinds.map(({ kind, name, size }) => (
          <div key={name} class={`${KINDS[kind]} ${size > 0 ? styles.some : ""}`} style={{ width: percent(size, all) }} />
        ))}
      </div>
      <ul class={styles.kinds}>
        {kinds.map(({ kind, name, share }) => (
          <li key={name}><i class={`${styles.mark} ${KINDS[kind]}`} />{name} <b>{share}</b></li>
        ))}
      </ul>
    </section>
  );
}

function List({ rows, place, sections }: { rows: SpentRow[]; place: Route; sections: Section[] | undefined }) {
  const there = new Set(sections?.flatMap(({ open, finished }) => [...open, ...finished]).map(({ task }) => task));
  const largest = Math.max(...rows.map(({ parts }) => sizeOf(parts)));
  return (
    <ul class={styles.rows}>
      {rows.map((row) => (
        <li key={row.tasks.join() || row.title}>
          <Row {...{ row, place, largest }} canShow={(task) => there.has(task)} />
        </li>
      ))}
    </ul>
  );
}

const sizeOf = (parts: number[] | null) => (parts ?? []).reduce((sum, size) => sum + size, 0);

type RowProps = {
  row: SpentRow;
  place: Route;
  largest: number;
  /** Whether the task is in the plan. */
  canShow: (task: TaskId) => boolean;
};

function Row({ row: { tasks, title, count, amount, parts }, place, largest, canShow }: RowProps) {
  const [task] = tasks;
  const to = tasks.length === 1 && task !== undefined && canShow(task) ? { ...place, task } : undefined;
  const text = (numbers: ComponentChildren) => (
    <>
      <span class={styles.title}>{numbers}{title}{count && <span class={styles.count}> {count}</span>}</span>
      <b class={styles.amount}>{amount}</b>
      <span class={styles.go} aria-hidden="true">{to && "›"}</span>
      {parts && (
        <span class={styles.bar} aria-hidden="true">
          {parts.map((size, at) => (
            <i
              key={at}
              class={`${colorsOf(parts)[at]} ${size > 0 ? styles.some : ""}`}
              style={{ width: percent(size, largest) }}
            />
          ))}
        </span>
      )}
    </>
  );
  if (to) return <PageLink class={styles.row} to={to}>{text(<TaskNumbers tasks={tasks} />)}</PageLink>;
  const show = (task: TaskId) => goTo({ ...place, task });
  return (
    <div class={styles.row}>
      {text(
        tasks.length > 1
          ? <><TaskLinks tasks={tasks} canShow={canShow} onShow={show} />{" "}</>
          : <TaskNumbers tasks={tasks} />,
      )}
    </div>
  );
}
