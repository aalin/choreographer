import { useLayoutEffect, useRef } from "preact/hooks";
import * as styles from "./comment.module.css";
import * as headings from "./headings.module.css";
import { keyOf, nameOf, type Place, type Placed, sorted } from "./placed";
import { TextField } from "./text-field";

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
      <TextField {...{ field, value, isFixed, onChange }} rows={2} />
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
      <h2 class={headings.section}>{count === 1 ? "Your comment was" : `Your ${count} comments were`} not sent</h2>
      <p class="can-select">{text}</p>
    </section>
  );
}

/** Comments whose lines are not shown now, so that none of them is invisible. */
export function OtherComments({ title, about, where = "", comments, marked, onOpen }: {
  title: string;
  about: string;
  /** Follows the name of each place. */
  where?: string;
  comments: Placed[];
  /** The one that the user changes. */
  marked: string | undefined;
  onOpen: (place: Place) => void;
}) {
  if (comments.length === 0) return null;
  return (
    <section class={`${headings.part} ${styles.earlier}`}>
      <h2 class={headings.section}>{title}</h2>
      <p>{about}</p>
      {sorted(comments).map((comment) => (
        <button
          key={keyOf(comment)}
          class={styles.placed}
          type="button"
          data-marked={keyOf(comment) === marked ? "" : undefined}
          onClick={() => onOpen(comment)}
        >
          <span class={styles.place}>{nameOf(comment)}{where}</span>
          {comment.text}
        </button>
      ))}
    </section>
  );
}
