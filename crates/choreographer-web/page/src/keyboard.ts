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

/** Those that open the keyboard. */
const TEXT_FIELDS = "textarea, input:not([type=radio], [type=checkbox])";

/**
 * In every browser. Only a text field opens the keyboard, so without the focus in one, a smaller
 * view is just a smaller window: an installed app can get its real size only after its start.
 */
export function useIsKeyboardOpen(): boolean {
  const [isOpen, setOpen] = useState(false);
  useEffect(() => {
    const view = window.visualViewport;
    if (!view) return;
    let full = { width: view.width, height: view.height };
    const update = (event?: Event) => {
      const isWriting = !!document.activeElement?.matches(TEXT_FIELDS);
      // Not when the focus leaves: the keyboard is still open then, and the next field can follow.
      const isResized = event?.type === "resize" && !isWriting;
      if (isResized || view.width !== full.width || view.height > full.height) {
        full = { width: view.width, height: view.height };
      }
      setOpen(isWriting && view.height < full.height - SMALLEST);
    };
    // A tap can move the focus. The bar must not move its target away before the click arrives.
    const onFocus = () => setTimeout(update);
    view.addEventListener("resize", update);
    document.addEventListener("focusin", onFocus);
    document.addEventListener("focusout", onFocus);
    return () => {
      view.removeEventListener("resize", update);
      document.removeEventListener("focusin", onFocus);
      document.removeEventListener("focusout", onFocus);
    };
  }, []);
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
