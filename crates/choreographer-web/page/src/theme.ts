// The color theme from the settings, as values for the variables in `base.css`. Without values, those
// of `base.css` count, which are the default theme.

import { keepTheme, knownTheme } from "./known";
import { Store } from "./store";
import type { Look, ProjectId, Theme } from "./types";

const dark = matchMedia("(prefers-color-scheme: dark)");
/** For the bars of the phone around the page: one for light and one for dark. */
const edges = [...document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')].map((element) => ({
  element,
  part: element.media.includes("dark") ? ("dark" as const) : ("light" as const),
  normal: element.content,
}));

/** Tells its listeners when the page has other colors. */
class Colors extends Store {
  private place: ProjectId | null = null;
  private set: string[] = [];

  constructor() {
    super();
    dark.addEventListener("change", () => this.show());
  }

  /**
   * The project that the user has arrived with. Before that, nothing changes. At the Inbox, its theme
   * is what this device has seen last, because nothing is connected to the project.
   */
  arrive(place: ProjectId | null) {
    this.place = place;
    this.show();
  }

  /** The server says which theme a project has, or those that name none. */
  hear(place: ProjectId | null, theme: Theme) {
    keepTheme(place, theme);
    if (place === this.place || place === null) this.show();
  }

  private show() {
    const theme = knownTheme(this.place);
    const look: Look | null | undefined = dark.matches ? theme?.dark : theme?.light;
    const { style } = document.documentElement;
    const names = Object.keys(look?.colors ?? {}).map((name) => `--${name}`);
    for (const name of this.set) if (!names.includes(name)) style.removeProperty(name);
    for (const [name, value] of Object.entries(look?.colors ?? {})) style.setProperty(`--${name}`, value);
    this.set = names;
    // Also for the colors that `base.css` mixes, and for what the browser draws.
    style.colorScheme = look ? (look.is_light ? "light" : "dark") : "";
    for (const { element, part, normal } of edges) element.content = theme?.[part]?.colors.ground ?? normal;
    this.changed();
  }
}

export const colors = new Colors();
