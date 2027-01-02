// The conversation with the planner, a place of its own beside the plan.

import { useLayoutEffect, useMemo } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { BarRow } from "./bar";
import type { Conversation } from "./conversation";
import { AnswerLink } from "./handed-over";
import { setPlannerButton } from "./header";
import { FreshIcon } from "./icons";
import { outboxOf } from "./outbox";
import { goTo } from "./route";
import { startsRuns, type Status } from "./status";
import { useStore } from "./store";
import { Talk } from "./talk";
import * as styles from "./talk.module.css";
import type { OpenQuestion, Project, ProjectId } from "./types";
import type { Architect } from "./to-architect";
import { waitingFor } from "./write";

type Props = {
  id: ProjectId;
  project: Project | undefined;
  /** The user is here. */
  isActive: boolean;
  conversation: Conversation;
  questions: OpenQuestion[] | undefined;
  architect: Architect | undefined;
  status: Status;
  /** Whether it looks as if it may be old. */
  isOld: boolean;
};

const PLANNER = { name: texts.conversation.planner, who: "the planner" };

export function PlannerPage({ id, project, isActive, conversation, questions, architect, status, isOld }: Props) {
  useStore(conversation);
  const { session } = conversation;
  const place = { project: id, isPlanner: true } as const;
  const isCurrent = status[0] === "good";
  const isStopped = project?.state === "stopped";
  const canStartFresh = !!project && !isStopped && project.state !== "paused" && session?.type === "goes_on";
  useLayoutEffect(() => {
    setPlannerButton(canStartFresh
      ? {
        label: texts.start_fresh.title.web,
        Icon: FreshIcon,
        onPress: () => goTo({ ...place, fresh: true }),
        isDisabled: !isCurrent,
      }
      : undefined);
    return () => setPlannerButton(undefined);
  }, [canStartFresh, isCurrent]);
  const open = useMemo(
    () => new Set(questions?.filter(({ work }) => work === null).map(({ id }) => id)),
    [questions],
  );
  return (
    <Talk
      {...{ place, isActive, status, isOld, conversation, open, architect }}
      name={`${id}`}
      speaker={PLANNER}
      thinks={!!project && startsRuns(project)}
      outbox={outboxOf(id)}
      bar={(bar) => <BarRow bar={bar} />}
      missing={isStopped && <p class={styles.hint}>{texts.conversation.stopped.web}</p>}
      hint={texts.conversation.empty.web}
      answer={(question) => (
        <AnswerLink
          to={{ ...place, question: { work: null, id: question } }}
          question={questions?.find(({ work, id }) => work === null && id === question)}
        />
      )}
      end={session?.type === "waits" && <p class={styles.waits} role="status">○ {session.words}</p>}
      shortInvitation={texts.text_boxes.invite_planner}
      invitation={texts.text_boxes.invite_planner_or_architect}
      why={(isForArchitect) => (project ? waitingFor(project, isForArchitect ? "architect" : undefined) : "")}
      // Without a project, nobody knows whether it takes messages.
      closed={project ? undefined : <></>}
    />
  );
}
