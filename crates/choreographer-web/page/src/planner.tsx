// The conversation with the planner, a place of its own beside the plan.

import { useLayoutEffect, useMemo, useRef } from "preact/hooks";
import { notIn } from "./arrived";
import { Bar } from "./bar";
import { placeImages } from "./between";
import type { Conversation } from "./conversation";
import { useCovered } from "./covered";
import { Dots } from "./dots";
import { useFollowing } from "./following";
import { FreshIcon } from "./icons";
import { useKeyboard } from "./keyboard";
import { useKeptState } from "./kept";
import { LimitsButton } from "./limits";
import { Growing, OnItsWay, Said } from "./message";
import { EASE, isCalm } from "./motion";
import { outboxOf } from "./outbox";
import { SeenPictures } from "./picture";
import * as styles from "./planner.module.css";
import { goTo } from "./route";
import { TalkShape } from "./shapes";
import * as shimmer from "./shimmer.module.css";
import * as states from "./states.module.css";
import { nameOf, type Status } from "./status";
import { useStore } from "./store";
import { focusEnd } from "./text-field";
import type { LimitWindow, Message, OpenQuestion, Project, ProjectId, SeenPicture } from "./types";
import { Write } from "./write";

type Props = {
  id: ProjectId;
  project: Project | undefined;
  /** The user is here. */
  isActive: boolean;
  conversation: Conversation;
  questions: OpenQuestion[] | undefined;
  limits: LimitWindow[] | undefined;
  status: Status;
};

/** Messages of one side belong together if there is less time between them. */
const GROUP = 5 * 60 * 1000;

const dayOf = (at: number) => new Date(at).toDateString();

/** Such as "Today" or "Mon 28 December". */
function dayName(at: number): string {
  const [day, now] = [new Date(at), new Date()];
  if (dayOf(at) === now.toDateString()) return "Today";
  if (dayOf(at) === new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1).toDateString()) {
    return "Yesterday";
  }
  const year = day.getFullYear() === now.getFullYear() ? undefined : "numeric";
  const name = day.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long", year });
  return name.replace(",", "");
}

/** Whether this message begins a group, after the last one. */
function isFirst(last: Message | undefined, from: string, at: number): boolean {
  return last?.from.type !== from || at - last.at >= GROUP || dayOf(last.at) !== dayOf(at);
}

