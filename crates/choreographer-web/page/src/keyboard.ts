import type { RefObject } from "preact";
import { useEffect } from "preact/hooks";

/** The keyboard of a phone takes at least this. Less is the address bar. */
const SMALLEST = 120;

/**
 * Keeps an element in the part of the window that the keyboard leaves free, with the field in which
 * the user writes. Safari only covers the page with it and moves the page behind it. Chrome makes the
 * page smaller itself, because of `interactive-widget` in `index.html`, so this does nothing there.
 */
export function useKeyboard(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const view = window.visualViewport;
    if (!view) return;
    let isOpen = false;
    let full = { width: view.width, height: view.height };
    const fit = () => {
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
      // In every browser, and only when the keyboard comes: the user may scroll away after that.
      if (view.width !== full.width || view.height > full.height) {
        full = { width: view.width, height: view.height };
      }
      const wasOpen = isOpen;
      isOpen = view.height < full.height - SMALLEST;
      const { activeElement } = document;
      if (isOpen && !wasOpen && element.contains(activeElement)) {
        activeElement?.scrollIntoView({ block: "nearest" });
      }
    };
    fit();
    view.addEventListener("resize", fit);
    view.addEventListener("scroll", fit);
    return () => {
      view.removeEventListener("resize", fit);
      view.removeEventListener("scroll", fit);
    };
  }, []);
}
