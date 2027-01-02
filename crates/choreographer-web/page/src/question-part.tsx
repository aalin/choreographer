import type { ComponentChildren } from "preact";
import { useId, useRef } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { Advices } from "./advice";
import type { PartDraft } from "./drafts";
import * as headings from "./headings.module.css";
import { Markdown } from "./markdown";
import * as styles from "./question-part.module.css";
import { Recommendation } from "./recommendation";
import { COLORS } from "./status";
import { TextField } from "./text-field";
import type { QuestionOption, QuestionPart } from "./types";

type Props = {
  part: QuestionPart;
  /** Such as "Question 1 of 2". Empty for a single one. */
  title: string;
  draft: PartDraft;
  /** Nothing can be changed, but everything can be read. */
  isFixed: boolean;
  /** Between the question and its answers. */
  above?: ComponentChildren;
  onChange: (draft: PartDraft) => void;
};

/** One of the questions that are asked together, with the answer of the user. */
export function Part({ part, title, draft, isFixed, above, onChange }: Props) {
  const id = useId();
  const { options, multiple } = part;
  // One that has lost its option can still be emptied.
  const hasComment = draft.options.length > 0 || (draft.comment !== "" && !draft.hasOwn);

  const choose = (number: number) => {
    if (!multiple) return onChange({ ...draft, options: [number], hasOwn: false });
    const others = draft.options.filter((one) => one !== number);
    const isNew = others.length === draft.options.length;
    const chosen = isNew ? [...others, number].sort((a, b) => a - b) : others;
    onChange({ ...draft, options: chosen });
  };
  const useOwn = (hasOwn: boolean, own: string) =>
    onChange({ ...draft, own, hasOwn, options: hasOwn && !multiple ? [] : draft.options });
  // To write is to choose this answer.
  const write = (own: string) => useOwn(own.trim() !== "", own);

  const ownField = useRef<HTMLTextAreaElement>(null);
  const ownText = (
    <TextField
      field={ownField}
      label={texts.answering.own_answer_label.web}
      rows={options.length === 0 ? 4 : 1}
      placeholder={texts.answering.own_answer}
      value={draft.own}
      isFixed={isFixed}
      onChange={write}
    />
  );
  return (
    <section class={styles.part}>
      {title && <h2 class={headings.label}>{title}</h2>}
      <div id={`${id}-text`}><Markdown blocks={part.text} /></div>
      {part.note && <Recommendation {...part.note} />}
      <Advices all={part.advice} />
      {above}
      {options.length === 0 ? (
        <div class={styles.only}>{ownText}</div>
      ) : (
        <div
          class={`${styles.junction} ${multiple ? styles.multiple : ""}`}
          role={multiple ? "group" : "radiogroup"}
          aria-labelledby={`${id}-text`}
        >
          {multiple && <p class={`${styles.several} ${COLORS.quiet}`}>{texts.answering.can_choose_several}</p>}
          {options.map((option, index) => (
            <Option
              key={index}
              option={option}
              group={id}
              multiple={multiple}
              isChosen={draft.options.includes(index + 1)}
              isFixed={isFixed}
              onChoose={() => choose(index + 1)}
            />
          ))}
          <div class={`${styles.option} ${styles.own}`}>
            <label class={styles.stop}>
              <input
                class={styles.mark}
                type={multiple ? "checkbox" : "radio"}
                name={id}
                aria-label={texts.answering.own_answer_label.web}
                checked={draft.hasOwn}
                disabled={isFixed}
                onChange={(event) => {
                  const hasOwn = event.currentTarget.checked;
                  useOwn(hasOwn, draft.own);
                  if (hasOwn) ownField.current?.focus();
                }}
              />
            </label>
            {ownText}
          </div>
        </div>
      )}
      {hasComment && (
        <label class={styles.comment}>
          {texts.answering.optional_comment.web}
          <TextField
            rows={2}
            value={draft.comment}
            isFixed={isFixed}
            onChange={(comment) => onChange({ ...draft, comment })}
          />
        </label>
      )}
    </section>
  );
}

function Option({ option, group, multiple, isChosen, isFixed, onChoose }: {
  option: QuestionOption;
  group: string;
  multiple: boolean;
  isChosen: boolean;
  isFixed: boolean;
  onChoose: () => void;
}) {
  const id = useId();
  return (
    <label class={styles.option}>
      <input
        class={styles.mark}
        type={multiple ? "checkbox" : "radio"}
        name={group}
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-more`}
        checked={isChosen}
        disabled={isFixed}
        onChange={onChoose}
      />
      <div id={`${id}-title`} class={styles.title}><Markdown blocks={option.title} /></div>
      <div id={`${id}-more`} class={styles.more}>
        {option.recommendations.map((one) => <Recommendation key={one.who} {...one} />)}
        <Advices all={option.advice} />
        <Markdown blocks={option.explanation} />
      </div>
    </label>
  );
}

/** What the user still has to do before the answers can be sent. */
export function missingIn(parts: QuestionPart[], isAnswered: boolean[]): string {
  const open = isAnswered.flatMap((is, index) => (is ? [] : [index + 1]));
  if (open.length === 0) return "";
  if (parts.length === 1) {
    return parts[0]?.options.length ? texts.notices.nothing_chosen.web : texts.answering.write_answer.web;
  }
  if (open.length === 1) return `Question ${open[0]} has no answer yet.`;
  return `The questions ${open.slice(0, -1).join(", ")} and ${open.at(-1)} have no answer yet.`;
}
