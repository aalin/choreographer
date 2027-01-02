// What this device has seen last, so that a page is there at once. It may be old, and nobody can
// decide on it. The texts of questions, plans, approaches,
// reviews and failures are not kept, only their titles, and nothing of the conversation with the planner.

import { isPaired } from "./api";
import { SIGNS } from "./icons";
import { STATES } from "./status";
import type { SeenDraft } from "./drafted";
import type { IdeaId, LimitWindow, Overview, Project, ProjectId, Section, Theme, Waiting } from "./types";

const PREFIX = "known ";
const LIST = `${PREFIX}projects`;
const LAST = `${PREFIX}last`;
const WAITING = `${PREFIX}waiting`;
/** Those of the account, so they are the same for all projects. */
const LIMITS = `${PREFIX}limits`;
const keyOf = (project: ProjectId) => `${PREFIX}project ${project}`;
/** The global one. It has no prefix, so that a device that is not connected any more keeps it. */
const THEME = "theme";
const answersKeyOf = (project: ProjectId) => `${PREFIX}answers ${project}`;
const draftsKeyOf = (project: ProjectId) => `${PREFIX}drafts ${project}`;
const themeKeyOf = (project: ProjectId) => `${PREFIX}theme ${project}`;
/** Much can change at once, and writing takes time. */
const PAUSE = 1_000;

export type Known = {
  projects?: Project[];
  project?: Project;
  overview?: Overview;
  sections?: Section[];
};

// What the page draws of each. An entry without it is damaged, or of an older page. What may be
// nothing only has to be there.
const ANY = undefined;
/** The page cannot draw any other. */
const isIcon = (value: unknown) => typeof value === "string" && Object.hasOwn(SIGNS, value);
const PROJECT = { id: 0, path: "", state: "", runs: 0, max_workers: 0 };
const NEED = { icon: isIcon, words: "", about: ANY, tasks: [0], title: "", since: ANY };
const OVERVIEW = {
  needs: [NEED],
  with_architect: [NEED],
  agents: [{ icon: isIcon, tasks: [0], name: "", does: "", work: ANY, task: ANY, steps: ANY, time: ANY }],
};
const ITEM = { icon: isIcon, title: "", words: [{ type: "" }], work: ANY, task: ANY, time: ANY };
const SKETCH = { proposal: 0, task: 0, title: "", after: ANY };
const SECTIONS = [{ key: "", title: "", open: [ITEM], finished: [ITEM], sketches: [SKETCH], proposal: ANY }];

function isLike(value: unknown, sample: unknown): boolean {
  if (sample === ANY) return value !== undefined;
  if (typeof sample === "function") return sample(value);
  if (Array.isArray(sample)) return Array.isArray(value) && value.every((one) => isLike(one, sample[0]));
  if (typeof sample !== "object" || sample === null) return typeof value === typeof sample;
  if (typeof value !== "object" || value === null) return false;
  return Object.entries(sample).every(([key, one]) => isLike((value as Record<string, unknown>)[key], one));
}

const isProject = (value: unknown): value is Project =>
  isLike(value, PROJECT) && Object.hasOwn(STATES, (value as Project).state);

function read(key: string): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(key) ?? "{}");
    return typeof value === "object" && value !== null ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

/** What waited in all open projects. Nothing if nobody has said it yet. */
export function knownWaiting(): Waiting[] | undefined {
  const { projects } = read(WAITING);
  return isLike(projects, [{ project: 0, name: "", needs: [NEED], with_architect: [NEED] }]) ? (projects as Waiting[]) : undefined;
}

/** What may be nothing. */
const orNull = (sample: unknown) => (value: unknown) => value === null || isLike(value, sample);
const isLevel = (value: unknown) => ["good", "warning", "bad", "quiet"].includes(value as string);
const LIMIT = { name: "", left: orNull(0), is_reached: true, words: "", level: isLevel, resets_at: orNull(0), reported_at: 0 };
/** The same as in the storage, which can be full. */
let limits: LimitWindow[] | undefined;

