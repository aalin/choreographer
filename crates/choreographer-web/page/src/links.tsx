// Links to other parts of the page.

import type { ComponentChildren } from "preact";
import { addressOf, goOver, goTo, type Route } from "./route";

type Props = {
  to: Route;
  class: string;
  /** It comes in the place of what is shown now, so going back leaves both. */
  isBeside?: boolean;
  children: ComponentChildren;
};

/** To something below what is shown now. */
export function PageLink({ to, class: name, isBeside, children }: Props) {
  const open = (event: Event) => {
    event.preventDefault();
    (isBeside ? goOver : goTo)(to);
  };
  return <a class={name} href={addressOf(to)} onClick={open}>{children}</a>;
}
