// An image of the conversation over the whole screen. Its address says which one, so the back
// gesture closes it like a sheet.

import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Above } from "./above";
import { Camera } from "./camera";
import type { Conversation } from "./conversation";
import { CrossIcon } from "./icons";
import * as keys from "./keys.module.css";
import { usePicture } from "./pictures";
import { followAll } from "./pinch";
import type { Frame } from "./sheet";
import { useStore } from "./store";
import type { ImageId, ProjectId } from "./types";
import { type Point, type View, zoom } from "./view";
import * as styles from "./viewer.module.css";

type Props = {
  frame: Frame;
  project: ProjectId;
  image: ImageId;
  conversation: Conversation;
  isCurrent: boolean;
};

/** At the scale 1, all of the image is visible. */
const LARGEST = 6;
const DOUBLE_TAP = 2.5;
/** With a key. */
const STEP = 1.35;

export function ImageViewer({ frame: { isOpen, onLeave, onGone }, project, image, conversation, isCurrent }: Props) {
  useStore(conversation);
  const { messages } = conversation;
  const found = messages?.flatMap(({ images }) => images).find(({ id }) => id === image);
  // After the page was loaded again, the server first has to open the project.
  const [wasThere, setThere] = useState(false);
  useEffect(() => {
    if (isCurrent && found) setThere(true);
  }, [isCurrent, !!found]);
  const { url, hasFailed, onRetry, onBroken } = usePicture(project, image, wasThere);

  const surface = useRef<HTMLDivElement>(null);
  const element = useRef<HTMLImageElement>(null);
  /** Of the image at the scale 1. */
  const size = useRef({ width: 1, height: 1 });
  const [camera] = useState(() => new Camera(() => {
    const { x, y, scale } = camera.now();
    if (element.current) element.current.style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
  }));
  /** In the middle as long as there is room, and otherwise without a gap at the edges. */
  const kept = (view: View): View => {
    const place = (at: number, length: number, room: number) =>
      length <= room ? (room - length) / 2 : Math.min(0, Math.max(room - length, at));
    const { offsetWidth, offsetHeight } = surface.current!;
    return {
      scale: view.scale,
      x: place(view.x, size.current.width * view.scale, offsetWidth),
      y: place(view.y, size.current.height * view.scale, offsetHeight),
    };
  };
  const zoomed = (at: Point, factor: number) => zoom(camera.now(), at, factor, 1, LARGEST);
  const fit = () => {
    const { offsetWidth, offsetHeight } = surface.current!;
    const picture = element.current;
    if (!picture?.naturalWidth) return;
    const { naturalWidth, naturalHeight } = picture;
    const part = Math.min(1, offsetWidth / naturalWidth, offsetHeight / naturalHeight);
    size.current = { width: naturalWidth * part, height: naturalHeight * part };
    picture.style.width = `${size.current.width}px`;
    picture.style.height = `${size.current.height}px`;
    camera.put(kept({ scale: 1, x: 0, y: 0 }));
  };

  // Ends before the elements are gone.
  useLayoutEffect(() => {
    const observer = new ResizeObserver(fit);
    observer.observe(surface.current!);
    const stop = followAll(surface.current!, {
      onBegin: () => camera.end(),
      onMove: (from, to, factor) => {
        const view = zoomed(from, factor);
        camera.put(kept({ ...view, x: view.x + to.x - from.x, y: view.y + to.y - from.y }));
      },
      onEnd: (speed) => camera.push(speed, kept),
      onDoubleTap: (at) => camera.glide(kept(zoomed(at, camera.now().scale > 1.01 ? 0 : DOUBLE_TAP))),
    });
    return () => {
      observer.disconnect();
      stop();
      camera.end();
    };
  }, []);

  const onKey = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const factor = { "+": STEP, "=": STEP, "-": 1 / STEP, "0": 0 }[event.key];
    if (factor === undefined) return;
    event.preventDefault();
    const { offsetWidth, offsetHeight } = surface.current!;
    camera.glide(kept(zoomed({ x: offsetWidth / 2, y: offsetHeight / 2 }, factor)));
  };
  const text = hasFailed
    ? `${found?.name ?? "The image"} could not be loaded.`
    : url
      ? ""
      : messages && !found && isCurrent
        ? "This image is not in the conversation any more."
        : "Loading the image";
  return (
    <Above
      {...{ isOpen, onLeave, onGone, onKey }}
      isReplaced={false}
      name={found ? `Image: ${found.name}` : "Image"}
    >
      <div class={styles.page}>
        <div ref={surface} class={styles.surface}>
          {url && (
            <img ref={element} class={styles.image} src={url} alt={found?.name ?? ""} onLoad={fit} onError={onBroken} />
          )}
        </div>
        {text && (
          <div class={styles.text} role="status">
            <p>{text}</p>
            {hasFailed && <button class={keys.key} type="button" onClick={onRetry}>Try again</button>}
          </div>
        )}
        <button class={styles.close} type="button" aria-label="Close" title="Close" onClick={onLeave}>
          <CrossIcon />
        </button>
      </div>
    </Above>
  );
}
