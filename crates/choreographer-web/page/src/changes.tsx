import type { VNode } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import * as styles from "./changes.module.css";
import type { ChangedFile, Line, LineKind } from "./types";

/** A file with more lines is closed at first. */
const SHORT = 80;
/** The first files are open until they have this many lines together. */
const ROOM = 240;
/** So many lines get their elements at once. */
const PART = 200;
/** How far below the screen the next lines are prepared. */
const AHEAD = "2500px";

/** The changed files. Give it another key for another version, so that it starts again. */
export function Files({ total, files }: { total: string; files: ChangedFile[] }) {
  const [open] = useState(() => openAtFirst(files));
  return (
    <section class={styles.files}>
      <h2 class={styles.total}>{total}</h2>
      {files.map((file, index) => (
        <File key={index} file={file} isOpenAtFirst={open[index] ?? false} />
      ))}
    </section>
  );
}

function openAtFirst(files: ChangedFile[]): boolean[] {
  let room = ROOM;
  return files.map(({ lines }) => {
    if (lines.length > SHORT) return false;
    // From here on, all are closed.
    if (lines.length > room) room = 0;
    if (room === 0) return false;
    room -= lines.length;
    return true;
  });
}

function File({ file, isOpenAtFirst }: { file: ChangedFile; isOpenAtFirst: boolean }) {
  const { name, added, removed, lines } = file;
  const [isOpen, setOpen] = useState(isOpenAtFirst);
  const place = useRef<HTMLElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  // Its name was above its lines on the screen. Without this, the screen would show other files.
  useLayoutEffect(() => {
    if (isOpen || !place.current || !button.current) return;
    const isAbove = place.current.dataset.wasAbove === "true";
    delete place.current.dataset.wasAbove;
    if (isAbove) place.current.scrollIntoView({ block: "start" });
  }, [isOpen]);
  const toggle = () => {
    const element = place.current!;
    const isAbove = element.getBoundingClientRect().top < button.current!.getBoundingClientRect().top - 1;
    element.dataset.wasAbove = `${isAbove}`;
    setOpen(!isOpen);
  };
  const start = name.lastIndexOf("/") + 1;
  const count = lines.filter((line) => line.number !== null).length;
  return (
    <section ref={place} class={styles.file}>
      <h3 class={styles.head}>
        <button ref={button} class={styles.button} type="button" aria-expanded={isOpen} onClick={toggle}>
          <span class={styles.name}>
            <span class={styles.directory}>{name.slice(0, start)}</span>{name.slice(start)}
            {!isOpen && count > 0 && (
              <span class={styles.count}>{count.toLocaleString("en")} {count === 1 ? "line" : "lines"}</span>
            )}
          </span>
          <span class={styles.counts}>
            {added > 0 && <span class={styles.plus}>+{added}</span>}
            {removed > 0 && <span class={styles.minus}>−{removed}</span>}
          </span>
        </button>
      </h3>
      {isOpen && <Lines lines={lines} />}
    </section>
  );
}

/** Draws the next part when the user comes near it. */
function Lines({ lines }: { lines: Line[] }) {
  const [count, setCount] = useState(1);
  const end = useRef<HTMLDivElement>(null);
  // The same elements each time, so that Preact does not compare thousands of them again.
  const parts = useRef<VNode[]>([]);
  while (parts.current.length < count) {
    const start = parts.current.length * PART;
    parts.current.push(<Part key={start} lines={lines.slice(start, start + PART)} />);
  }
  const isComplete = count * PART >= lines.length;
  useEffect(() => {
    if (isComplete) return;
    const watcher = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setCount(count + 1),
      { scrollMargin: AHEAD } as IntersectionObserverInit,
    );
    watcher.observe(end.current!);
    return () => watcher.disconnect();
  }, [count]);
  const [digits] = useState(() =>
    `${lines.reduce((most, line) => Math.max(most, line.number ?? 0), 0)}`.length);
  return (
    <div class={styles.lines} style={{ "--digits": Math.max(digits, 2) }}>
      {[...parts.current]}
      {!isComplete && <div ref={end} class={styles.end}>More lines follow...</div>}
    </div>
  );
}

const Part = ({ lines }: { lines: Line[] }) => <div class={styles.part}>{lines.map(drawLine)}</div>;

const LOOKS: Record<Exclude<LineKind, "hunk" | "note">, [string, string]> = {
  added: ["+", `${styles.line} ${styles.added}`],
  removed: ["−", `${styles.line} ${styles.removed}`],
  context: ["", styles.line],
};

/** More would leave no room for the code. */
const DEEPEST = 12;

// The lines never move, so their places are good keys.
function drawLine({ kind, number, text }: Line, key: number) {
  if (kind === "note") return <p key={key} class={`can-select ${styles.note}`}>{text}</p>;
  if (kind === "hunk") {
    // Such as `@@ -10,3 +10,4 @@ fn main() {`. The lines have their numbers.
    const [, from, around = ""] = /^@@ -(\d+)\S* \S+ @@ ?(.*)$/.exec(text) ?? [];
    if (Number(from) <= 1 && !around) return null;
    return <p key={key} class={styles.hunk}>⋯ {around}</p>;
  }
  const [sign, look] = LOOKS[kind];
  // A long line goes on below its own beginning.
  const space = /^[ \t]*/.exec(text)![0];
  const indent = Math.min(DEEPEST, space.length + space.split("\t").length - 1);
  return (
    <div key={key} class={look}>
      <span class={styles.at}>{number}</span>
      <span class={styles.sign}>{sign}</span>
      <span class={`can-select ${styles.code}`} style={indent > 0 ? { "--indent": indent } : undefined}>
        {text}
      </span>
    </div>
  );
}
