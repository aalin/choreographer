// An image over the whole screen: one of the conversation, of the message that is not sent yet, of the
// repository, or one that an agent opened. Its address says which one, so the back gesture closes it
// like a sheet. Those that are shown together are side by side here, and a swipe leads to the next.

import { type ComponentChildren, Fragment, type RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { Above } from "./above";
import { besides } from "./beside";
import { Camera } from "./camera";
import type { Conversation } from "./conversation";
import { useImagesWith } from "./groups";
import { BackIcon, CrossIcon, DownloadIcon, NextIcon } from "./icons";
import * as keys from "./keys.module.css";
import { Movement } from "./motion";
import type { Outbox } from "./outbox";
import { nameIn } from "./file-picture";
import { GONE } from "./picture";
import { fileImage, seenImage, sentImage, usePicture } from "./pictures";
import { followAll } from "./pinch";
import { goOver, type Route } from "./route";
import { savedName } from "./saved-name";
import type { Frame } from "./sheet";
import { useStore } from "./store";
import { isForNext, pulledFrom, pulledTo, type Sides, stepOf } from "./swipe";
import type { ImageId, ProjectId } from "./types";
import { urlOf } from "./unsent";
import { type Point, type View, zoom } from "./view";
import * as styles from "./viewer.module.css";

type ImageProps = {
  frame: Frame;
  /** With the image. */
  route: Route;
  project: ProjectId;
  image: ImageId;
  conversation: Conversation;
  isCurrent: boolean;
};

const inConversation = ({ messages }: Conversation, image: ImageId) =>
  messages?.flatMap(({ images }) => images).find(({ id }) => id === image);

/** One of the conversation. */
export function ImageViewer({ frame, route, project, image, conversation, isCurrent }: ImageProps) {
  useStore(conversation);
  return (
    <Viewer
      frame={frame}
      images={useImagesWith(route, String(image))}
      image={String(image)}
      name={inConversation(conversation, image)?.name}
      onShow={(next) => goOver({ ...route, image: Number(next) })}
      draw={(one, slide) => <SentSlide {...{ slide, project, conversation, isCurrent }} image={Number(one)} />}
    />
  );
}

type SentProps = Pick<ImageProps, "project" | "image" | "conversation" | "isCurrent"> & { slide: SlideProps };

function SentSlide({ slide, project, image, conversation, isCurrent }: SentProps) {
  const found = inConversation(conversation, image);
  // After the page was loaded again, the server first has to open the project.
  const [wasThere, setThere] = useState(false);
  useEffect(() => {
    if (isCurrent && found) setThere(true);
  }, [isCurrent, !!found]);
  const { url, type, hasFailed, onRetry, onBroken } = usePicture(sentImage(project, image), wasThere);
  const missing = conversation.messages && !found && isCurrent ? texts.images.not_in_conversation.web : undefined;
  return <Slide {...{ ...slide, url, type, hasFailed, missing, onRetry, onBroken }} name={found?.name} />;
}

type FileProps = { frame: Frame; project: ProjectId; path: string; isCurrent: boolean };

/** One of the repository. */
export function FileViewer({ frame, project, path, isCurrent }: FileProps) {
  return (
    <Viewer
      frame={frame}
      images={[path]}
      image={path}
      name={nameIn(path)}
      onShow={() => {}}
      draw={(path, slide) => <FileSlide {...{ slide, project, path, isCurrent }} />}
    />
  );
}

function FileSlide({ slide, project, path, isCurrent }: Omit<FileProps, "frame"> & { slide: SlideProps }) {
  // After the page was loaded again, there is no connection at first.
  const [wasThere, setThere] = useState(false);
  useEffect(() => {
    if (isCurrent) setThere(true);
  }, [isCurrent]);
  const shown = usePicture(fileImage(project, path), wasThere);
  return <Slide {...{ ...slide, ...shown }} url={shown.url} missing={undefined} name={nameIn(path)} />;
}

type SeenProps = {
  frame: Frame;
  /** With the image. */
  route: Route;
  project: ProjectId;
  file: string;
  conversation: Conversation;
  isCurrent: boolean;
};

/** One that an agent opened. */
export function SeenViewer({ frame, route, project, file, conversation, isCurrent }: SeenProps) {
  useStore(conversation);
  // As above: with the conversation, the server has opened the project.
  const canRead = isCurrent && !!conversation.messages;
  return (
    <Viewer
      frame={frame}
      images={useImagesWith(route, file)}
      image={file}
      name={undefined}
      onShow={(seen) => goOver({ ...route, seen })}
      draw={(file, slide) => <SeenSlide {...{ slide, project, file, canRead }} />}
    />
  );
}

type SeenSlideProps = { slide: SlideProps; project: ProjectId; file: string; canRead: boolean };

function SeenSlide({ slide, project, file, canRead }: SeenSlideProps) {
  const [couldRead, setCouldRead] = useState(canRead);
  useEffect(() => {
    if (canRead) setCouldRead(true);
  }, [canRead]);
  const { url, type, hasFailed, isGone, onRetry, onBroken } = usePicture(seenImage(project, file), couldRead);
  return <Slide {...{ ...slide, url, type, hasFailed, onRetry, onBroken }} name={undefined} missing={isGone ? GONE : undefined} />;
}

type UnsentProps = {
  frame: Frame;
  /** With the image. */
  route: Route;
  outbox: Outbox;
  /** Its key. */
  image: string;
};

/** One of the message that is not sent yet. It is on this device, so it needs no connection. */
export function UnsentViewer({ frame, route, outbox, image }: UnsentProps) {
  useStore(outbox);
  const all = outbox.images.map(({ key }) => key);
  return (
    <Viewer
      frame={frame}
      images={all.includes(image) ? all : [image]}
      image={image}
      name={outbox.images.find(({ key }) => key === image)?.name}
      onShow={(unsent) => goOver({ ...route, unsent })}
      draw={(image, slide) => <UnsentSlide {...{ slide, outbox, image }} />}
    />
  );
}

function UnsentSlide({ slide, outbox, image }: { slide: SlideProps; outbox: Outbox; image: string }) {
  const [hasFailed, setFailed] = useState(false);
  // After the page was loaded again, it is in the message before its address is there.
  const found = outbox.images.find(({ key }) => key === image);
  return (
    <Slide
      {...slide}
      hasFailed={hasFailed}
      name={found?.name}
      url={found && !hasFailed ? urlOf(image) : undefined}
      missing={found ? undefined : texts.images.not_in_message.web}
      onRetry={() => setFailed(false)}
      onBroken={() => setFailed(true)}
    />
  );
}

/** At the scale 1, all of the image is visible. */
const LARGEST = 6;
const DOUBLE_TAP = 2.5;
/** With a key. */
const STEP = 1.35;
/** Between two images, in pixels. Also in `viewer.module.css`. */
const GAP = 24;

/** What can be saved. */
type Saved = { url: string; name: string };

type Props = {
  frame: Frame;
  /** Those that belong together, in their order, with the visible one. */
  images: string[];
  /** The visible one. */
  image: string;
  /** Nothing as long as nobody knows it. */
  name: string | undefined;
  /** Has to change `image`. */
  onShow: (image: string) => void;
  draw: (image: string, slide: SlideProps) => ComponentChildren;
};

function Viewer({ frame, images, image, name, onShow, draw }: Props) {
  const { isOpen, onLeave, onGone } = frame;
  const page = useRef<HTMLDivElement>(null);
  const surface = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const control = useRef<Control>(undefined);
  const [saved, setSaved] = useState<Saved>();
  const { before, after } = besides(images, image);
  const sides: Sides = { hasBefore: before !== undefined, hasAfter: after !== undefined };
  /** Where the images are: 0 is the visible one, 1 the next, and -1 the one before. */
  const movement = useRef<Movement | undefined>(undefined);
  /** With which the next image goes on, as part of the width in one millisecond. */
  const speed = useRef(0);

  const show = (next: string | undefined) => {
    // When it is closed, the address is that of something else.
    if (next === undefined || !isOpen) return void movement.current!.to(0);
    onShow(next);
  };
  // The finger calls the newest.
  const newest = useRef({ show, before, after, sides, count: images.length });
  newest.current = { show, before, after, sides, count: images.length };

  // Ends before the elements are gone.
  useLayoutEffect(() => {
    const element = surface.current!;
    const moving = new Movement(
      [[track.current!, (at) => ({ transform: at === 0 ? "none" : `translateX(calc(${-at} * (100% + ${GAP}px)))` })]],
      0,
      0,
      1,
    );
    movement.current = moving;
    /** Set while a finger pulls the next image: how far that is, and where it began. */
    let pull: { from: number; way: number } | undefined;
    const width = () => element.offsetWidth + GAP;
    const stop = followAll(element, {
      onBegin: (begun) => {
        const { sides, count } = newest.current;
        if (begun && isForNext(begun, control.current!.scale(), count, element.offsetWidth)) {
          pull = { from: pulledFrom(moving.now().at, sides), way: 0 };
          return;
        }
        if (pull) void moving.to(0);
        pull = undefined;
        control.current!.begin();
      },
      onMove: (from, to, factor) => {
        if (!pull) return control.current!.move(from, to, factor);
        pull.way += to.x - from.x;
        moving.put(pulledTo(pull.from - pull.way / width(), newest.current.sides));
      },
      onEnd: (pushed, isCancelled) => {
        if (!pull) return control.current!.push(pushed);
        const { way } = pull;
        pull = undefined;
        const { show, before, after, sides } = newest.current;
        const step = isCancelled ? 0 : stepOf(moving.now().at, way, pushed.x, sides);
        if (step === 0) return void moving.to(0);
        speed.current = -pushed.x / width();
        show(step > 0 ? after : before);
      },
      onDoubleTap: (at) => control.current!.doubleTap(at),
    });
    return () => {
      stop();
      moving.put(0);
    };
  }, []);

  // The visible image is another one now, and comes from where it was beside the last one.
  const last = useRef({ image, isOpen });
  useLayoutEffect(() => {
    const { image: from, isOpen: wasOpen } = last.current;
    last.current = { image, isOpen };
    const begun = speed.current;
    speed.current = 0;
    if (from === image) return;
    const moving = movement.current!;
    const way = !wasOpen ? 0 : from === before ? -1 : from === after ? 1 : 0;
    moving.put(way === 0 ? 0 : moving.now().at + way);
    void moving.to(0, begun);
  }, [image, isOpen]);

  // What had the focus can be gone, and then no key would arrive here.
  const keepFocus = () => {
    const element = page.current!;
    if (element.closest("dialog")!.open && !element.contains(document.activeElement)) {
      element.focus({ preventScroll: true });
    }
  };
  // The link to save it can have had it.
  useLayoutEffect(keepFocus, [saved]);
  const onKey = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const next = { ArrowLeft: before, ArrowRight: after }[event.key];
    const factor = { "+": STEP, "=": STEP, "-": 1 / STEP, "0": 0 }[event.key];
    if (next === undefined && factor === undefined) return;
    event.preventDefault();
    if (next !== undefined) show(next);
    else control.current!.zoomBy(factor!);
  };
  const isAlone = images.length < 2;
  const place = isAlone ? "" : `${images.indexOf(image) + 1} of ${images.length}`;
  // Each stays the same when it is on another side, so it is not loaded and drawn again.
  const slide = (one: string, side: Side) => (
    <Fragment key={one}>{draw(one, { side, control, onSavable: setSaved, onChanged: keepFocus })}</Fragment>
  );
  return (
    <Above
      {...{ isOpen, onLeave, onGone, onKey }}
      name={[name ? `Image: ${name}` : texts.task.image.web, place].filter(Boolean).join(", ")}
    >
      {/* A click anywhere gives it the focus, so that the keys go on. */}
      <div ref={page} class={styles.page} tabIndex={-1} autofocus>
        <div ref={surface} class={styles.surface}>
          {/* The visible one is first, so that it is also loaded first. */}
          <div ref={track} class={styles.track}>
            {slide(image, "visible")}
            {before !== undefined && slide(before, "before")}
            {after !== undefined && slide(after, "after")}
          </div>
        </div>
        {/* Always there, because screen readers only say what changes in it. */}
        <p class={styles.count} role="status">{place}</p>
        {!isAlone && (
          <>
            <Beside look={styles.before} name={texts.images.previous_button.web} isEnd={before === undefined} onOpen={() => show(before)}>
              <BackIcon />
            </Beside>
            <Beside look={styles.after} name={texts.images.next_button.web} isEnd={after === undefined} onOpen={() => show(after)}>
              <NextIcon />
            </Beside>
          </>
        )}
        {saved && (
          <a
            class={`${styles.button} ${styles.download}`}
            href={saved.url}
            download={saved.name}
            aria-label={texts.images.download_button.web}
            title={texts.images.download_button.web}
          >
            <DownloadIcon />
          </a>
        )}
        <button class={`${styles.button} ${styles.close}`} type="button" aria-label={texts.buttons.close.web} title={texts.buttons.close.web} onClick={onLeave}>
          <CrossIcon />
        </button>
      </div>
    </Above>
  );
}

