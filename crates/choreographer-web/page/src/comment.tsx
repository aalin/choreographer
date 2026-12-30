import { useLayoutEffect, useRef } from "preact/hooks";
import * as styles from "./comment.module.css";
import { keyOf, nameOf, type Place, type Placed, sorted } from "./placed";

/** A comment that the user writes above the buttons of a sheet. */
export function CommentBox({ label, value, isFixed, onChange }: {
  label: string;
  value: string;
  isFixed: boolean;
  onChange: (value: string) => void;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => field.current!.focus(), []);
  return (
    <label class={styles.box}>
      {label}
      <textarea
        ref={field}
        rows={2}
        value={value}
        readOnly={isFixed}
        onInput={(event) => onChange(event.currentTarget.value)}
      />
    </label>
  );
}

/**
 * What was written for something that is over, because the user may need it elsewhere. It is above
 * the buttons, so that it does not move the text that the user reads.
 */
export function UnsentComment({ text, count = 1 }: { text: string; count?: number }) {
  if (!text.trim()) return null;
  return (
    <section class={styles.unsent}>
      <h2>{count === 1 ? "Your comment was" : `Your ${count} comments were`} not sent</h2>
      <p class="can-select">{text}</p>
    </section>
  );
}

/** Those on the version before. They stay there, because the same line can be somewhere else now. */
export function EarlierComments({ comments, marked, onOpen }: {
  comments: Placed[];
  /** The one that the user changes. */
  marked: string | undefined;
  onOpen: (place: Place) => void;
}) {
  if (comments.length === 0) return null;
  return (
    <section class={styles.earlier}>
      <h2>Comments on the version before</h2>
      <p>They are sent with the others.</p>
      {sorted(comments).map((comment) => (
        <button
          key={keyOf(comment)}
          class={styles.placed}
          type="button"
          data-marked={keyOf(comment) === marked ? "" : undefined}
          onClick={() => onOpen(comment)}
        >
          <span class={styles.place}>{nameOf(comment)} in the version before</span>
          {comment.text}
        </button>
      ))}
    </section>
  );
}
