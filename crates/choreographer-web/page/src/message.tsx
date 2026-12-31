// One message in the conversation with the planner.

import type { ComponentChildren } from "preact";
import { useMemo } from "preact/hooks";
import type { Told } from "./arrived";
import { blocksOf } from "./code";
import * as headings from "./headings.module.css";
import { SIGNS } from "./icons";
import { PageLink } from "./links";
import { Markdown } from "./markdown";
import * as styles from "./message.module.css";
import { Pictures, UnsentPictures } from "./picture";
import { colorOf } from "./status";
import type { Block, Icon, Message, ProjectId } from "./types";
import { timeOf } from "./when";

const NAMES = { user: "You", planner: "Planner", agent: "Connected agent" };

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
    <div class={`${styles.message} ${from === "user" ? styles.you : ""} ${isFirst ? styles.first : ""}`}>
      <div class={styles.bubble}>
        {isFirst && <p class={styles.name}>{name ?? NAMES[from]} {at !== undefined && <time>{timeOf(at)}</time>}</p>}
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
  project: ProjectId;
  message: Message;
  isFirst: boolean;
  /** Its question still waits for the user. */
  isOpen: boolean;
  /** Such as "✓ Sent". */
  state?: string;
};

export function Said({ project, message, isFirst, isOpen, state }: SaidProps) {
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
  return (
    <Bubble from={from.type} name={message.answered_by} at={at} isFirst={isFirst} foot={state}>
      {answers && <p class={styles.about}>To: {answers}</p>}
      <Pictures project={project} images={images} />
      {text.length > 0 && <Markdown blocks={text} />}
      {asks.map((part, index) => (
        <div key={index} class={styles.part}>
          {asks.length > 1 && <h2 class={headings.label}>Question {index + 1} of {asks.length}</h2>}
          <Markdown blocks={part.text} />
          <ol class={styles.options}>
            {part.options.map((option, index) => (
              <li key={index}>
                <Markdown blocks={option.title} />
                {option.is_recommended && <span class={styles.star}>★ Recommended</span>}
              </li>
            ))}
          </ol>
        </div>
      ))}
      {message.is_unfinished && <p class={styles.unfinished}>○ Not finished</p>}
      {isOpen && (
        <PageLink
          class={styles.answer}
          to={{ project, isPlanner: true, question: { work: null, id: message.id } }}
        >
          Answer
        </PageLink>
      )}
    </Bubble>
  );
}

/** A message on its way, or one that was not sent. */
export function OnItsWay({ told, isFirst, onTakeBack }: {
  told: Told;
  isFirst: boolean;
  onTakeBack: () => void;
}) {
  const { phase, text, images, at, problem } = told;
  // Like the server, or it would jump when it arrives.
  const blocks = useMemo(() => blocksOf(text), [text]);
  const again = <button class={styles.again} type="button" onClick={onTakeBack}>Write again</button>;
  const foot = {
    waiting: "○ Sending",
    sending: "○ Sending",
    sent: "✓ Sent",
    failed: <><p class={styles.failed} role="alert">✗ Not sent: {problem}</p>{again}</>,
    unknown: (
      <>
        <p class={styles.failed} role="alert">
          ? No answer. Nobody knows whether it has arrived. If it has, it shows up here as sent.
        </p>
        {again}
      </>
    ),
  };
  return (
    <Bubble from="user" at={at} isFirst={isFirst} foot={foot[phase]}>
      <UnsentPictures images={images} />
      {blocks.length > 0 && <Markdown blocks={blocks} />}
    </Bubble>
  );
}

/** What the planner writes now. It looks like the message that takes its place. */
export function Growing({ blocks, isFirst }: { blocks: Block[]; isFirst: boolean }) {
  return <Bubble from="planner" isFirst={isFirst}><Markdown blocks={blocks} /></Bubble>;
}
