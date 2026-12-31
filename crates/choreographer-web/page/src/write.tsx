import type { RefObject } from "preact";
import { AttachButton, Previews, useGiven } from "./attach";
import { SendIcon } from "./icons";
import type { Outbox } from "./outbox";
import { goTo } from "./route";
import { COLORS } from "./status";
import { TextField } from "./text-field";
import type { TalkPlace } from "./talk";
import * as looks from "./text-field.module.css";
import type { IdeaId, Project } from "./types";
import * as styles from "./write.module.css";

type Props = {
  /** The conversation. */
  place: TalkPlace;
  outbox: Outbox;
  field: RefObject<HTMLTextAreaElement | null>;
  /** Images can be dropped anywhere on it. */
  page: RefObject<HTMLElement | null>;
  /** Whether the page is connected and has the conversation. */
  isCurrent: boolean;
  /** What to write here. */
  label: string;
  /** Why nobody answers now. */
  why: string;
  onSend: () => void;
};

/** The field for a message. Enter makes a new line, because phones have no other key for it. Ctrl+Enter sends. */
export function Write({ place, outbox, field, page, isCurrent, label, why, onSend }: Props) {
  const { text, images, isReady } = outbox;
  const isEmpty = !text.trim() && images.length === 0;
  const isLong = outbox.isTooLong;
  const problem = isLong ? "This is too long to send at once. Send it in parts." : outbox.problem;
  const canSend = isCurrent && !isEmpty && !isLong && isReady;
  const add = (files: File[]) => outbox.add(files);
  useGiven(page, add);
  const notice = !isReady
    ? "Preparing the images."
    : isEmpty || isCurrent ? why : "You can send it when the page is connected.";
  return (
    <form
      class={styles.write}
      onSubmit={(event) => {
        event.preventDefault();
        if (canSend) onSend();
      }}
    >
      <p class={COLORS.bad} role="alert">{problem}</p>
      <p class={COLORS.quiet} role="status">{notice}</p>
      <TextField
        field={field}
        look={looks.planner}
        value={text}
        placeholder={label}
        label={label}
        onChange={(text) => outbox.write(text)}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.isComposing) return;
          event.preventDefault();
          event.currentTarget.form?.requestSubmit();
        }}
        above={
          <Previews
            images={images}
            onOpen={(key) => goTo({ ...place, unsent: key })}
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

/** The agent of an idea. One that is about to begin has no ID. */
type OfIdea = { id?: IdeaId; isWorking: boolean };

/** Why the planner, or the agent of an idea, does not answer now. The daemon keeps the messages for it. */
export function waitingFor({ state, planning, problem, held_by_limits }: Project, idea?: OfIdea): string {
  const [who, isWorking] = idea ? ["agent", idea.isWorking] : ["planner", planning];
  if (state === "paused" || state === "stopped") {
    const until = `The project is ${state}.`;
    // Stopping interrupts a turn.
    return isWorking && state === "paused"
      ? `${until} The ${who} still ends its turn, and answers new messages when the project goes on.`
      : `${until} You can write, and the ${who} answers when the project goes on.`;
  }
  if (isWorking) return "";
  if (problem) return `The ${who} cannot answer because of a problem: ${problem}`;
  // A project that the page has kept from an older version does not have it.
  const limit = held_by_limits?.find(({ planner, ideas }) => (idea ? ideas.some((id) => id === idea.id) : planner));
  return limit ? `${limit.text}.` : "";
}
