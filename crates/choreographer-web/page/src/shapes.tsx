// The shape of a page of which nothing is known yet. The words above it say that it connects.

import * as styles from "./shapes.module.css";

export function CardShape() {
  return (
    <div class={styles.card}>
      <div class={styles.line} />
      <div class={styles.line} />
    </div>
  );
}

export function TasksShape() {
  return (
    <div aria-hidden="true">
      <div class={`${styles.line} ${styles.agent}`} />
      <div class={styles.plate} />
      <div class={styles.items}>{[1, 2, 3, 4].map((key) => <ItemShape key={key} />)}</div>
    </div>
  );
}

function ItemShape() {
  return (
    <div class={styles.item}>
      <div class={styles.disc} />
      <div>
        <div class={styles.line} />
        <div class={styles.line} />
      </div>
    </div>
  );
}

export function NeedsShape() {
  return <div class={`${styles.line} ${styles.needs}`} aria-hidden="true" />;
}

export function TalkShape() {
  return (
    <div class={styles.talk} aria-hidden="true">
      {[1, 2, 3].map((key) => (
        <div key={key} class={styles.bubble}>
          <div class={styles.line} />
          <div class={styles.line} />
        </div>
      ))}
    </div>
  );
}
