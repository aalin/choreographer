// A conversation, with the planner or about an idea: its messages, what the agent does now, and the
// field to write in.

import type { ComponentChildren, RefObject } from "preact";
import { useLayoutEffect, useMemo, useRef } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ArchitectLine } from "./architect";
import { notIn, type Told } from "./arrived";
import { placeImages } from "./between";
import type { Conversation } from "./conversation";
import { useCovered } from "./covered";
import { Dots } from "./dots";
import { useFollowing } from "./following";
import { useKeyboard } from "./keyboard";
import { useKeptState } from "./kept";
import { Growing, OnItsWay, Said } from "./message";
import { EASE, isCalm } from "./motion";
import type { Outbox } from "./outbox";
import { SeenPictures } from "./picture";
import type { Route } from "./route";
import { TalkShape } from "./shapes";
import * as shimmer from "./shimmer.module.css";
import * as states from "./states.module.css";
import type { Status } from "./status";
import { useStore } from "./store";
import * as styles from "./talk.module.css";
import { focusEnd } from "./text-field";
import type { Message, ProjectId, SeenPicture } from "./types";
import { dayName, dayOf } from "./when";
import { type Architect, questionIn } from "./to-architect";
import { Write } from "./write";

/** Where the conversation is. Images and questions open above it. */
export type TalkPlace = Route & { project: ProjectId };

/** The names of the agent. */
export type Speaker = {
  /** Above its messages, such as "Planner". */
  name: string;
  /** In a sentence, such as "the planner". */
  who: string;
};

type Props = {
  place: TalkPlace;
  /** The only one like it, for what is kept when the page loads itself again. */
  name: string;
  speaker: Speaker;
  /** Whether a question to the architect is certainly being answered. Otherwise, it can wait for the project. */
  thinks: boolean;
  /** The user is here. */
  isActive: boolean;
  status: Status;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
  conversation: Conversation;
  outbox: Outbox;
  /** Nothing if nobody knows yet whether there is one. */
  architect: Architect | undefined;
  bar: (bar: RefObject<HTMLElement | null>) => ComponentChildren;
  /** In the place of everything else, if the conversation is not shown. */
  missing?: ComponentChildren;
  /** It begins with the next message, so nothing is loaded. */
  isNew?: boolean;
  /** Whether enough is known to send something. Otherwise, that is when the messages are there. */
  isReady?: boolean;
  /** What to say as long as there is no message. */
  hint: string;
  /** The IDs of the questions that wait for the user. */
  open: Set<number>;
  /** What is below such a question. */
  answer: (question: number) => ComponentChildren;
  /** Nobody says what the agent has read. Its next message says it as well. */
  isReadUnknown?: boolean;
  /** Below a message about which nobody knows whether it has arrived. */
  unknown?: string;
  /** At the end, below what the agent does. */
  end?: ComponentChildren;
  /** What to write in the empty field, if there is an architect. */
  invitation: string;
  /** The same without an architect. */
  shortInvitation: string;
  /** Why the agent, or the architect, does not answer now. */
  why: (isForArchitect: boolean) => string;
  /** In the place of the field, if nobody can write here. */
  closed?: ComponentChildren;
  /** The user sends a message. */
  onTell?: () => void;
  /** The newest message or idea that was there before a message is sent. */
  newest?: number;
};

/** Messages of one side belong together if there is less time between them. */
const GROUP = 5 * 60 * 1000;

/** Whether this message begins a group, after the last one. A question to the architect has a title of its own. */
function isFirst(last: Message | undefined, from: string, at: number, who: string | null = null): boolean {
  return last?.from.type !== from || last.for_architect || last.who !== who || at - last.at >= GROUP || dayOf(last.at) !== dayOf(at);
}

const isQuestion = ({ text }: Told) => questionIn(text) !== undefined;
const isOnItsWay = ({ phase }: Told) => phase !== "failed" && phase !== "unknown";