type BesideProps = { look: string; name: string; isEnd: boolean; onOpen: () => void; children: ComponentChildren };

/** Leads to the image on one side. At the end it stays, because it can have the focus. */
function Beside({ look, name, isEnd, onOpen, children }: BesideProps) {
  return (
    <button
      class={`${styles.button} ${look}`}
      type="button"
      aria-label={name}
      title={name}
      aria-disabled={isEnd}
      onClick={() => !isEnd && onOpen()}
    >
      {children}
    </button>
  );
}

type Side = "before" | "visible" | "after";

const LOOKS: Record<Side, string> = { before: styles.slideBefore!, visible: "", after: styles.slideAfter! };

/** What moves and zooms the visible image. */
type Control = {
  scale: () => number;
  /** Ends what moves on its own. */
  begin: () => void;
  /** As in `Mover`. */
  move: (from: Point, to: Point, factor: number) => void;
  push: (speed: Point) => void;
  doubleTap: (at: Point) => void;
  /** In the middle of the screen. */
  zoomBy: (factor: number) => void;
};

/** What each image gets from the viewer. */
type SlideProps = {
  side: Side;
  /** The visible one is in it. */
  control: RefObject<Control | undefined>;
  /** Of the visible one. Nothing as long as it is not there. */
  onSavable: (saved: Saved | undefined) => void;
  /** The visible one is another one, or has changed. */
  onChanged: () => void;
};

