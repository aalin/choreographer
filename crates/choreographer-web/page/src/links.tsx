// Links to other parts of the page.

import type { ComponentChildren } from "preact";
import { addressOf, goTo, goUpTo, type Route } from "./route";

type Props = {
  to: Route;
  class: string;
  /** Before it goes there, with the link. */
  onOpen?: (link: HTMLElement) => void;
  children: ComponentChildren;
};

/** To something below what is shown now. */
export function PageLink({ to, class: name, onOpen, children }: Props) {
  const open = (event: MouseEvent & { currentTarget: HTMLElement }) => {
    event.preventDefault();
    onOpen?.(event.currentTarget);
    goTo(to);
  };
  return <a class={name} href={addressOf(to)} onClick={open}>{children}</a>;
}

/** To what is above. */
export function BackLink({ to, class: name, children }: Omit<Props, "onOpen">) {
  const open = (event: Event) => {
    event.preventDefault();
    goUpTo(to);
  };
  return <a class={name} href={addressOf(to)} onClick={open}>{children}</a>;
}
