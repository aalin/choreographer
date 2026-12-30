import type { RefObject } from "preact";
import * as keys from "./keys.module.css";
import { isTooLong, type Outbox } from "./outbox";
import { COLORS } from "./status";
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

/** The field for a message to the planner. Enter makes a new line, because phones have no other key for it. */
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
      <textarea
        ref={field}
        class={styles.field}
        rows={1}
        value={text}
        placeholder="Write to the planner"
        aria-label="Write to the planner"
        onInput={(event) => outbox.write(event.currentTarget.value)}
      />
      <button
        class={`${keys.go} ${styles.send}`}
        disabled={!isCurrent || isEmpty || isLong}
        // The field keeps the focus, and so the keyboard stays.
        onMouseDown={(event) => event.preventDefault()}
      >
        Send
      </button>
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
