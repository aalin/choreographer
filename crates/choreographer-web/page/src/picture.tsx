// The images in a message. Each has its size before it is there, so that nothing moves when it
// arrives.

import { useEffect, useRef, useState } from "preact/hooks";
import { PageLink } from "./links";
import * as styles from "./picture.module.css";
import { sentImage, usePicture } from "./pictures";
import type { Picture, ProjectId } from "./types";
import { type Unsent, urlOf } from "./unsent";

/** Images are loaded so far from the visible part, in parts of its height. */
const NEAR = "75% 0px";

function scrollerOf(element: Element): Element | null {
  let one = element.parentElement;
  while (one && !/auto|scroll/.test(getComputedStyle(one).overflowY)) one = one.parentElement;
  return one;
}

const kindOf = (count: number) => `${styles.images} ${count === 1 ? styles.single : ""}`;

/** Those of a message in the conversation. */
export function Pictures({ project, images }: { project: ProjectId; images: Picture[] }) {
  if (images.length === 0) return null;
  return (
    <ul class={kindOf(images.length)}>
      {images.map((image) => <li key={image.id}><Sent project={project} image={image} /></li>)}
    </ul>
  );
}

function Sent({ project, image: { id, name } }: { project: ProjectId; image: Picture }) {
  const place = useRef<HTMLDivElement>(null);
  const [isNear, setNear] = useState(false);
  useEffect(() => {
    const element = place.current!;
    const options = { root: scrollerOf(element), rootMargin: NEAR };
    const observer = new IntersectionObserver((seen) => setNear(seen.at(-1)!.isIntersecting), options);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const { url, hasFailed, onRetry, onBroken } = usePicture(sentImage(project, id), isNear);
  return (
    <div ref={place} class={styles.place}>
      {hasFailed ? (
        <button class={styles.failed} type="button" onClick={onRetry}>
          <span class={styles.name}>{name}</span>Try again
        </button>
      ) : (
        <PageLink class={styles.open} to={{ project, isPlanner: true, image: id }}>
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
