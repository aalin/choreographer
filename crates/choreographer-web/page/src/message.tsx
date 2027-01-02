// One message in a conversation, with the planner or about an idea.

import type { ComponentChildren } from "preact";
import { useMemo } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import type { Told } from "./arrived";
import { blocksOf } from "./code";
import * as headings from "./headings.module.css";
import { SIGNS } from "./icons";
import { Markdown } from "./markdown";
import * as styles from "./message.module.css";
import { Pictures, UnsentPictures } from "./picture";
import { colorOf } from "./status";
import type { TalkPlace } from "./talk";
import { questionIn, saidIn } from "./to-architect";
import type { Block, Icon, Message } from "./types";
import { timeOf } from "./when";

const NAMES = {
  user: texts.conversation.you,
  planner: texts.conversation.planner,
  agent: texts.conversation.connected_agent,
  architect: texts.conversation.architect,
};

const TO_ARCHITECT = texts.conversation.to_architect;

/** The others have the color of the agent that the conversation is with. */
const LOOKS: Partial<Record<keyof typeof NAMES, string>> = {
  user: styles.you,
  agent: styles.connected,
  architect: styles.architect,
};

type BubbleProps = {
  from: keyof typeof NAMES;
  /** In the place of the name. */
  name?: string | null;
  at?: number;
  /** The first of several that follow each other has the name and the time. */
  isFirst: boolean;
  /** Below the bubble: how far it has come. */
  foot?: ComponentChildren;
  children: ComponentChildren;
};

function Bubble({ from, name, at, isFirst, foot, children }: BubbleProps) {
  return (
    <div class={`${styles.message} ${LOOKS[from] ?? ""} ${isFirst ? styles.first : ""}`}>
      <div class={styles.bubble}>
        {isFirst && (
          <p class={styles.head}>
            <span class={styles.name}>{name ?? NAMES[from]}</span> {at !== undefined && <time>{timeOf(at)}</time>}
          </p>
        )}
        {children}
      </div>
      {foot && <div class={styles.foot}>{foot}</div>}
    </div>
  );
}

/** How something went. A dot if that is not known. */
function ReportIcon({ icon }: { icon: Icon | null }) {
  if (!icon) return <span>·</span>;
  const [, Drawing] = SIGNS[icon];
  return <span class={colorOf(icon)}><Drawing /></span>;
}

type SaidProps = {
  place: TalkPlace;
  /** The name of the planner, or of the agent in its place. */
  agent: string;
  message: Message;
  isFirst: boolean;
  /** What is below its question, if that still waits for the user. */
  answer: ComponentChildren;
  /** Such as "✓ Sent". */
  state?: string;
};

export function Said({ place, agent, message, isFirst, answer, state }: SaidProps) {
  const { from, at, text, asks, answers, images } = message;
  if (from.type === "report") {
    return (
      <div class={styles.report}>
        <ReportIcon icon={from.icon} />
        <Markdown blocks={text} />
        <time>{timeOf(at)}</time>
      </div>
    );
  }
  const name = message.for_architect
    ? from.type === "user" ? TO_ARCHITECT : `${agent} asks the architect`
    : message.who ?? (from.type === "planner" ? agent : undefined);
  return (
    <Bubble from={from.type} name={name} at={at} isFirst={isFirst} foot={state}>
      {answers && <p class={styles.about}>To: {answers}</p>}
      <Pictures above={place} images={images} />
      {text.length > 0 && <Markdown blocks={text} />}
      {asks.map((part, index) => (
        <div key={index} class={styles.part}>
          {asks.length > 1 && <h2 class={headings.label}>Question {index + 1} of {asks.length}</h2>}
          <Markdown blocks={part.text} />
          <ol class={styles.options}>
            {part.options.map((option, index) => (
              <li key={index}>
                <Markdown blocks={option.title} />
                {option.is_recommended && <span class={styles.star}>{texts.conversation.recommended.web}</span>}
              </li>
            ))}
          </ol>
        </div>
      ))}
      {message.is_unfinished && <p class={styles.unfinished}>{texts.conversation.unfinished.web}</p>}
      {answer}
    </Bubble>
  );
}

const UNKNOWN = texts.conversation.maybe_arrived.web;

/** A message on its way, or one that was not sent. */
export function OnItsWay({ told, isFirst, unknown = UNKNOWN, onTakeBack }: {
  told: Told;
  isFirst: boolean;
  /** What to say if nobody knows whether it has arrived. */
  unknown?: string;
  onTakeBack: () => void;
}) {
  const { phase, text, images, at, problem } = told;
  // Like the server, or it would jump when it arrives.
  const blocks = useMemo(() => blocksOf(saidIn(text)), [text]);
  const again = <button class={styles.again} type="button" onClick={onTakeBack}>{texts.conversation.write_again_button}</button>;
  const foot = {
    waiting: "○ Sending",
    sending: "○ Sending",
    sent: "✓ Sent",
    failed: <><p class={styles.failed} role="alert">✗ Not sent: {problem}</p>{again}</>,
    unknown: (
      <>
        <p class={styles.failed} role="alert">
          ? No answer. {unknown}
        </p>
        {again}
      </>
    ),
  };
  return (
    <Bubble from="user" name={questionIn(text) === undefined ? undefined : TO_ARCHITECT} at={at} isFirst={isFirst} foot={foot[phase]}>
      <UnsentPictures images={images} />
      {blocks.length > 0 && <Markdown blocks={blocks} />}
    </Bubble>
  );
}

/** What the agent writes now. It looks like the message that takes its place. */
export function Growing({ name, blocks, isFirst }: { name: string; blocks: Block[]; isFirst: boolean }) {
  return <Bubble from="planner" name={name} isFirst={isFirst}><Markdown blocks={blocks} /></Bubble>;
}
