// An image over the whole screen: one of the conversation, of the message that is not sent yet, of the
// repository, or one that an agent opened. Its address says which one, so the back gesture closes it
// like a sheet.

import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Above } from "./above";
import { Camera } from "./camera";
import type { Conversation } from "./conversation";
import { CrossIcon, DownloadIcon } from "./icons";
import * as keys from "./keys.module.css";
import { outboxOf } from "./outbox";
import { nameIn } from "./file-picture";
import { GONE } from "./picture";
import { fileImage, seenImage, sentImage, usePicture } from "./pictures";
import { followAll } from "./pinch";
import { savedName } from "./saved-name";
import type { Frame } from "./sheet";
import { useStore } from "./store";
import type { ImageId, ProjectId } from "./types";
import { urlOf } from "./unsent";
import { type Point, type View, zoom } from "./view";
import * as styles from "./viewer.module.css";

type ImageProps = {
  frame: Frame;
  project: ProjectId;
  image: ImageId;
  conversation: Conversation;
  isCurrent: boolean;
};

/** One of the conversation. */
export function ImageViewer({ frame, project, image, conversation, isCurrent }: ImageProps) {
  useStore(conversation);
  const { messages } = conversation;
  const found = messages?.flatMap(({ images }) => images).find(({ id }) => id === image);
  // After the page was loaded again, the server first has to open the project.
  const [wasThere, setThere] = useState(false);
  useEffect(() => {
    if (isCurrent && found) setThere(true);
  }, [isCurrent, !!found]);
  const { url, type, hasFailed, onRetry, onBroken } = usePicture(sentImage(project, image), wasThere);
  const missing = messages && !found && isCurrent ? "This image is not in the conversation any more." : undefined;
  return <Viewer {...{ frame, url, type, hasFailed, missing, onRetry, onBroken }} name={found?.name} />;
}

type FileProps = { frame: Frame; project: ProjectId; path: string; isCurrent: boolean };

/** One of the repository. */
export function FileViewer({ frame, project, path, isCurrent }: FileProps) {
  // After the page was loaded again, there is no connection at first.
  const [wasThere, setThere] = useState(false);
  useEffect(() => {
    if (isCurrent) setThere(true);
  }, [isCurrent]);
  const shown = usePicture(fileImage(project, path), wasThere);
  return <Viewer {...{ frame, ...shown }} url={shown.url} missing={undefined} name={nameIn(path)} />;
}

type SeenProps = {
  frame: Frame;
  project: ProjectId;
  file: string;
  conversation: Conversation;
  isCurrent: boolean;
};

/** One that an agent opened. */
export function SeenViewer({ frame, project, file, conversation, isCurrent }: SeenProps) {
  useStore(conversation);
  // As above: with the conversation, the server has opened the project.
  const canRead = isCurrent && !!conversation.messages;
  const [couldRead, setCouldRead] = useState(canRead);
  useEffect(() => {
    if (canRead) setCouldRead(true);
  }, [canRead]);
  const { url, type, hasFailed, isGone, onRetry, onBroken } = usePicture(seenImage(project, file), couldRead);
  return <Viewer {...{ frame, url, type, hasFailed, onRetry, onBroken }} name={undefined} missing={isGone ? GONE : undefined} />;
}

type UnsentProps = {
  frame: Frame;
  project: ProjectId;
  /** Its key. */
  image: string;
};

/** One of the message that is not sent yet. It is on this device, so it needs no connection. */
export function UnsentViewer({ frame, project, image }: UnsentProps) {
  const outbox = outboxOf(project);
  useStore(outbox);
  const [hasFailed, setFailed] = useState(false);
  // After the page was loaded again, it is in the message before its address is there.
  const found = outbox.images.find(({ key }) => key === image);
  return (
    <Viewer
      {...{ frame, hasFailed }}
      name={found?.name}
      url={found && !hasFailed ? urlOf(image) : undefined}
      missing={found ? undefined : "This image is not in your message any more."}
      onRetry={() => setFailed(false)}
      onBroken={() => setFailed(true)}
    />
  );
}

type Props = {
  frame: Frame;
  /** Nothing as long as nobody knows it. */
  name: string | undefined;
  /** It belongs to whoever gives it, and is never revoked here. */
  url: string | undefined;
  /** Of the content behind `url`. Without it, the image cannot be saved. */
  type?: string;
  hasFailed: boolean;
  /** Says that there is no such image any more. */
  missing: string | undefined;
  onRetry: () => void;
  /** The browser cannot show it. */
  onBroken: () => void;
};

/** At the scale 1, all of the image is visible. */
const LARGEST = 6;
const DOUBLE_TAP = 2.5;
/** With a key. */
const STEP = 1.35;

function Viewer({ frame, name, url, type, hasFailed, missing, onRetry, onBroken }: Props) {
  const { isOpen, onLeave, onGone } = frame;
  const surface = useRef<HTMLDivElement>(null);
  const element = useRef<HTMLImageElement>(null);
  /** Of the image at the scale 1. */
  const size = useRef({ width: 1, height: 1 });
  /** The address of the image that is visible. */
  const [visible, setVisible] = useState<string>();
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
    ? `${name ?? "The image"} could not be loaded.`
    : url
      ? ""
      : missing ?? "Loading the image";
  return (
    <Above
      {...{ isOpen, onLeave, onGone, onKey }}
      name={name ? `Image: ${name}` : "Image"}
    >
      <div class={styles.page}>
        <div ref={surface} class={styles.surface}>
          {url && (
            <img
              ref={element}
              class={styles.image}
              src={url}
              alt={name ?? ""}
              onLoad={() => {
                fit();
                setVisible(url);
              }}
              onError={onBroken}
            />
          )}
        </div>
        {text && (
          <div class={styles.text} role="status">
            <p>{text}</p>
            {hasFailed && <button class={keys.key} type="button" onClick={onRetry}>Try again</button>}
          </div>
        )}
        {url && url === visible && type !== undefined && (
          <a
            class={`${styles.button} ${styles.download}`}
            href={url}
            download={savedName(name, type)}
            aria-label="Download"
            title="Download"
          >
            <DownloadIcon />
          </a>
        )}
        <button class={`${styles.button} ${styles.close}`} type="button" aria-label="Close" title="Close" onClick={onLeave}>
          <CrossIcon />
        </button>
      </div>
    </Above>
  );
}
