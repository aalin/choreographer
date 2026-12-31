// Links to files in messages and in reviews. They appear once the list of files is there, and until
// then the texts are as they stay without them: no letter moves.

import { createContext } from "preact";
import { useContext, useMemo } from "preact/hooks";
import { FileIcon } from "./icons";
import { PageLink } from "./links";
import * as styles from "./path-link.module.css";
import { type KnownFiles, piecesIn, type Target, targetOf } from "./paths.ts";
import type { ProjectId } from "./types";

type Place = {
  project: ProjectId;
  /** Nothing until the list has arrived. */
  known: KnownFiles | undefined;
  /** The texts are in a review. */
  isFromReview?: true;
};

/** Around all texts whose paths are links. */
export const Paths = createContext<Place | undefined>(undefined);

const routeTo = ({ project, isFromReview }: Place, target: Target) =>
  ({ project, isFiles: true, ...target, isFromReview }) as const;

/** Code in a sentence, which is a link if all of it names a file. */
export function PathCode({ text }: { text: string }) {
  const place = useContext(Paths);
  const target = place?.known && targetOf(text, place.known);
  const code = <code>{text}</code>;
  return target ? <PageLink class={styles.path} to={routeTo(place!, target)}>{code}</PageLink> : code;
}

/** A sentence that can have paths. */
export function PathText({ text }: { text: string }) {
  const place = useContext(Paths);
  const known = place?.known;
  const pieces = useMemo(() => known && piecesIn(text, known), [text, known]);
  if (!pieces) return <>{text}</>;
  return (
    <>
      {pieces.map(({ text, target }, key) =>
        target ? <PageLink key={key} class={styles.path} to={routeTo(place!, target)}>{text}</PageLink> : text)}
    </>
  );
}

/** Opens a changed file. Its place is always there, so that the name beside it never moves. */
export function OpenFileButton({ path }: { path: string }) {
  const place = useContext(Paths);
  return (
    <span class={styles.open}>
      {place?.known?.paths.has(path) && (
        <PageLink class={styles.button} to={routeTo(place, { file: path })} label={`Open ${path} in Files`}>
          <FileIcon />
        </PageLink>
      )}
    </span>
  );
}
