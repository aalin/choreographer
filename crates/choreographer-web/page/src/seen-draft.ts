import { useCallback, useEffect, useMemo, useState } from "preact/hooks";
import { type Drafted, type SeenDraft, seenAfter, seenNow } from "./drafted";
import { keepSeenDraft, knownDraft } from "./known";
import type { IdeaId, ProjectId } from "./types";

/**
 * What the draft of the open idea is compared with, and what makes that the newest one, because the user
 * writes. `drafted` is nothing until the server has said it.
 */
export function useSeenDraft(
  project: ProjectId,
  idea: IdeaId | undefined,
  drafted: Drafted | undefined,
): [SeenDraft | undefined, () => void] {
  const [kept, setKept] = useState<{ idea: IdeaId; seen: SeenDraft }>();
  const seen = useMemo(() => {
    if (idea === undefined || !drafted) return undefined;
    return seenAfter(kept?.idea === idea ? kept.seen : knownDraft(project, idea), drafted);
  }, [project, idea, drafted, kept]);
  const keep = (next: SeenDraft) => {
    if (idea === undefined) return;
    keepSeenDraft(project, idea, next);
    setKept({ idea, seen: next });
  };
  useEffect(() => {
    if (seen && (kept?.idea !== idea || kept?.seen !== seen)) keep(seen);
  }, [seen]);
  const compareFromNow = useCallback(() => drafted && keep(seenNow(drafted)), [project, idea, drafted]);
  return [seen, compareFromNow];
}
