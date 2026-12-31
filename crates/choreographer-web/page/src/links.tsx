// Links to other parts of the page.

import type { ComponentChildren } from "preact";
import { addressOf, goBeside, goTo, type Route } from "./route";

type Props = {
  to: Route;
  class: string;
  /** To another view of the plan, see `goBeside`. */
  isBeside?: boolean;
  /** It is shown now. */
  isCurrent?: boolean;
  children: ComponentChildren;
};

/** To something below what is shown now. */
export function PageLink({ to, class: name, isBeside, isCurrent, children }: Props) {
  const open = (event: Event) => {
    event.preventDefault();
    (isBeside ? goBeside : goTo)(to);
  };
  return (
    <a class={name} href={addressOf(to)} aria-current={isCurrent ? "page" : undefined} onClick={open}>{children}</a>
  );
}