/** What was left of the limits. Nothing if nobody has said it yet. */
export function knownLimits(): LimitWindow[] | undefined {
  const windows = limits ?? read(LIMITS).windows;
  if (isLike(windows, [LIMIT])) limits = windows as LimitWindow[];
  return limits;
}

/** Written at once, because it is small. */
export function keepLimits(windows: LimitWindow[]) {
  limits = windows;
  try {
    localStorage.setItem(LIMITS, JSON.stringify({ windows }));
  } catch {
    localStorage.removeItem(LIMITS);
  }
}

/** What is known of a project, or of the list of all. */
export function known(project: ProjectId | null): Known {
  write();
  const { projects } = read(LIST);
  const list = Array.isArray(projects) && projects.every(isProject) ? projects : undefined;
  if (project === null) return { projects: list };
  const kept = read(keyOf(project));
  // The list is newer, or it has a project that was never opened.
  const listed = list?.find((one) => one.id === project);
  const found = listed ?? (isProject(kept.project) && kept.project.id === project ? kept.project : undefined);
  if (!found) return {};
  return {
    project: found,
    overview: isLike(kept.overview, OVERVIEW) ? (kept.overview as Overview) : undefined,
    sections: isLike(kept.sections, SECTIONS) ? (kept.sections as Section[]) : undefined,
  };
}

/** The project that was opened last, also before the page was loaded again. */
export function lastOpened(): ProjectId | undefined {
  const { project } = read(LAST);
  return Number.isSafeInteger(project) ? (project as ProjectId) : undefined;
}

export function keepLastOpened(project: ProjectId) {
  try {
    localStorage.setItem(LAST, JSON.stringify({ project }));
  } catch {
    // The storage is full. An older one would lead to the wrong project.
    localStorage.removeItem(LAST);
  }
}

/** Up to when the user has seen each idea on this device. */
export type SeenIdeas = Record<IdeaId, number>;

export function knownSeen(project: ProjectId): SeenIdeas {
  const seen = read(answersKeyOf(project));
  return isLike(Object.values(seen), [0]) ? (seen as SeenIdeas) : {};
}

export function keepSeen(project: ProjectId, seen: SeenIdeas) {
  try {
    localStorage.setItem(answersKeyOf(project), JSON.stringify(seen));
  } catch {
    // The storage is full. Then it is only for now.
  }
}

const SEEN_DRAFT = { parts: [{ key: "", mark: "", title: "" }], planned: 0 };

/** The draft of an idea when the user last wrote or answered on this device. */
export function knownDraft(project: ProjectId, idea: IdeaId): SeenDraft | undefined {
  const seen = read(draftsKeyOf(project))[idea];
  return isLike(seen, SEEN_DRAFT) ? (seen as SeenDraft) : undefined;
}

export function keepSeenDraft(project: ProjectId, idea: IdeaId, seen: SeenDraft) {
  const key = draftsKeyOf(project);
  try {
    localStorage.setItem(key, JSON.stringify({ ...read(key), [idea]: seen }));
  } catch {
    // The storage is full. Then it is only for now.
  }
}

/** How this device shows the files. It has no prefix, as with the theme. */
const FILES_VIEW = "files view";
export type FilesView = "tree" | "columns";

/** Nothing until the user has chosen. */
export function knownFilesView(): FilesView | undefined {
  const { view } = read(FILES_VIEW);
  return view === "tree" || view === "columns" ? view : undefined;
}

export function keepFilesView(view: FilesView) {
  try {
    localStorage.setItem(FILES_VIEW, JSON.stringify({ view }));
  } catch {
    // The storage is full. Then it is only for now.
  }
}

/** What the Inbox of this device shows. It has no prefix, as with the files. */
const SCOPE = "inbox scope";
export type Scope = "all" | "current";

export function knownScope(): Scope {
  return read(SCOPE).scope === "current" ? "current" : "all";
}

