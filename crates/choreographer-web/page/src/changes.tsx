import { Component } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./changes.module.css";
import * as comments from "./comment.module.css";
import * as headings from "./headings.module.css";
import { CommentIcon } from "./icons";
import { useKeptState } from "./kept";
import { OpenFileButton } from "./path-link";
import { count as countOf, isSame, type Place, type Placed, prefixOf } from "./placed";
import type { ChangedFile, Line, LineKind } from "./types";

/** A file with more lines is closed at first. */
const SHORT = 80;
/** The first files are open until they have this many lines together. */
const ROOM = 240;
/** So many lines get their elements at once. */
export const PART = 200;
/** How far below the screen the next lines are prepared. */
const AHEAD = "2500px";

type Props = {
  commit: string;
  /** These are only the new changes since the last review. */
  isNew: boolean;
  total: string;
  files: ChangedFile[];
  /** With their places in these changes. */
  comments: Placed[];
  /** What the user writes about now, as its key. */
  marked: string | undefined;
  onComment: (place: Place) => void;
};

/** A longer press selects code, also if the browser takes it for a click at its end. */
const LONG = 450;

/** The changed files. Give it another key for another version, so that it starts again. */
export function Files({ commit, isNew, total, files, comments, marked, onComment }: Props) {
  const [open] = useState(() => openAtFirst(files));
  const comment = (target: EventTarget | null) => {
    const element = target instanceof Element ? target.closest<HTMLElement>("[data-at]") : null;
    const file = Number(element?.closest<HTMLElement>("[data-file]")?.dataset.file);
    const about = files[file];
    if (!element || !about) return;
    const at = element.dataset.at!;
    const line = at === "file" ? null : Number(at);
    const { number = null, kind } = (line === null ? undefined : about.lines[line]) ?? {};
    onComment({ commit, isNew, file, line, name: about.name, number, isRemoved: kind === "removed" });
  };
  const presses = usePresses(comment);
  return (
    <section class={`${headings.part} ${styles.files}`} {...presses}>
      <h2 class={`${headings.section} ${styles.total}`}>{total}</h2>
      {files.map((file, index) => (
        <File
          key={index}
          file={file}
          index={index}
          isOpenAtFirst={open[index] ?? false}
          comments={comments.filter((one) => one.file === index)}
          prefix={prefixOf({ commit, isNew, file: index })}
          marked={marked}
        />
      ))}
    </section>
  );
}

/**
 * Listens for taps and keys that choose a line, but not for those that select its text. One listener
 * for all lines, because there can be thousands. Each file needs `data-file`.
 */
export function usePresses(choose: (target: EventTarget | null) => void) {
  // The tap that ends a selection has already ended it when the click arrives.
  const press = useRef({ time: Infinity, hadSelection: false });
  return {
    onPointerDown: (event: PointerEvent) => {
      press.current = { time: event.timeStamp, hadSelection: isSelecting() };
    },
    onClick: (event: MouseEvent) => {
      const { time, hadSelection } = press.current;
      // The keyboard and screen readers click without a pointer.
      press.current = { time: Infinity, hadSelection: false };
      if (hadSelection || isSelecting() || event.timeStamp - time > LONG) return;
      choose(event.target);
    },
    onKeyDown: (event: KeyboardEvent) => {
      const { key, target } = event;
      if (!(target instanceof HTMLElement) || target.getAttribute("role") !== "button") return;
      if (key === "Enter" || key === " ") choose(target);
      else if (key === "ArrowDown" || key === "ArrowUp") nextLine(target, key === "ArrowDown")?.focus();
      else return;
      event.preventDefault();
    },
    onFocusIn: (event: FocusEvent) => keepTabStop(event.target),
  };
}

const isSelecting = () => getSelection()?.isCollapsed === false;

const LINE = '[role="button"]';

/** The next line with code, also in the next part. */
function nextLine(line: HTMLElement, isDown: boolean): HTMLElement | undefined {
  const step = (from: Element) => (isDown ? from.nextElementSibling : from.previousElementSibling);
  for (let one = step(line); one; one = step(one)) if (one.matches(LINE)) return one as HTMLElement;
  const part = step(line.parentElement!);
  const lines = part?.querySelectorAll<HTMLElement>(`:scope > ${LINE}`) ?? [];
  return [...lines].at(isDown ? 0 : -1);
}

/**
 * Of all lines of a file, the tab key only stops at the one that had the focus last, and the arrow
 * keys go to the others. Preact never touches this attribute again, because its own value stays.
 */
