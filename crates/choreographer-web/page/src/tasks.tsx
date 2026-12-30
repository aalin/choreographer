import { COLORS, colorOf } from "./status";
import * as styles from "./tasks.module.css";
import type { Item, Section } from "./types";

/** All tasks below their milestones, and other work. */
export function Tasks({ sections }: { sections: Section[] }) {
  if (sections.length === 0) return <p class={COLORS.quiet}>There are no tasks yet.</p>;
  return (
    <>
      {sections.map(({ key, title, open, finished }) => (
        <section key={key} class={styles.section}>
          <h2>{title}</h2>
          <Items items={open} />
          {finished.length > 0 && (
            // The browser keeps it open, because nothing here sets `open`.
            <details>
              <summary class={styles.finished}>{finished.length} finished</summary>
              <Items items={finished} />
            </details>
          )}
        </section>
      ))}
    </>
  );
}

function Items({ items }: { items: Item[] }) {
  return (
    <ul class={styles.list}>
      {items.map((item) => (
        <li key={item.task ?? `work ${item.work}`} class={styles.item}>
          <p class={styles.title}>
            {item.task !== null && <span class={styles.number}>{item.task} </span>}
            {item.title}
          </p>
          <p class={`${styles.state} ${colorOf(item.symbol)}`}>{item.symbol} {item.words}</p>
        </li>
      ))}
    </ul>
  );
}
