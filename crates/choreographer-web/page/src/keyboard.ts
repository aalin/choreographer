import type { RefObject } from "preact";
import { useEffect, useState } from "preact/hooks";

/** The keyboard of a phone takes at least this. Less is the address bar. */
const SMALLEST = 120;

/** Tells whether the keyboard is open, now and with each change of the part that is visible. */
function watchView(view: VisualViewport, onChange: (isOpen: boolean) => void): () => void {
  let full = { width: view.width, height: view.height };
  const update = () => {
    if (view.width !== full.width || view.height > full.height) {
      full = { width: view.width, height: view.height };
    }
    onChange(view.height < full.height - SMALLEST);
  };
  update();
  view.addEventListener("resize", update);
  view.addEventListener("scroll", update);
  return () => {
    view.removeEventListener("resize", update);
    view.removeEventListener("scroll", update);
  };
}

/** In every browser. */
export function useIsKeyboardOpen(): boolean {
  const [isOpen, setOpen] = useState(false);
  useEffect(() => (window.visualViewport ? watchView(window.visualViewport, setOpen) : undefined), []);
  return isOpen;
}

/**
 * Keeps an element in the part of the window that the keyboard leaves free, with the field in which
 * the user writes. Safari only covers the page with it and moves the page behind it. Chrome makes the
 * page smaller itself, because of `interactive-widget` in `index.html`, so this does nothing there.
 */
export function useKeyboard(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const view = window.visualViewport;
    if (!view) return;
    let wasOpen = false;
    return watchView(view, (isOpen) => {
      const element = ref.current;
      if (!element) return;
      const covered = document.documentElement.clientHeight - view.height;
      const { style } = element;
      // The window is also smaller while the user zooms in.
      if (covered < SMALLEST || view.scale > 1.05) {
        for (const name of ["top", "bottom", "height", "--safe-bottom"]) style.removeProperty(name);
      } else {
        style.setProperty("top", `${view.offsetTop + 4}px`);
        style.setProperty("bottom", "auto");
        style.setProperty("height", `${view.height - 4}px`);
        style.setProperty("--safe-bottom", "0px");
      }
      // Only when the keyboard comes: the user may scroll away after that.
      const { activeElement } = document;
      if (isOpen && !wasOpen && element.contains(activeElement)) {
        activeElement?.scrollIntoView({ block: "nearest" });
      }
      wasOpen = isOpen;
    });
  }, []);
}
