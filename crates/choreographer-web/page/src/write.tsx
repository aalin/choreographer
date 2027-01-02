import type { RefObject } from "preact";
import texts from "../../../choreographer-texts/texts.json";
import { AttachButton, Previews, useGiven } from "./attach";
import { SendIcon } from "./icons";
import type { Outbox } from "./outbox";
import { goTo } from "./route";
import { COLORS } from "./status";
import { TextField } from "./text-field";
import type { TalkPlace } from "./talk";
import * as looks from "./text-field.module.css";
import { type Architect, questionIn, refusalOf } from "./to-architect";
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
  architect: Architect | undefined;
  /** Whether the architect still has a question of this conversation. */
  isAsked: boolean;
  /** Why nobody answers now. */
  why: (isForArchitect: boolean) => string;
  onSend: () => void;
};

const TO_ARCHITECT = texts.text_boxes.title_for_architect;

/** The field for a message. Enter makes a new line, because phones have no other key for it. Ctrl+Enter sends. */
export function Write({ place, outbox, field, page, isCurrent, label, architect, isAsked, why, onSend }: Props) {
  const { text, images, isReady } = outbox;
  const isEmpty = !text.trim() && images.length === 0;
  const isLong = outbox.isTooLong;
  const problem = isLong ? texts.text_boxes.too_long.web : outbox.problem;
  const isForArchitect = questionIn(text) !== undefined;
  const refusal = isCurrent ? refusalOf(text, architect, isAsked) : undefined;
  const canSend = isCurrent && !isEmpty && !isLong && isReady && !refusal;
  const add = (files: File[]) => outbox.add(files);
  useGiven(page, add);
  const notice = !isReady
    ? texts.text_boxes.preparing_images.web
    : isEmpty || isCurrent ? refusal ?? why(isForArchitect) : texts.connection.cannot_send.web;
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
      <div class={styles.field}>
        <TextField
          field={field}
          look={`${looks.message} ${isForArchitect ? looks.architect : ""}`}
          value={text}
          placeholder={label}
          label={isForArchitect ? TO_ARCHITECT : label}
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
              class={`${styles.send} ${isEmpty ? styles.gone : ""} ${isForArchitect ? styles.toArchitect : ""}`}
              aria-label={texts.buttons.send.web}
              title={texts.text_boxes.send_button.web}
              aria-keyshortcuts="Control+Enter Meta+Enter"
              disabled={!canSend}
              // The field keeps the focus, and so the keyboard stays.
              onMouseDown={(event) => event.preventDefault()}
            >
              <SendIcon />
            </button>
          }
        />
        {/* On the edge of the field, so that nothing moves. */}
        <p class={styles.title} role="status">{isForArchitect && TO_ARCHITECT}</p>
      </div>
    </form>
  );
}

/** The agent of an idea. One that is about to begin has no ID. */
type OfIdea = { id?: IdeaId; isWorking: boolean };

/** Why the planner, the agent of an idea, or the architect, does not answer now. The daemon keeps the messages for it. */
export function waitingFor({ state, planning, problem, held_by_limits }: Project, to?: OfIdea | "architect"): string {
  const isArchitect = to === "architect";
  const idea = isArchitect ? undefined : to;
  // What the agents do does not matter to the architect.
  const [who, isWorking] = isArchitect
    ? ["architect", false]
    : idea ? ["agent", idea.isWorking] : ["planner", planning];
  if (state === "paused" || state === "stopped") {
    const until = `The project is ${state}.`;
    // Stopping interrupts a turn.
    return isWorking && state === "paused"
      ? `${until} The ${who} still ends its turn, and answers new messages when the project goes on.`
      : `${until} You can write, and the ${who} answers when the project goes on.`;
  }
  if (isWorking) return "";
  if (problem) return `The ${who} cannot answer because of a problem: ${problem}`;
  // That is about the planner and the agents of ideas.
  if (isArchitect) return "";
  // A project that the page has kept from an older version does not have it.
  const limit = held_by_limits?.find(({ planner, ideas }) => (idea ? ideas.some((id) => id === idea.id) : planner));
  return limit ? `${limit.text}.` : "";
}