export function Talk(props: Props) {
  const { place, name, speaker, isActive, status, isOld, conversation, outbox, missing, isNew: isBegun, open, answer } = props;
  const { isReadUnknown, unknown, closed } = props;
  useStore(conversation);
  useStore(outbox);
  const { messages, images, read, does, writing, architectSince } = conversation;
  const isCurrent = status[0] === "good";
  const isByUser = messages?.filter((message) => message.for_architect).at(-1)?.from.type === "user";
  // What has just arrived is never there twice, not even for a moment.
  const told = useMemo(() => notIn(messages ?? [], outbox.told), [messages, outbox.told]);
  // Before the browser draws, so that an image that was just sent stays in view.
  useLayoutEffect(() => outbox.settle(messages ?? []), [messages, outbox.told]);

  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  useKeyboard(page);
  useCovered({ page, title });
  // At once and not after the movement, because a phone opens its keyboard only for a tap.
  useLayoutEffect(() => {
    if (!isActive || !outbox.wantsFocus || !field.current) return;
    outbox.wantsFocus = false;
    focusEnd(field.current);
  });
  const [isAtEnd, toEnd] = useFollowing(list, content, `talk ${name}`);
  /** The newest message when the user was last at the end. */
  const [seen] = useKeptState(`seen ${name}`, () => ({ current: 0 }));
  const last = messages?.at(-1);
  useLayoutEffect(() => {
    if (isAtEnd) seen.current = last?.id ?? 0;
  }, [isAtEnd, last]);
  const isNew = ({ id, from }: Message) => id > seen.current && from.type !== "user" && from.type !== "report";
  const hasNew = !isAtEnd && (writing.length > 0 || !!messages?.some(isNew));

  const talk = useRef<HTMLDivElement>(null);
  const isSending = useRef(false);
  // A message that was just sent comes out from behind the field, and moves all others up.
  useLayoutEffect(() => {
    if (!isSending.current) return;
    isSending.current = false;
    const way = (talk.current?.lastElementChild as HTMLElement | null)?.offsetHeight ?? 0;
    if (isCalm()) return;
    talk.current?.animate([{ transform: `translateY(${way}px)` }, { transform: "none" }], {
      duration: 130,
      easing: EASE,
    });
  }, [told]);

  const isShown = !missing;
  // They stay the same while the agent writes, so its text costs the same after 200 messages.
  const said = useMemo(
    () => messages && (
      <Messages {...{ place, speaker, messages, images, open, answer, read, isReadUnknown }} hasLater={told.length > 0} />
    ),
    [messages, images, open, read, told.length > 0],
  );
  const isEmpty = (messages?.length === 0 || isBegun) && images.length === 0 && told.length === 0 && writing.length === 0;

  return (
    <main ref={page} class={styles.page}>
      {props.bar(title)}
      <div class={styles.middle}>
        <div ref={list} class={`${styles.list} ${isOld ? states.old : ""}`}>
          <div ref={content} class={styles.content}>
            {missing}
            {isShown && !messages && !isBegun && (isCurrent || status[0] === "quiet") && <TalkShape />}
            {isShown && isEmpty && !does && <p class={styles.hint}>{props.hint}</p>}
            {isShown && (
              <div ref={talk} class={styles.talk}>
                {said}
                {told.map((one, index) => (
                  <OnItsWay
                    key={`told ${one.key}`}
                    told={one}
                    isFirst={index === 0
                      ? isFirst(last, "user", one.at) || isQuestion(one)
                      : isQuestion(one) || isQuestion(told[index - 1]!)}
                    unknown={unknown}
                    onTakeBack={() => {
                      outbox.takeBack(one.key);
                      field.current?.focus();
                    }}
                  />
                ))}
              </div>
            )}
            {isShown && writing.length > 0 && (
              <Growing
                name={speaker.name}
                blocks={writing}
                isFirst={told.length > 0 || isFirst(last, "planner", Date.now())}
              />
            )}
            {isShown && isCurrent && does && (
              <p class={`${styles.does} ${shimmer.working}`} role="status">
                <Dots /><span class={shimmer.text}>{does}</span>
              </p>
            )}
            {isShown && isCurrent && (
              <ArchitectLine {...{ place, architectSince }} who={isByUser ? undefined : speaker.who} thinks={props.thinks} />
            )}
            {isShown && isCurrent && props.end}
          </div>
        </div>
        {hasNew && <button class={styles.newest} type="button" onClick={toEnd}>{texts.conversation.to_new_button.web}</button>}
      </div>
      {isShown && (closed ?? (
        <Write
          {...{ place, outbox, field, page }}
          label={props.architect?.is_there
            ? props.invitation
            : props.shortInvitation}
          architect={props.architect}
          isAsked={architectSince !== null || (!isBegun && told.some((one) => isOnItsWay(one) && isQuestion(one)))}
          why={props.why}
          isCurrent={isCurrent && (props.isReady ?? !!messages)}
          onSend={() => {
            props.onTell?.();
            outbox.tell(props.newest ?? last?.id ?? 0);
            isSending.current = true;
            toEnd();
          }}
        />
      ))}
    </main>
  );
}

type MessagesProps = Pick<Props, "place" | "speaker" | "open" | "answer" | "isReadUnknown"> & {
  messages: Message[];
  /** Those that the agent opened. */
  images: SeenPicture[];
  read: number;
  /** The user has sent something that is not in the conversation yet. */
  hasLater: boolean;
};

function Messages({ place, speaker, messages, images, open, answer, read, isReadUnknown, hasLater }: MessagesProps) {
  const lastOwn = messages.filter(({ from }) => from.type === "user").at(-1)?.id;
  /** For the older ones it is clear. */
  const stateOf = ({ id, from, for_architect }: Message) => {
    // The state is that of the agent, which gets a question to the architect later.
    if (from.type !== "user" || for_architect) return undefined;
    if (isReadUnknown) return id === messages.at(-1)!.id && !hasLater ? "✓ Sent" : undefined;
    if (id > read) return "✓ Sent";
    return id === lastOwn && !hasLater ? "✓✓ Read" : undefined;
  };
  const places = placeImages(messages, images);
  const after = (id: number) => {
    const row = places.get(id);
    return row && (
      <div key={`images ${id}`} class={styles.images}>
        <SeenPictures above={place} images={row.map(({ id, file }) => ({ key: id, file }))} by={speaker.who} />
      </div>
    );
  };
  return (
    <>
      {after(0)}
      {messages.map((message, index) => {
        const last = messages[index - 1];
        const startsDay = !last || dayOf(last.at) !== dayOf(message.at);
        const said = (
          <Said
            key={message.id}
            place={place}
            agent={speaker.name}
            message={message}
            isFirst={message.for_architect || isFirst(last, message.from.type, message.at, message.who)}
            answer={message.asks.length > 0 && open.has(message.id) && answer(message.id)}
            state={stateOf(message)}
          />
        );
        const day = startsDay && <h2 key={`day ${message.id}`} class={styles.day}>{dayName(message.at)}</h2>;
        return [day, said, after(message.id)];
      })}
    </>
  );
}