export function keepScope(scope: Scope) {
  try {
    localStorage.setItem(SCOPE, JSON.stringify({ scope }));
  } catch {
    // The storage is full. Then it is only for now.
  }
}

/** How this device shows the graph, the same way. */
const GRAPH_MODE = "graph mode";
export type GraphMode = "rows" | "boxes";

/** Nothing until the user has chosen. */
export function knownGraphMode(): GraphMode | undefined {
  const { mode } = read(GRAPH_MODE);
  return mode === "rows" || mode === "boxes" ? mode : undefined;
}

export function keepGraphMode(mode: GraphMode) {
  try {
    localStorage.setItem(GRAPH_MODE, JSON.stringify({ mode }));
  } catch {
    // The storage is full. Then it is only for now.
  }
}

/** The same as in the storage, which can be full. */
const themes = new Map<string, Theme>();

function readTheme(key: string): Theme | undefined {
  const kept = themes.get(key) ?? read(key);
  const isLook = (look: unknown) => look === null || isLike(look, { is_light: true, colors: {} });
  const { light, dark } = kept as Partial<Theme>;
  return isLook(light) && isLook(dark) ? (kept as Theme) : undefined;
}

/** The color theme of a project, or of the list. A project that names none has the global one. */
export function knownTheme(project: ProjectId | null): Theme | undefined {
  return (project === null ? undefined : readTheme(themeKeyOf(project))) ?? readTheme(THEME);
}

/** Written at once, because it is small and rarely changes. */
export function keepTheme(project: ProjectId | null, theme: Theme) {
  const key = project !== null && theme.is_of_project ? themeKeyOf(project) : THEME;
  if (project !== null && key === THEME) {
    themes.delete(themeKeyOf(project));
    localStorage.removeItem(themeKeyOf(project));
  }
  themes.set(key, theme);
  try {
    localStorage.setItem(key, JSON.stringify(theme));
  } catch {
    localStorage.removeItem(key);
  }
}

const unwritten = new Map<string, Known | { projects: Waiting[] }>();
let timer: number | undefined;

function write() {
  clearTimeout(timer);
  timer = undefined;
  // The device can have been removed meanwhile.
  if (isPaired()) {
    for (const [key, value] of unwritten) {
      try {
        localStorage.setItem(key, JSON.stringify(value));
      } catch {
        // The storage is full. An older entry would be worse than none.
        localStorage.removeItem(key);
      }
    }
  }
  unwritten.clear();
}

/** Keeps what the server has just said about all open projects. */
export function keepWaiting(projects: Waiting[]) {
  unwritten.set(WAITING, { projects });
  timer ??= setTimeout(write, PAUSE);
}

/** Keeps what the server has just said. */
export function keep(project: ProjectId | null, { projects, project: one, overview, sections }: Known) {
  if (project === null) {
    if (!projects) return;
    unwritten.set(LIST, { projects });
    const keys = new Set([LIST, WAITING, LIMITS, ...projects.flatMap(({ id }) => [keyOf(id), themeKeyOf(id), answersKeyOf(id), draftsKeyOf(id)])]);
    if (projects.some(({ id }) => id === lastOpened())) keys.add(LAST);
    forget((key) => !keys.has(key));
  } else {
    unwritten.set(keyOf(project), { project: one, overview, sections });
  }
  timer ??= setTimeout(write, PAUSE);
}

function forget(isGone: (key: string) => boolean) {
  for (const key of [...unwritten.keys(), ...themes.keys(), ...Object.keys(localStorage)]) {
    if (!key.startsWith(PREFIX) || !isGone(key)) continue;
    unwritten.delete(key);
    themes.delete(key);
    localStorage.removeItem(key);
  }
}

/** For a device that is not connected any more. */
export function forgetAll() {
  limits = undefined;
  forget(() => true);
}

// Phones end a page in the background without a word.
document.addEventListener("visibilitychange", () => document.visibilityState === "hidden" && write());
