// The conversation with the planner, a place of its own beside the plan.

import { useMemo } from "preact/hooks";
import { Bar } from "./bar";
import type { Conversation } from "./conversation";
import { FreshIcon } from "./icons";
import { LimitsButton } from "./limits";
import { PageLink } from "./links";
import * as message from "./message.module.css";
import { outboxOf } from "./outbox";
import { goTo } from "./route";
import { nameOf, startsRuns, type Status } from "./status";
import { useStore } from "./store";
import { Talk } from "./talk";
import * as styles from "./talk.module.css";
import type { LimitWindow, OpenQuestion, Project, ProjectId } from "./types";
import type { Architect } from "./to-architect";
import { waitingFor } from "./write";

type Props = {
  id: ProjectId;
  project: Project | undefined;
  /** The user is here. */
  isActive: boolean;
  conversation: Conversation;
  questions: OpenQuestion[] | undefined;
  limits: LimitWindow[] | undefined;
  architect: Architect | undefined;
  status: Status;
};

const PLANNER = { name: "Planner", who: "the planner" };

export function PlannerPage({ id, project, isActive, conversation, questions, limits, architect, status }: Props) {
  useStore(conversation);
  const { session } = conversation;
  const place = { project: id, isPlanner: true } as const;
  const isCurrent = status[0] === "good";
  const isStopped = project?.state === "stopped";
  const canStartFresh = !!project && !isStopped && project.state !== "paused" && session?.type === "goes_on";
  const open = useMemo(
    () => new Set(questions?.filter(({ work }) => work === null).map(({ id }) => id)),
    [questions],
  );
  return (
    <Talk
      {...{ place, isActive, status, conversation, open, architect }}
      name={`${id}`}
      speaker={PLANNER}
      thinks={!!project && startsRuns(project)}
      outbox={outboxOf(id)}
      bar={(bar) => (
        <Bar
          bar={bar}
          title="Planner"
          state={project ? nameOf(project) : status[1]}
          status={status}
          own={canStartFresh
            ? {
              label: "Start fresh",
              Icon: FreshIcon,
              onPress: () => goTo({ ...place, fresh: true }),
              isDisabled: !isCurrent,
            }
            : undefined}
          runs={isStopped || project?.state === "paused" ? project : undefined}
          limits={<LimitsButton windows={limits} place={place} isCurrent={isCurrent} />}
        />
      )}
      missing={isStopped && <p class={styles.hint}>This project is stopped. Start it to talk to the planner.</p>}
      hint="Tell the planner what you want to build or change, and it plans the tasks for it."
      answer={(question) => (
        <PageLink class={message.answer} to={{ ...place, question: { work: null, id: question } }}>Answer</PageLink>
      )}
      end={session?.type === "waits" && <p class={styles.waits} role="status">○ {session.words}</p>}
      invitation="Write to planner or @architect"
      why={(isForArchitect) => (project ? waitingFor(project, isForArchitect ? "architect" : undefined) : "")}
      // Without a project, nobody knows whether it takes messages.
      closed={project ? undefined : <></>}
    />
  );
}
