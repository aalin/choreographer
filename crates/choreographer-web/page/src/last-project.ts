// The project that the stops lead to: the one that the user opened last. It says so itself, because
// the address of the Inbox names none.

import { isPaired } from "./api";
import { keepLastOpened, lastOpened } from "./known";
import { Store } from "./store";
import type { ProjectId } from "./types";

class LastProject extends Store {
  /** Nothing if there never was one, or if it is gone. */
  id = isPaired() ? lastOpened() : undefined;

  set(project: ProjectId) {
    if (project === this.id) return;
    this.id = project;
    keepLastOpened(project);
    this.changed();
  }

  forget() {
    this.id = undefined;
    this.changed();
  }
}

export const lastProject = new LastProject();
