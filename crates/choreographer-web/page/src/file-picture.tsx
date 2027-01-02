// An image of the repository, in a file or as the open file itself. A tap opens it over the whole
// screen. An SVG is only ever in an `<img>`: there it runs no script and loads nothing.

import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./file-picture.module.css";
import { PageLink } from "./links";
import { fileImage, usePicture } from "./pictures";
import type { Route, ViewName } from "./route";
import type { ProjectId } from "./types";

/** The open file. */
export type FilePlace = {
  project: ProjectId;
  path: string;
  /** How the plan is shown. */
  view: ViewName | undefined;
  /** As in its address. */
  line?: number;
  lastLine?: number;
  isFromReview?: true;
  /** In which it was read. */
  commit: string | null;
};

export const routeOfPlace = ({ path, commit: _, ...place }: FilePlace): Route => ({ ...place, isFiles: true, file: path });

/** How far from the visible part it is loaded, in parts of its height. */
const NEAR = "100% 0px";

export const nameIn = (path: string) => path.slice(path.lastIndexOf("/") + 1);

type Props = {
  here: FilePlace;
  path: string;
  name: string;
  /** It is in a link, which a tap follows. */
  isInLink?: boolean;
};

export function FilePicture({ here, path, name, isInLink }: Props) {
  const place = useRef<HTMLSpanElement>(null);
  // It stays then, or the text below it would jump.
  const [wasNear, setNear] = useState(false);
  const [isLoaded, setLoaded] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver((seen) => {
      if (seen.some(({ isIntersecting }) => isIntersecting)) setNear(true);
    }, { root: place.current!.closest("[data-files]"), rootMargin: NEAR });
    observer.observe(place.current!);
    return () => observer.disconnect();
  }, []);
  const { url, hasFailed, onRetry, onBroken } = usePicture(fileImage(here.project, path, here.commit), wasNear);
  const content = (
    <>
      {url && <img class={styles.image} src={url} alt={name} onLoad={() => setLoaded(true)} onError={onBroken} />}
      {/* When it goes, the place that was scrolled to can be there, see `kept.ts`. */}
      {!(url && isLoaded) && <span class={styles.waiting}>{name}</span>}
    </>
  );
  return (
    <span ref={place} class={styles.place}>
      {isInLink
        ? content
        : hasFailed
          ? (
            <button class={styles.failed} type="button" onClick={onRetry}>
              {name} could not be shown. <strong>{texts.buttons.try_again}</strong>
            </button>
          )
          : (
            <PageLink
              class={styles.open}
              to={{ ...routeOfPlace(here), picture: path }}
            >
              {content}
            </PageLink>
          )}
    </span>
  );
}
