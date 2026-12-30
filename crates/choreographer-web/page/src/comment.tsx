import { useLayoutEffect, useRef } from "preact/hooks";
import * as styles from "./comment.module.css";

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
export function UnsentComment({ text }: { text: string }) {
  if (!text.trim()) return null;
  return (
    <section class={styles.unsent}>
      <h2>Your comment was not sent</h2>
      <p class="can-select">{text}</p>
    </section>
  );
}
