import * as styles from "./fold.module.css";
import { Markdown } from "./markdown";
import type { Block, Inline } from "./types";

/** A long text, closed at first. Its line says what is in it. */
export function Fold({ title, blocks }: { title: string; blocks: Block[] }) {
  return (
    // The browser keeps it open, because nothing here sets `open`.
    <details class={styles.fold}>
      <summary>
        <span class={styles.title}>{title}</span>
        <span class={styles.about}>{contentOf(blocks)}</span>
      </summary>
      <div class={styles.text}><Markdown blocks={blocks} /></div>
    </details>
  );
}

/** The headings of a text, or else how it begins. */
function contentOf(blocks: Block[]): string {
  const headings = blocks.flatMap((block) => (block.type === "heading" ? [textOf(block.content)] : []));
  return headings.length > 0 ? headings.join(" · ") : beginningOf(blocks);
}

function beginningOf(blocks: Block[]): string {
  for (const block of blocks) {
    const text = firstText(block).trim();
    if (text) return text;
  }
  return "";
}

function firstText(block: Block): string {
  switch (block.type) {
    case "paragraph":
    case "heading":
      return textOf(block.content);
    case "code":
      return block.text;
    case "quote":
      return beginningOf(block.blocks);
    case "list":
      return beginningOf(block.items.flatMap((item) => item.blocks));
    case "table":
      return block.head.map(textOf).join(", ");
    case "rule":
      return "";
  }
}

function textOf(content: Inline[]): string {
  return content.map((one) => ("content" in one ? textOf(one.content) : "name" in one ? one.name : one.text)).join("");
}
