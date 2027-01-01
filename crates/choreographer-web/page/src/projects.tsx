import { useEffect, useRef } from "preact/hooks";
import { Bar } from "./bar";
import { useCovered } from "./covered";
import { useKeptScroll } from "./kept";
import { useLive } from "./live";
import { NotificationSwitch } from "./notifications";
import { ProjectList } from "./project-list";
import * as styles from "./projects.module.css";
import { goTo } from "./route";
import { status } from "./status";
import type { Project, ProjectId } from "./types";

/** The element in which the card of a project is. The project grows out of it. */
export const cardOf = (project: ProjectId) => `project-${project}`;

type Props = {
  /** Whether the user is there. Otherwise it shows what was known last. */
  isShown: boolean;
  /** The server has just said which projects there are. */
  onList: (projects: Project[]) => void;
  onNotPaired: () => void;
};

export function Projects({ isShown, onList, onNotPaired }: Props) {
  const [connection, heard] = useLive(null, isShown, onNotPaired);
  const { projects, last } = heard;
  useEffect(() => {
    if (last?.type === "projects") onList(last.projects);
  }, [last]);
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  useCovered({ page, title });
  useKeptScroll(page, "projects");
  const now = status(connection, heard);
  return (
    <main ref={page} class={styles.page}>
      <Bar bar={title} hasLogo title="Projects" state={projects && countOf(projects)} status={now} />
      <div class={styles.list}>
        <ProjectList
          heard={heard}
          isCurrent={now[0] === "good"}
          idOf={cardOf}
          routeTo={(project) => ({ project })}
          onOpen={goTo}
        />
      </div>
      <NotificationSwitch isConnected={connection === "connected"} />
    </main>
  );
}

const countOf = ({ length }: Project[]) => `${length} ${length === 1 ? "project" : "projects"}`;
