// How images get into a message to the planner: with a button, by pasting or by dropping them. The
// rest is in `outbox.ts`.

import type { RefObject } from "preact";
import { useEffect, useRef } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as styles from "./attach.module.css";
import { CameraIcon, CrossIcon, ImageIcon } from "./icons";
import { hold } from "./latest";
import { type Unsent, urlOf } from "./unsent";

type ButtonProps = { onAdd: (files: File[]) => void };

const isTouch = () => matchMedia("(pointer: coarse)").matches;
/** The field keeps the focus, and so the keyboard stays. */
const keepFocus = (event: Event) => event.preventDefault();

export function AttachButton({ onAdd }: ButtonProps) {
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const photos = useRef<HTMLInputElement>(null);
  const camera = useRef<HTMLInputElement>(null);

  const choose = (input: HTMLInputElement) => {
    menu.current?.hidePopover?.();
    // The page is in the background meanwhile, and must not load itself again.
    const release = hold();
    const over = () => {
      release();
      input.removeEventListener("change", over);
      input.removeEventListener("cancel", over);
      removeEventListener("pointerdown", over, true);
    };
    input.addEventListener("change", over);
    input.addEventListener("cancel", over);
    // An older browser does not say that nothing was chosen.
    addEventListener("pointerdown", over, true);
    input.click();
  };
  const open = () => {
    const element = menu.current!;
    if (!isTouch() || !element.togglePopover) return choose(photos.current!);
    const { left, top } = button.current!.getBoundingClientRect();
    element.style.left = `${left}px`;
    element.style.bottom = `${innerHeight - top + 8}px`;
    element.togglePopover();
  };
  const take = ({ currentTarget }: { currentTarget: HTMLInputElement }) => {
    const files = [...(currentTarget.files ?? [])];
    // Or choosing the same one again would be no change.
    currentTarget.value = "";
    onAdd(files);
  };
  const name = texts.attaching.add_button.web;
  return (
    <>
      <button
        ref={button}
        class={styles.add}
        type="button"
        aria-label={name}
        title={name}
        onMouseDown={keepFocus}
        onClick={open}
      >
        <ImageIcon />
      </button>
      <div ref={menu} class={styles.menu} popover="auto" role="group" aria-label={name}>
        <button type="button" onMouseDown={keepFocus} onClick={() => choose(photos.current!)}>
          <ImageIcon />{texts.attaching.photos_button.web}
        </button>
        <button type="button" onMouseDown={keepFocus} onClick={() => choose(camera.current!)}>
          <CameraIcon />{texts.attaching.camera_button.web}
        </button>
      </div>
      <input ref={photos} class={styles.input} type="file" accept="image/*" multiple onChange={take} />
      <input ref={camera} class={styles.input} type="file" accept="image/*" capture="environment" onChange={take} />
    </>
  );
}

type PreviewsProps = { images: Unsent[]; onOpen: (key: string) => void; onRemove: (key: string) => void };

/** The images of the draft, in one row. Pulling it sideways never leads to another place. */
export function Previews({ images, onOpen, onRemove }: PreviewsProps) {
  const row = useRef<HTMLUListElement>(null);
  const count = useRef(images.length);
  useEffect(() => {
    // What was just added is at the end.
    if (images.length > count.current) row.current?.scrollTo({ left: row.current.scrollWidth });
    count.current = images.length;
  }, [images.length]);
  if (images.length === 0) return null;
  return (
    <ul ref={row} class={styles.row} data-sideways aria-label={texts.attaching.images.web}>
      {images.map(({ key, name }) => {
        const url = urlOf(key);
        return (
          <li key={key} class={styles.preview}>
            <button
              class={styles.open}
              type="button"
              aria-label={`Open ${name}`}
              // The field gets the focus back when the image is closed again.
              onMouseDown={keepFocus}
              onClick={() => onOpen(key)}
            >
              {url ? <img class={styles.image} src={url} alt="" /> : <span class={styles.image}>{name}</span>}
            </button>
            <button
              class={styles.remove}
              type="button"
              aria-label={`Remove ${name}`}
              title={texts.buttons.remove.web}
              onMouseDown={keepFocus}
              onClick={() => onRemove(key)}
            >
              <span><CrossIcon /></span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

const hasFiles = (data: DataTransfer | null) => !!data?.types.includes("Files");

/** Takes images that are pasted while `place` is open, or dropped onto it. */
export function useGiven(place: RefObject<HTMLElement | null>, onAdd: (files: File[]) => void) {
  const newest = useRef(onAdd);
  newest.current = onAdd;
  useEffect(() => {
    const element = place.current!;
    const isOpen = () => !element.closest("[inert]") && !document.querySelector("dialog[open]");
    const onPaste = (event: ClipboardEvent) => {
      const { clipboardData } = event;
      // Some programs add a picture of the text that was copied.
      if (!isOpen() || !hasFiles(clipboardData) || clipboardData!.types.includes("text/plain")) return;
      event.preventDefault();
      newest.current([...clipboardData!.files]);
    };
    const mark = (isOver: boolean) => element.toggleAttribute("data-dropping", isOver);
    const onDrag = (event: DragEvent) => {
      if (!hasFiles(event.dataTransfer)) return;
      // Otherwise the browser would open the file in the place of the page.
      event.preventDefault();
      event.dataTransfer!.dropEffect = "copy";
      mark(true);
    };
    const onLeave = ({ relatedTarget }: DragEvent) =>
      !element.contains(relatedTarget as Node | null) && mark(false);
    const onDrop = (event: DragEvent) => {
      mark(false);
      if (!hasFiles(event.dataTransfer)) return;
      event.preventDefault();
      newest.current([...event.dataTransfer!.files]);
    };
    addEventListener("paste", onPaste);
    element.addEventListener("dragover", onDrag);
    element.addEventListener("dragleave", onLeave);
    element.addEventListener("drop", onDrop);
    return () => {
      mark(false);
      removeEventListener("paste", onPaste);
      element.removeEventListener("dragover", onDrag);
      element.removeEventListener("dragleave", onLeave);
      element.removeEventListener("drop", onDrop);
    };
  }, []);
}