export function PlannerPage({ id, project, isActive, conversation, questions, limits, status }: Props) {
  const outbox = outboxOf(id);
  useStore(conversation);
  useStore(outbox);
  const { messages, images, read, does, writing, session } = conversation;
  const isCurrent = status[0] === "good";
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
  useCovered({ page, list, title });
  // At once and not after the movement, because a phone opens its keyboard only for a tap.
  useLayoutEffect(() => {
    if (!isActive || !outbox.wantsFocus || !field.current) return;
    outbox.wantsFocus = false;
    focusEnd(field.current);
  });
  const [isAtEnd, toEnd] = useFollowing(list, content, `talk ${id}`);
  /** The newest message when the user was last at the end. */
  const [seen] = useKeptState(`seen ${id}`, () => ({ current: 0 }));
  const last = messages?.at(-1);
  useLayoutEffect(() => {
    if (isAtEnd) seen.current = last?.id ?? 0;
  }, [isAtEnd, last]);
  const isNew = ({ id, from }: Message) => id > seen.current && (from.type === "planner" || from.type === "agent");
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

  const isStopped = project?.state === "stopped";
  const canStartFresh = !!project && !isStopped && project.state !== "paused" && session?.type === "goes_on";
  // They stay the same while the planner writes, so its text costs the same after 200 messages.
  const said = useMemo(
    () => messages && <Messages {...{ project: id, messages, images, questions, read }} hasLater={told.length > 0} />,
    [messages, images, questions, read, told.length > 0],
  );
  const isEmpty = messages?.length === 0 && images.length === 0 && told.length === 0 && writing.length === 0;

  return (
    <main ref={page} class={styles.page}>
      <Bar
        bar={title}
        title="Planner"
        state={project ? nameOf(project) : status[1]}
        status={status}
        own={canStartFresh
          ? {
            label: "Start fresh",
            Icon: FreshIcon,
            onPress: () => goTo({ project: id, isPlanner: true, fresh: true }),
            isDisabled: !isCurrent,
          }
          : undefined}
        runs={isStopped || project?.state === "paused" ? project : undefined}
        limits={<LimitsButton windows={limits} place={{ project: id, isPlanner: true }} isCurrent={isCurrent} />}
      />
      <div class={styles.middle}>
        <div ref={list} class={`${styles.list} ${isCurrent ? "" : states.old}`}>
          <div ref={content} class={styles.content}>
            {isStopped && <p class={styles.hint}>This project is stopped. Start it to talk to the planner.</p>}
            {!isStopped && !messages && (isCurrent || status[0] === "quiet") && <TalkShape />}
            {!isStopped && isEmpty && !does && (
              <p class={styles.hint}>
                Tell the planner what you want to build or change, and it plans the tasks for it.
              </p>
            )}
            {!isStopped && (
              <div ref={talk} class={styles.talk}>
                {said}
                {told.map((one, index) => (
                  <OnItsWay
                    key={`told ${one.key}`}
                    told={one}
                    isFirst={index === 0 && isFirst(last, "user", one.at)}
                    onTakeBack={() => {
                      outbox.takeBack(one.key);
                      field.current?.focus();
                    }}
                  />
                ))}
              </div>
            )}
            {!isStopped && writing.length > 0 && (
              <Growing blocks={writing} isFirst={told.length > 0 || isFirst(last, "planner", Date.now())} />
            )}
            {!isStopped && isCurrent && does && (
              <p class={`${styles.does} ${shimmer.working}`} role="status">
                <Dots /><span class={shimmer.text}>{does}</span>
              </p>
            )}
            {!isStopped && isCurrent && session?.type === "waits" && (
              <p class={styles.waits} role="status">○ {session.words}</p>
            )}
          </div>
        </div>
        {hasNew && <button class={styles.newest} type="button" onClick={toEnd}>↓ New messages</button>}
      </div>
      {project && !isStopped && (
        <Write
          {...{ project, outbox, field, page }}
          isCurrent={isCurrent && !!messages}
          onSend={() => {
            outbox.tell(last?.id ?? 0);
            isSending.current = true;
            toEnd();
          }}
        />
      )}
    </main>
  );
}

type MessagesProps = {
  project: ProjectId;
  messages: Message[];
  /** Those that the planner opened. */
  images: SeenPicture[];
  questions: OpenQuestion[] | undefined;
  read: number;
  /** The user has sent something that is not in the conversation yet. */
  hasLater: boolean;
};

function Messages({ project, messages, images, questions, read, hasLater }: MessagesProps) {
  const open = new Set(questions?.filter(({ work }) => work === null).map(({ id }) => id));
  const lastOwn = messages.filter(({ from }) => from.type === "user").at(-1)?.id;
  /** For the older ones it is clear. */
  const stateOf = ({ id, from }: Message) => {
    if (from.type !== "user") return undefined;
    if (id > read) return "✓ Sent";
    return id === lastOwn && !hasLater ? "✓✓ Read" : undefined;
  };
  const places = placeImages(messages, images);
  const after = (id: number) => {
    const row = places.get(id);
    return row && (
      <div key={`images ${id}`} class={styles.images}>
        <SeenPictures
          above={{ project, isPlanner: true }}
          images={row.map(({ id, file }) => ({ key: id, file }))}
          by="the planner"
        />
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
            project={project}
            message={message}
            isFirst={isFirst(last, message.from.type, message.at)}
            isOpen={message.asks.length > 0 && open.has(message.id)}
            state={stateOf(message)}
          />
        );
        const day = startsDay && <h2 key={`day ${message.id}`} class={styles.day}>{dayName(message.at)}</h2>;
        return [day, said, after(message.id)];
      })}
    </>
  );
}