function keepTabStop(target: EventTarget | null) {
  if (!(target instanceof HTMLElement) || !target.matches(LINE)) return;
  const last = target.closest("[data-file]")!.querySelector(`${LINE}[tabindex="0"]`);
  last?.setAttribute("tabindex", "-1");
  target.setAttribute("tabindex", "0");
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

type FileProps = {
  file: ChangedFile;
  index: number;
  isOpenAtFirst: boolean;
  /** Only those on this file. */
  comments: Placed[];
  /** What the keys of its comments begin with. */
  prefix: string;
  marked: string | undefined;
};

function File({ file, index, isOpenAtFirst, comments, prefix, marked }: FileProps) {
  const { name, added, removed, lines } = file;
  const [isOpen, setOpen] = useKeptState(`file ${prefix}`, () => isOpenAtFirst);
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
  const about = [
    count > 0 && `${count.toLocaleString("en")} ${count === 1 ? "line" : "lines"}`,
    comments.length > 0 && <b class={styles.commented}>{countOf(comments.length)}</b>,
  ].filter(Boolean);
  const own = comments.find((one) => one.line === null);
  // Nothing if it is in another file.
  const at = marked?.startsWith(prefix) ? marked.slice(prefix.length) : undefined;
  return (
    <section ref={place} class={styles.file} data-file={index}>
      <div class={styles.head} data-marked={isOpen && at === "null" ? "" : undefined}>
        <h3><button ref={button} class={styles.button} type="button" aria-expanded={isOpen} onClick={toggle}>
          <span class={styles.name}>
            <span class={styles.directory}>{name.slice(0, start)}</span>{name.slice(start)}
            {!isOpen && about.length > 0 && (
              <span class={styles.count}>{about[0]}{about.length > 1 && <>, {about[1]}</>}</span>
            )}
          </span>
          <Counts added={added} removed={removed} />
        </button></h3>
        <OpenFileButton path={name} />
        {isOpen && (
          <button class={styles.comment} type="button" data-at="file" aria-label={`Comment on ${name}`}>
            <CommentIcon />
          </button>
        )}
      </div>
      {isOpen && own && <Card comment={own} />}
      {isOpen && <Lines lines={lines} comments={comments} marked={at === undefined ? NaN : Number(at)} />}
    </section>
  );
}

const Counts = ({ added, removed }: { added: number; removed: number }) => (
  <span class={styles.counts}>
    {added > 0 && <span class={styles.plus}>+{added}</span>}
    {removed > 0 && <span class={styles.minus}>−{removed}</span>}
  </span>
);

/** Files that are always open, and that nobody comments on. Give it another key for others. */
export function FilesToRead({ files }: { files: ChangedFile[] }) {
  return (
    <div class={styles.files}>
      {files.map(({ name, added, removed, lines }, index) => {
        const start = name.lastIndexOf("/") + 1;
        return (
          <section key={index} class={styles.file}>
            <h3 class={`can-select ${styles.fixed}`}>
              <span class={styles.name}><span class={styles.directory}>{name.slice(0, start)}</span>{name.slice(start)}</span>
              <Counts added={added} removed={removed} />
            </h3>
            <Lines lines={lines} comments={[]} marked={NaN} isToRead />
          </section>
        );
      })}
    </div>
  );
}

/** A comment below what it is about. A tap opens it again. */
const Card = ({ comment }: { comment: Placed }) => (
  <button class={`${comments.placed} ${styles.card}`} type="button" data-at={comment.line ?? "file"}>
    <span class={styles.whose}>{texts.review.your_comment.web}{" "}</span>{comment.text}
  </button>
);

/**
 * Of so many lines, how many parts to draw: the next one when the user comes near it. As long as
 * some are missing, the element for `end` has to be below the last part. At first, there are `least`.
 */
export function useParts(total: number, least = 1) {
  const [count, setCount] = useState(least);
  const end = useRef<HTMLDivElement>(null);
  const isComplete = count * PART >= total;
  useEffect(() => {
    if (isComplete) return;
    const watcher = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setCount(count + 1),
      { scrollMargin: AHEAD } as IntersectionObserverInit,
    );
    watcher.observe(end.current!);
    return () => watcher.disconnect();
  }, [count, isComplete]);
  const starts = Array.from({ length: Math.min(count, Math.ceil(total / PART)) }, (_, index) => index * PART);
  return { starts, end, isComplete };
}

type LinesProps = {
  lines: Line[];
  comments: Placed[];
  marked: number;
  /** A tap does nothing. */
  isToRead?: boolean;
};

