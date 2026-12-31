// What changed in the draft of an idea since the user last wrote or answered on this device. It is the
// rule of the TUI. A phone closes the page often, so `known.ts` keeps what they had seen.

import type { DraftPart, IdeaDraft, PlannedTask } from "./types";

/** The draft and the tasks that came from the idea, as the server says it. */
export type Drafted = { draft: IdeaDraft | null; planned: PlannedTask[] };

export type SeenPart = Pick<DraftPart, "key" | "mark" | "title">;

/** What the newest draft is compared with. */
export type SeenDraft = {
  parts: SeenPart[];
  /** The highest number of a task that came from the idea. After a new one, the draft is a first one again. */
  planned: number;
};

export type DraftChange = "new" | "changed";

const newestOf = ({ planned }: Drafted) => Math.max(0, ...planned.map(({ task }) => task));

/** What it is compared with from now on, because the user writes. */
export const seenNow = (drafted: Drafted): SeenDraft => ({
  parts: (drafted.draft?.parts ?? []).map(({ key, mark, title }) => ({ key, mark, title })),
  planned: newestOf(drafted),
});

/** The same as before, except at first and after the idea was put into the plan. */
export function seenAfter(seen: SeenDraft | undefined, drafted: Drafted): SeenDraft {
  // What the user has not seen changing has no marks.
  if (!seen) return seenNow(drafted);
  const planned = newestOf(drafted);
  return planned > seen.planned ? { parts: [], planned } : seen;
}

/** Nothing if it is the same. A first draft has no changes. */
export function changeOf(part: SeenPart, seen: SeenDraft): DraftChange | undefined {
  if (seen.parts.length === 0) return undefined;
  const old = seen.parts.find(({ key }) => key === part.key);
  if (!old) return "new";
  return old.mark === part.mark ? undefined : "changed";
}

/** The titles of what is not in the draft any more. */
export const removedFrom = (parts: SeenPart[], seen: SeenDraft): string[] =>
  seen.parts.filter(({ key }) => !parts.some((part) => part.key === key)).map(({ title }) => title);
