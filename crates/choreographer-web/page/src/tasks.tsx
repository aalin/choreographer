import { Disc } from "./disc";
import { COLORS, colorOf } from "./status";
import * as styles from "./tasks.module.css";
import type { Item, Section } from "./types";

/** All tasks below their milestones, and other work. */
export function Tasks({ sections }: { sections: Section[] }) {
  if (sections.length === 0) {
    return <p class={`${styles.none} ${COLORS.quiet}`}>There are no tasks yet.</p>;
  }
  return (
    <>
      {sections.map(({ key, title, open, finished }) => (
        <section key={key} class={styles.section}>
          <div class={styles.plate}>
            <h2>{title}</h2>
            <span>{finished.length} of {finished.length + open.length} done</span>
          </div>
          {finished.length > 0 && (
            // The browser keeps it open, because nothing here sets `open`.
            <details>
              <summary class={styles.finished}><Disc symbol="✓" />{finished.length} finished</summary>
              <Items items={finished} />
            </details>
          )}
          <Items items={open} />
        </section>
      ))}
    </>
  );
}

function Items({ items }: { items: Item[] }) {
  return (
    <ul>
      {items.map((item) => (
        <li key={item.task ?? `work ${item.work}`} class={styles.item}>
          <Disc symbol={item.symbol} />
          <div>
            <p class={styles.title}>
              {item.task !== null && <span class={styles.number}>{item.task} </span>}
              {item.title}
            </p>
            <p class={`${styles.state} ${colorOf(item.symbol)}`}>{item.words}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}
