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
  /** For screen readers, if its text is too short for them. */
  label?: string;
  /** Before it opens. */
  onOpen?: () => void;
  children: ComponentChildren;
};

/** To something below what is shown now. */
export function PageLink({ to, class: name, isBeside, isCurrent, label, onOpen, children }: Props) {
  const open = (event: Event) => {
    event.preventDefault();
    onOpen?.();
    (isBeside ? goBeside : goTo)(to);
  };
  return (
    <a class={name} href={addressOf(to)} aria-current={isCurrent ? "page" : undefined} aria-label={label} onClick={open}>
      {children}
    </a>
  );
}
