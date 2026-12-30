// Links to other parts of the page.

import type { ComponentChildren } from "preact";
import * as styles from "./links.module.css";
import { addressOf, goTo, goUpTo, type Route } from "./route";

type Props = { to: Route; class?: string; children: ComponentChildren };

/** To something below what is shown now. */
export function PageLink({ to, class: name, children }: Props) {
  const open = (event: Event) => {
    event.preventDefault();
    goTo(to);
  };
  return <a class={`${styles.link} ${name ?? ""}`} href={addressOf(to)} onClick={open}>{children}</a>;
}

/** To what is above. */
export function BackLink({ to, children }: Props) {
  const open = (event: Event) => {
    event.preventDefault();
    goUpTo(to);
  };
  return <a class={styles.back} href={addressOf(to)} onClick={open}>‹ {children}</a>;
}
