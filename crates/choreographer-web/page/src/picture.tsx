// Previews of images: those in a message, and those that agents opened. Each has its size before it is
// there, so that nothing moves when it arrives.

import { useEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { useGroup } from "./groups";
import { PageLink } from "./links";
import * as styles from "./picture.module.css";
import { seenImage, sentImage, type Source, usePicture } from "./pictures";
import type { Route } from "./route";
import type { Picture, ProjectId } from "./types";
import { type Unsent, urlOf } from "./unsent";

/** Images are loaded so far from the visible part, in parts of its height. */
const NEAR = "75% 0px";

/** What scrolls around it. */
export function scrollerOf(element: Element): Element | null {
  let one = element.parentElement;
  while (one && !/auto|scroll/.test(getComputedStyle(one).overflowY)) one = one.parentElement;
  return one;
}

const kindOf = (count: number) => `${styles.images} ${count === 1 ? styles.single : ""}`;

/** Those of a message in the conversation at this place. */
export function Pictures({ above, images }: { above: Route & { project: ProjectId }; images: Picture[] }) {
  const onOpen = useGroup(above, images.map(({ id }) => String(id)));
  if (images.length === 0) return null;
  return (
    <ul class={kindOf(images.length)}>
      {images.map(({ id, name }) => (
        <li key={id}>
          <Preview source={sentImage(above.project, id)} name={name} to={{ ...above, image: id }} onOpen={onOpen} />
        </li>
      ))}
    </ul>
  );
}

export const GONE = texts.images.not_kept.web;

type SeenProps = {
  /** The place or the sheet that shows them. The viewer opens above it. */
  above: Route & { project: ProjectId };
  images: { key: string; file: string }[];
  /** The files of all images that belong together, if some of them are hidden. */
  all?: string[];
  /** Who opened them, such as "the planner". */
  by: string;
};

/** Small previews of images that an agent opened. They wrap, so a swipe over them stays one. */
export function SeenPictures({ above, images, all, by }: SeenProps) {
  const onOpen = useGroup(above, all ?? images.map(({ file }) => file));
  if (images.length === 0) return null;
  return (
    <ul class={`${styles.images} ${styles.seen}`} aria-label={`Images that ${by} opened`}>
      {images.map(({ key, file }, index) => (
        <li key={key}>
          <Preview
            source={seenImage(above.project, file)}
            name={images.length === 1 ? `Image that ${by} opened` : `Image ${index + 1} that ${by} opened`}
            to={{ ...above, seen: file }}
            onOpen={onOpen}
          />
        </li>
      ))}
    </ul>
  );
}

/** It has its size before it is loaded, and is only loaded near the visible part. */
function Preview({ source, name, to, onOpen }: { source: Source; name: string; to: Route; onOpen: () => void }) {
  const place = useRef<HTMLDivElement>(null);
  const [isNear, setNear] = useState(false);
  useEffect(() => {
    const element = place.current!;
    const options = { root: scrollerOf(element), rootMargin: NEAR };
    const observer = new IntersectionObserver((seen) => setNear(seen.at(-1)!.isIntersecting), options);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const { url, hasFailed, isGone, onRetry, onBroken } = usePicture(source, isNear);
  return (
    <div ref={place} class={styles.place}>
      {isGone ? <p class={styles.gone}>{GONE}</p> : hasFailed ? (
        <button class={styles.failed} type="button" onClick={onRetry}>
          <span class={styles.name}>{name}</span>{texts.buttons.try_again}
        </button>
      ) : (
        <PageLink class={styles.open} to={to} label={name} onOpen={onOpen}>
          {url
            ? <img class={styles.image} src={url} alt={name} onError={onBroken} />
            : <span class={styles.hidden}>{name}</span>}
        </PageLink>
      )}
    </div>
  );
}

/** Those of a message on its way. They look the same. */
export function UnsentPictures({ images }: { images: Unsent[] }) {
  if (images.length === 0) return null;
  return (
    <ul class={kindOf(images.length)}>
      {images.map(({ key, name }) => {
        const url = urlOf(key);
        return (
          <li key={key} class={styles.place}>
            {url
              ? <img class={styles.image} src={url} alt={name} />
              : <span class={styles.failed}><span class={styles.name}>{name}</span></span>}
          </li>
        );
      })}
    </ul>
  );
}
