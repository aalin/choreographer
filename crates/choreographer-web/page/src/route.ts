// Which project is shown. It is in the address, so that loading the page again leads to it, and
// each one is an entry in the history, so that the back gesture leaves it.

import { useEffect, useState } from "preact/hooks";
import type { ProjectId } from "./types";

const PREFIX = "#project=";
const CHANGED = "route-changed";

function current(): ProjectId | null {
  const { hash } = location;
  const id = hash.startsWith(PREFIX) ? hash.slice(PREFIX.length) : "";
  return /^\d{1,15}$/.test(id) ? Number(id) : null;
}

export function useRoute(): ProjectId | null {
  const [project, setProject] = useState(current);
  useEffect(() => {
    const update = () => setProject(current());
    addEventListener("popstate", update);
    addEventListener(CHANGED, update);
    return () => {
      removeEventListener("popstate", update);
      removeEventListener(CHANGED, update);
    };
  }, []);
  return project;
}

export function addressOf(project: ProjectId): string {
  return PREFIX + project;
}

export function showProject(project: ProjectId) {
  history.pushState({ isFromList: true }, "", addressOf(project));
  dispatchEvent(new Event(CHANGED));
  scrollTo(0, 0);
}

export function showList() {
  // Otherwise the back gesture would lead to the project again.
  if (history.state?.isFromList) return history.back();
  history.replaceState(null, "", location.pathname);
  dispatchEvent(new Event(CHANGED));
}
