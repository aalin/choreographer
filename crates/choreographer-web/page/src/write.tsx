import type { RefObject } from "preact";
import { SendIcon } from "./icons";
import { isTooLong, type Outbox } from "./outbox";
import { COLORS } from "./status";
import { TextField } from "./text-field";
import * as looks from "./text-field.module.css";
import type { Project } from "./types";
import * as styles from "./write.module.css";

type Props = {
  project: Project;
  outbox: Outbox;
  field: RefObject<HTMLTextAreaElement | null>;
  /** Whether the page is connected and has the conversation. */
  isCurrent: boolean;
  onSend: () => void;
};

/** The field for a message to the planner. Enter makes a new line, because phones have no other key for it. Ctrl+Enter sends. */
export function Write({ project, outbox, field, isCurrent, onSend }: Props) {
  const { text } = outbox;
  const isEmpty = !text.trim();
  const isLong = isTooLong(project.id, text);
  const problem = isLong ? "This is too long to send at once. Send it in parts." : "";
  const why = isEmpty || isCurrent ? waitingFor(project) : "You can send it when the page is connected.";
  return (
    <form
      class={styles.write}
      onSubmit={(event) => {
        event.preventDefault();
        if (isCurrent && !isEmpty && !isLong) onSend();
      }}
    >
      <p class={COLORS.bad} role="alert">{problem}</p>
      <p class={COLORS.quiet} role="status">{why}</p>
      <TextField
        field={field}
        look={looks.planner}
        value={text}
        placeholder="Write to the planner"
        label="Write to the planner"
        onChange={(text) => outbox.write(text)}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.isComposing) return;
          event.preventDefault();
          event.currentTarget.form?.requestSubmit();
        }}
        button={
          <button
            class={`${styles.send} ${isEmpty ? styles.gone : ""}`}
            aria-label="Send"
            title="Send (Ctrl+Enter)"
            aria-keyshortcuts="Control+Enter Meta+Enter"
            disabled={!isCurrent || isEmpty || isLong}
            // The field keeps the focus, and so the keyboard stays.
            onMouseDown={(event) => event.preventDefault()}
          >
            <SendIcon />
          </button>
        }
      />
    </form>
  );
}

/** Why the planner does not answer now. The daemon keeps the messages for it. */
function waitingFor({ state, planning, problem }: Project): string {
  if (state === "paused") {
    const until = "The project is paused.";
    return planning
      ? `${until} The planner still ends its turn, and answers new messages when the project goes on.`
      : `${until} You can write, and the planner answers when the project goes on.`;
  }
  return problem && !planning ? `The planner cannot answer because of a problem: ${problem}` : "";
}