type PictureProps = SlideProps & {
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

/** One image, or what is said in its place. */
function Slide(props: PictureProps) {
  const { side, control, onSavable, onChanged, name, url, type, hasFailed, missing, onRetry, onBroken } = props;
  const isVisible = side === "visible";
  const surface = useRef<HTMLDivElement>(null);
  const element = useRef<HTMLImageElement>(null);
  /** Of the image at the scale 1. */
  const size = useRef({ width: 1, height: 1 });
  /** The address of the image that is there. */
  const [loaded, setLoaded] = useState<string>();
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
  const zoomed = (at: Point, factor: number) => {
    // A text has no size, and would keep the next swipe from leading on.
    const isThere = !!element.current?.naturalWidth;
    return isThere ? zoom(camera.now(), at, factor, 1, LARGEST) : camera.now();
  };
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
    return () => {
      observer.disconnect();
      camera.end();
    };
  }, []);

  useLayoutEffect(() => {
    // Each image begins with all of it.
    if (!isVisible) return fit();
    control.current = {
      scale: () => camera.now().scale,
      begin: () => camera.end(),
      move: (from, to, factor) => {
        const view = zoomed(from, factor);
        camera.put(kept({ ...view, x: view.x + to.x - from.x, y: view.y + to.y - from.y }));
      },
      push: (speed) => camera.push(speed, kept),
      doubleTap: (at) => camera.glide(kept(zoomed(at, camera.now().scale > 1.01 ? 0 : DOUBLE_TAP))),
      zoomBy: (factor) => {
        const { offsetWidth, offsetHeight } = surface.current!;
        camera.glide(kept(zoomed({ x: offsetWidth / 2, y: offsetHeight / 2 }, factor)));
      },
    };
  }, [isVisible]);

  const isSavable = url !== undefined && url === loaded && type !== undefined;
  useLayoutEffect(() => {
    if (isVisible) onSavable(isSavable ? { url, name: savedName(name, type) } : undefined);
  }, [isVisible, isSavable, url, name, type]);
  useLayoutEffect(() => {
    if (isVisible) onChanged();
  }, [isVisible, hasFailed, isSavable]);

  const text = hasFailed
    ? `${name ?? "The image"} could not be loaded.`
    : url
      ? ""
      : missing ?? texts.images.loading.web;
  return (
    <div ref={surface} class={`${styles.slide} ${LOOKS[side]}`} inert={!isVisible}>
      {url && (
        <img
          ref={element}
          class={styles.image}
          src={url}
          alt={name ?? ""}
          onLoad={() => {
            fit();
            setLoaded(url);
          }}
          onError={onBroken}
        />
      )}
      {text && (
        <div class={styles.text} role="status">
          <p>{text}</p>
          {hasFailed && <button class={keys.key} type="button" onClick={onRetry}>{texts.buttons.try_again}</button>}
        </div>
      )}
    </div>
  );
}
