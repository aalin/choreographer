import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./code-block.module.css";
import { CopyIcon, TickIcon } from "./icons";

/** How long the tick stays after a copy, and the message after a failed one. */
const TICK_TIME = 2000;
const PROBLEM_TIME = 4000;

/** A code block in a text in Markdown, with a button that copies all of it. */
export function CodeBlock({ text }: { text: string }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  // Ends the timer when the block goes away, so that it does not change a page that is gone.
  useEffect(() => () => clearTimeout(timer.current), []);

  async function copy() {
    clearTimeout(timer.current);
    // A shell would run a line break at the end at once, so the copied text leaves it out.
    const copied = text.replace(/\n$/, "");
    try {
      if (!navigator.clipboard) throw new Error("No clipboard");
      await navigator.clipboard.writeText(copied);
      setState("copied");
      timer.current = setTimeout(() => setState("idle"), TICK_TIME);
    } catch {
      setState("failed");
      timer.current = setTimeout(() => setState("idle"), PROBLEM_TIME);
    }
  }

  return (
    <div class={styles.block}>
      <div class={styles.box}>
        <pre class={styles.code} tabIndex={0}><code>{text}</code></pre>
        <button
          class={`${styles.copy} ${state === "copied" ? styles.copied : ""}`}
          type="button"
          aria-label={texts.code_blocks.copy_button.web}
          title={texts.code_blocks.copy_button.web}
          onClick={(event) => {
            // The option of a question is a label around the text: a tap here must not choose it.
            event.preventDefault();
            void copy();
          }}
        >
          {state === "copied" ? <TickIcon /> : <CopyIcon />}
        </button>
      </div>
      {/* The screen reader hears the result. The text of a failure is also shown. */}
      <p role="status" class={state === "copied" ? styles.hidden : styles.problem}>
        {state === "copied" ? texts.code_blocks.copied.web : state === "failed" ? texts.code_blocks.not_copied.web : ""}
      </p>
    </div>
  );
}
