// The sheet that the title of a project opens: all projects, to switch to another one, and the switch
// for the notifications. It is above the whole page, so that it stays while the project below changes.

import texts from "../../../choreographer-texts/texts.json";
import { useLive } from "./live";
import { useLooksOld } from "./looks-old";
import { NotificationSwitch } from "./notifications";
import { ProjectList } from "./project-list";
import * as styles from "./projects-sheet.module.css";
import type { Route } from "./route";
import { type Frame, Sheet } from "./sheet";
import { status } from "./status";
import type { ProjectId } from "./types";

type Props = {
  frame: Omit<Frame, "status">;
  /** The project below, if there is one. */
  shown: ProjectId | undefined;
  /** The same stop of another project. */
  routeTo: (project: ProjectId) => Route;
  /** Goes there. The sheet closes itself if the project stays the same. */
  onOpen: (route: Route, project: ProjectId) => void;
  onNotPaired: () => void;
};

export function ProjectsSheet({ frame, shown, routeTo, onOpen, onNotPaired }: Props) {
  // The project below only says how it is itself, and nothing at all if it is gone.
  const [connection, heard] = useLive(null, true, onNotPaired, "sheet");
  const now = status(connection, heard);
  const isOld = useLooksOld(now, true);
  return (
    <Sheet frame={{ ...frame, status: now }} icon="projects" name={texts.projects.title.web}>
      <ProjectList
        {...{ heard, isOld, shown, routeTo }}
        onOpen={(route, project) => {
          onOpen(route, project);
          if (project === shown) frame.onLeave();
        }}
      />
      <div class={styles.notifications}><NotificationSwitch isConnected={connection === "connected"} /></div>
    </Sheet>
  );
}