function Lines({ lines, comments, marked, isToRead }: LinesProps) {
  const { starts, end, isComplete } = useParts(lines.length);
  const [digits] = useState(() =>
    `${lines.reduce((most, line) => Math.max(most, line.number ?? 0), 0)}`.length);
  // The tab key stops here until another line had the focus.
  const [first] = useState(() => lines.findIndex((line) => line.number !== null));
  const parts = starts.map((start) => {
    const isHere = (line: number | null) => line !== null && line >= start && line < start + PART;
    return (
      <Part
        key={start}
        lines={lines}
        start={start}
        first={first}
        comments={comments.filter(({ line }) => isHere(line))}
        marked={isHere(marked) ? marked : undefined}
        isToRead={isToRead}
      />
    );
  });
  return (
    <div class={styles.lines} style={{ "--digits": Math.max(digits, 2) }}>
      {parts}
      {!isComplete && <div ref={end} class={styles.end}>{texts.files.more_lines.web}</div>}
    </div>
  );
}

type PartProps = {
  lines: Line[];
  start: number;
  first: number;
  /** Only those on lines of this part. */
  comments: Placed[];
  marked: number | undefined;
  isToRead: boolean | undefined;
};

/** Its lines never change, so Preact only has to compare them when a comment does. */
class Part extends Component<PartProps> {
  shouldComponentUpdate({ comments, marked }: PartProps): boolean {
    return marked !== this.props.marked || !isSame(comments, this.props.comments);
  }

  render({ lines, start, first, comments, marked, isToRead }: PartProps) {
    return (
      <div class={styles.part}>
        {lines.slice(start, start + PART).flatMap((line, index) => {
          const at = start + index;
          const drawn = drawLine(line, at, isToRead ? undefined : { isFirst: at === first, isMarked: at === marked });
          const comment = comments.find((one) => one.line === at);
          return comment ? [drawn, <Card key={`comment ${at}`} comment={comment} />] : [drawn];
        })}
      </div>
    );
  }
}

const LOOKS: Record<Exclude<LineKind, "hunk" | "note">, [string, string]> = {
  added: ["+", `${styles.line} ${styles.added}`],
  removed: ["−", `${styles.line} ${styles.removed}`],
  context: ["", styles.line],
};

/** More would leave no room for the code. */
const DEEPEST = 12;

/** The classes by the numbers of the server, see `looks` in `review.rs`. */
const GROUPS = [undefined, styles.keyword, styles.literal, styles.remark, styles.type, styles.called];
/** Added to the number of a word that changed. */
const CHANGED = 10;

const classOf = (look: number) =>
  look < CHANGED ? GROUPS[look] : [styles.changed, GROUPS[look - CHANGED]].filter(Boolean).join(" ");

/** The text in its colors. What has none gets no element, because there can be thousands of lines. */
export function drawCode(text: string, looks: number[]) {
  const pieces = [];
  let start = 0;
  for (let index = 0; index < looks.length; index += 2) {
    const end = start + looks[index]!;
    const piece = text.slice(start, end);
    const look = classOf(looks[index + 1]!);
    pieces.push(look ? <span class={look}>{piece}</span> : piece);
    start = end;
  }
  // Whatever the numbers say, all of the text is there.
  pieces.push(text.slice(start));
  return pieces;
}

/** A long line goes on below its own beginning. This is the style for that. */
export function indentOf(text: string) {
  const space = /^[ \t]*/.exec(text)![0];
  const indent = Math.min(DEEPEST, space.length + space.split("\t").length - 1);
  return indent > 0 ? { "--indent": indent } : undefined;
}

// The lines never move, so their places are good keys. Without `button`, a tap does nothing.
function drawLine(
  { kind, number, text, looks }: Line,
  key: number,
  button: { isFirst: boolean; isMarked: boolean } | undefined,
) {
  if (kind === "note") return <p key={key} class={`can-select ${styles.note}`}>{text}</p>;
  if (kind === "hunk") {
    // Such as `@@ -10,3 +10,4 @@ fn main() {`. The lines have their numbers.
    const [, from, around = ""] = /^@@ -(\d+)\S* \S+ @@ ?(.*)$/.exec(text) ?? [];
    if (Number(from) <= 1 && !around) return null;
    return <p key={key} class={styles.hunk}>⋯ {around}</p>;
  }
  const [sign, look] = LOOKS[kind];
  const content = (
    <>
      <span class={styles.at}>{number}</span>
      <span class={styles.sign}>{sign}</span>
      <span class={`can-select ${styles.code}`} style={indentOf(text)}>
        {looks ? drawCode(text, looks) : text}
      </span>
    </>
  );
  if (!button) return <div key={key} class={`${look} ${styles.toRead}`}>{content}</div>;
  const { isFirst, isMarked } = button;
  return (
    <div
      key={key}
      class={look}
      role="button"
      tabIndex={isFirst ? 0 : -1}
      data-at={key}
      data-marked={isMarked ? "" : undefined}
    >
      {content}
    </div>
  );
}
