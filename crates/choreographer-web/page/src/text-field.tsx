// The field for all longer texts. Behind the text is a copy of it that nobody sees, except for the
// background of its code. So the text, the cursor and the marks of the keyboard are those of the
// browser.

import type { ComponentChildren, RefObject, TargetedKeyboardEvent } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef } from "preact/hooks";
import { codeIn } from "./code";
import { EASE, isCalm } from "./motion";
import * as styles from "./text-field.module.css";

type Props = {
  value: string;
  onChange: (value: string) => void;
  field?: RefObject<HTMLTextAreaElement | null>;
  /** Not needed inside of a `label`. */
  label?: string;
  placeholder?: string;
  /** How many lines it has at least. */
  rows?: number;
  /** The text can be read and copied, but not changed. */
  isFixed?: boolean;
  /** Such as `styles.planner`, for another color. */
  look?: string;
  /** A round button in the lower right corner. The text leaves its place free. */
  button?: ComponentChildren;
  /** The same in the lower left corner. */
  start?: ComponentChildren;
  /** What is above the text, inside of the frame. */
  above?: ComponentChildren;
  onKeyDown?: (event: TargetedKeyboardEvent<HTMLTextAreaElement>) => void;
};

/** How long it takes to grow by a line. */
const GROWS = 80;

export function TextField({
  value, onChange, field, label, placeholder, rows = 1, isFixed = false, look = "", button, start, above, onKeyDown,
}: Props) {
  const own = useRef<HTMLTextAreaElement>(null);
  const text = field ?? own;
  const frame = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  /** Without the movement. */
  const height = useRef(0);
  const growing = useRef<Animation | undefined>(undefined);

  useLayoutEffect(() => {
    fit(text.current!, copy.current!);
    showCursor(text.current!, copy.current!);
    const element = frame.current!;
    const before = growing.current?.playState === "running" ? element.offsetHeight : height.current;
    growing.current?.cancel();
    height.current = element.offsetHeight;
    if (!before || before === height.current || isCalm()) return;
    const heights = [before, height.current].map((height) => ({ height: `${height}px` }));
    growing.current = element.animate(heights, { duration: GROWS, easing: EASE });
  }, [value]);

  // Another width or text size, or a keyboard that leaves less room.
  useEffect(() => {
    const watcher = new ResizeObserver(() => {
      // It reports once more when the field has just closed.
      if (!text.current || !copy.current || !frame.current) return;
      fit(text.current, copy.current);
      if (growing.current?.playState !== "running") height.current = frame.current.offsetHeight;
    });
    watcher.observe(frame.current!);
    return () => watcher.disconnect();
  }, []);

  const kind = `${isFixed ? styles.fixed : ""} ${button ? styles.withButton : ""} ${start ? styles.withStart : ""}`;
  return (
    <div ref={frame} class={`${styles.frame} ${kind} ${look}`}>
      {above}
      <div class={styles.scroll}>
        <div class={styles.paper}>
          <div ref={copy} class={styles.copy} style={{ "--rows": rows }} aria-hidden="true">
            <Copy text={value} />
          </div>
          <textarea
            ref={text}
            class={styles.text}
            rows={1}
            value={value}
            placeholder={placeholder}
            aria-label={label}
            readOnly={isFixed}
            onInput={(event) => onChange(event.currentTarget.value)}
            onKeyDown={onKeyDown}
          />
        </div>
      </div>
      {start}
      {button}
    </div>
  );
}

/**
 * The copy gives the field its height. If a browser breaks the lines of both in different places, the
 * field counts, and the backgrounds would be in wrong places.
 */
function fit(field: HTMLTextAreaElement, copy: HTMLElement) {
  copy.style.minHeight = "";
  copy.removeAttribute("data-differs");
  // Its real height, also if it is less than that of the copy.
  field.style.height = "0";
  const needed = field.scrollHeight;
  field.style.height = "";
  const lines = copy.firstElementChild as HTMLElement;
  const { paddingTop, paddingBottom } = getComputedStyle(copy);
  const given = lines.offsetHeight + parseFloat(paddingTop) + parseFloat(paddingBottom);
  if (Math.abs(needed - given) <= 2) return;
  copy.style.minHeight = `${needed}px`;
  copy.setAttribute("data-differs", "");
}

/** To go on writing at the end of the text. */
export function focusEnd(field: HTMLTextAreaElement) {
  // The place of the field can still be on its way to the screen, and must not jump there.
  field.focus({ preventScroll: true });
  field.setSelectionRange(field.value.length, field.value.length);
  const scroll = field.parentElement!.parentElement!;
  scroll.scrollTop = scroll.scrollHeight;
}

/** The browser does this before the field has grown, so it is not enough for several new lines. */
function showCursor(field: HTMLTextAreaElement, copy: HTMLElement) {
  const scroll = copy.parentElement!.parentElement!;
  if (document.activeElement !== field || scroll.scrollHeight <= scroll.clientHeight) return;
  let left = field.selectionEnd;
  if (left === field.value.length) {
    scroll.scrollTop = scroll.scrollHeight;
    return;
  }
  const texts = document.createTreeWalker(copy, NodeFilter.SHOW_TEXT);
  let node = texts.nextNode() as Text | null;
  for (; node && left >= node.length; node = texts.nextNode() as Text | null) left -= node.length;
  if (!node) return;
  const range = document.createRange();
  range.setStart(node, left);
  range.setEnd(node, left + 1);
  const letter = range.getBoundingClientRect();
  const room = scroll.getBoundingClientRect();
  if (letter.height === 0) return;
  // With a part of the next line.
  const more = letter.height / 2;
  if (letter.bottom + more > room.bottom) scroll.scrollTop += letter.bottom + more - room.bottom;
  else if (letter.top - more < room.top) scroll.scrollTop += letter.top - more - room.top;
}

function Copy({ text }: { text: string }) {
  const parts = useMemo(() => {
    const parts: ComponentChildren[] = [];
    let last = 0;
    for (const [start, end] of codeIn(text)) {
      parts.push(text.slice(last, start), <span class={styles.code}>{text.slice(start, end)}</span>);
      last = end;
    }
    return [...parts, text.slice(last)];
  }, [text]);
  // A last line that is empty has a height only with something in it.
  return <div>{parts}{(!text || text.endsWith("\n")) && "\u200b"}</div>;
}
