import type { RefObject } from "preact";
import { AttachButton, Previews, useGiven } from "./attach";
import { SendIcon } from "./icons";
import { isTooLong, type Outbox } from "./outbox";
import { goTo } from "./route";
import { COLORS } from "./status";
import { TextField } from "./text-field";
import * as looks from "./text-field.module.css";
import type { Project } from "./types";
import * as styles from "./write.module.css";

type Props = {
  project: Project;
  outbox: Outbox;
  field: RefObject<HTMLTextAreaElement | null>;
  /** Images can be dropped anywhere on it. */
  page: RefObject<HTMLElement | null>;
  /** Whether the page is connected and has the conversation. */
  isCurrent: boolean;
  onSend: () => void;
};

/** The field for a message to the planner. Enter makes a new line, because phones have no other key for it. Ctrl+Enter sends. */
export function Write({ project, outbox, field, page, isCurrent, onSend }: Props) {
  const { text, images, isReady } = outbox;
  const isEmpty = !text.trim() && images.length === 0;
  const isLong = isTooLong(project.id, text);
  const problem = isLong ? "This is too long to send at once. Send it in parts." : outbox.problem;
  const canSend = isCurrent && !isEmpty && !isLong && isReady;
  const add = (files: File[]) => outbox.add(files);
  useGiven(page, add);
  const why = !isReady
    ? "Preparing the images."
    : isEmpty || isCurrent ? waitingFor(project) : "You can send it when the page is connected.";
  return (
    <form
      class={styles.write}
      onSubmit={(event) => {
        event.preventDefault();
        if (canSend) onSend();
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
        above={
          <Previews
            images={images}
            onOpen={(key) => goTo({ project: project.id, isPlanner: true, unsent: key })}
            onRemove={(key) => outbox.remove(key)}
          />
        }
        start={<AttachButton onAdd={add} />}
        button={
          <button
            class={`${styles.send} ${isEmpty ? styles.gone : ""}`}
            aria-label="Send"
            title="Send (Ctrl+Enter)"
            aria-keyshortcuts="Control+Enter Meta+Enter"
            disabled={!canSend}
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
function waitingFor({ state, planning, problem, held_by_limits }: Project): string {
  if (state === "paused") {
    const until = "The project is paused.";
    return planning
      ? `${until} The planner still ends its turn, and answers new messages when the project goes on.`
      : `${until} You can write, and the planner answers when the project goes on.`;
  }
  if (planning) return "";
  if (problem) return `The planner cannot answer because of a problem: ${problem}`;
  // A project that the page has kept from an older version does not have it.
  const limit = held_by_limits?.find(({ planner }) => planner);
  return limit ? `${limit.text}.` : "";
}
