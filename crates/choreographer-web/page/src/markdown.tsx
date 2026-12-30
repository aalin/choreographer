import * as styles from "./markdown.module.css";
import type { Block, Inline } from "./types";

/** A text in Markdown, which the server has parsed. */
export function Markdown({ blocks }: { blocks: Block[] }) {
  return <div class={styles.markdown}>{blocks.map(drawBlock)}</div>;
}

// The parts of a text never move, so their places are good keys.
function drawBlock(block: Block, key: number) {
  switch (block.type) {
    case "paragraph":
      return <p key={key} class={styles.text}>{block.content.map(drawInline)}</p>;
    case "heading": {
      // The page has its own headings above these.
      const Heading = block.level <= 2 ? "h3" : "h4";
      return <Heading key={key} class={styles.heading}>{block.content.map(drawInline)}</Heading>;
    }
    case "code":
      // The keyboard can scroll it only with the focus.
      return <pre key={key} class={styles.wide} tabIndex={0}><code>{block.text}</code></pre>;
    case "quote":
      return <blockquote key={key} class={styles.quote}>{block.blocks.map(drawBlock)}</blockquote>;
    case "list": {
      const List = block.items.some((item) => item.number !== null) ? "ol" : "ul";
      return (
        <List key={key} class={styles.list}>
          {block.items.map((item, index) => (
            <li key={index} value={item.number ?? undefined}>{item.blocks.map(drawBlock)}</li>
          ))}
        </List>
      );
    }
    case "table":
      return (
        <div key={key} class={styles.wide} tabIndex={0}>
          <table class={styles.table}>
            <thead>
              <tr>{block.head.map((cell, index) => <th key={index}>{cell.map(drawInline)}</th>)}</tr>
            </thead>
            <tbody>
              {block.rows.map((row, index) => (
                <tr key={index}>
                  {row.map((cell, index) => <td key={index}>{cell.map(drawInline)}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "rule":
      return <hr key={key} class={styles.rule} />;
  }
}

function drawInline(inline: Inline, key: number) {
  switch (inline.type) {
    case "text":
      return inline.text;
    case "code":
      return <code key={key} class={styles.code}>{inline.text}</code>;
    case "emphasis":
      return <em key={key}>{inline.content.map(drawInline)}</em>;
    case "strong":
      return <strong key={key}>{inline.content.map(drawInline)}</strong>;
    case "strikethrough":
      return <s key={key}>{inline.content.map(drawInline)}</s>;
    case "link":
      // The server lets only web addresses through.
      return (
        <a key={key} class={styles.link} href={inline.address} target="_blank" rel="noreferrer">
          {inline.content.map(drawInline)}
        </a>
      );
  }
}
