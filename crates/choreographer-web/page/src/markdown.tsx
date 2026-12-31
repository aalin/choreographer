import type { ComponentChildren } from "preact";
import { CodeBlock } from "./code-block";
import { type FilePlace, FilePicture, routeOfPlace } from "./file-picture";
import * as styles from "./markdown.module.css";
import { PathCode, PathText } from "./path-link";
import { canHavePath } from "./paths.ts";
import { addressOf, cameFrom, goBeside, goOver } from "./route";
import type { Block, Inline } from "./types";

type Props = {
  blocks: Block[];
  /** The file that it is in. Only a file has links to others, headings with an ID and images. */
  file?: FilePlace;
};

/** A text in Markdown, which the server has parsed. */
export function Markdown({ blocks, file }: Props) {
  return <div class={`can-select ${styles.markdown}`} data-markdown>{drawBlocks(blocks, file)}</div>;
}

const drawBlocks = (blocks: Block[], file?: FilePlace) => blocks.map((block, key) => drawBlock(block, key, file));

// The parts of a text never move, so their places are good keys.
function drawBlock(block: Block, key: number, file?: FilePlace) {
  switch (block.type) {
    case "paragraph":
      return <p key={key} class={styles.text}>{drawInlines(block.content, file)}</p>;
    case "heading": {
      // The page has its own headings above these.
      const Heading = block.level <= 2 ? "h3" : "h4";
      // Those of a file can be long, so they show their level.
      const size = block.id === undefined ? "" : block.level === 1 ? styles.first : block.level === 2 ? styles.second : "";
      return (
        <Heading
          key={key}
          class={`${styles.heading} ${size}`}
          data-heading={block.id}
          tabIndex={block.id === undefined ? undefined : -1}
        >
          {drawInlines(block.content, file)}
        </Heading>
      );
    }
    case "code":
      return <CodeBlock key={key} text={block.text} />;
    case "quote":
      return <blockquote key={key} class={styles.quote}>{drawBlocks(block.blocks, file)}</blockquote>;
    case "list": {
      const List = block.items.some((item) => item.number !== null) ? "ol" : "ul";
      return (
        <List key={key} class={styles.list}>
          {block.items.map((item, index) => (
            <li key={index} value={item.number ?? undefined}>{drawBlocks(item.blocks, file)}</li>
          ))}
        </List>
      );
    }
    case "table":
      return (
        <div key={key} class={styles.wide} tabIndex={0}>
          <table class={styles.table}>
            <thead>
              <tr>{block.head.map((cell, index) => <th key={index}>{drawInlines(cell, file)}</th>)}</tr>
            </thead>
            <tbody>
              {block.rows.map((row, index) => (
                <tr key={index}>
                  {row.map((cell, index) => <td key={index}>{drawInlines(cell, file)}</td>)}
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

function drawInlines(inlines: Inline[], file?: FilePlace, isInLink = false): ComponentChildren[] {
  return inlines.map((inline, key) => drawInline(inline, key, file, isInLink));
}

function drawInline(inline: Inline, key: number, file?: FilePlace, isInLink = false): ComponentChildren {
  switch (inline.type) {
    case "text":
      // In a file, only what its author has made a link is one.
      return file || isInLink || !canHavePath(inline.text) ? inline.text : <PathText key={key} text={inline.text} />;
    case "code":
      return file || isInLink ? <code key={key}>{inline.text}</code> : <PathCode key={key} text={inline.text} />;
    case "emphasis":
      return <em key={key}>{drawInlines(inline.content, file, isInLink)}</em>;
    case "strong":
      return <strong key={key}>{drawInlines(inline.content, file, isInLink)}</strong>;
    case "strikethrough":
      return <s key={key}>{drawInlines(inline.content, file, isInLink)}</s>;
    case "link":
      // The server lets only web addresses through.
      return (
        <a key={key} class={styles.link} href={inline.address} target="_blank" rel="noreferrer">
          {drawInlines(inline.content, file, true)}
        </a>
      );
    case "file":
      if (!file) return drawInlines(inline.content);
      return <FileLink key={key} here={file} path={inline.path}>{drawInlines(inline.content, file, true)}</FileLink>;
    case "place":
      if (!file) return drawInlines(inline.content);
      return (
        <a
          key={key}
          class={styles.link}
          href={addressOf(routeOfPlace(file))}
          onClick={(event) => {
            event.preventDefault();
            const all = event.currentTarget.closest("[data-markdown]")!;
            const heading = all.querySelector<HTMLElement>(`[data-heading="${CSS.escape(inline.id)}"]`);
            heading?.scrollIntoView();
            heading?.focus({ preventScroll: true });
          }}
        >
          {drawInlines(inline.content, file, true)}
        </a>
      );
    case "picture":
      if (!file) return inline.name;
      return <FilePicture key={`${key} ${inline.path}`} here={file} path={inline.path} name={inline.name} isInLink={isInLink} />;
  }
}

/** To another file. It takes the place of this one, so that going back leads to its folder, or to the text that has led here. */
function FileLink({ here, path, children }: { here: FilePlace; path: string; children: ComponentChildren }) {
  const to = { ...routeOfPlace(here), file: path, line: undefined, lastLine: undefined };
  const open = (event: Event) => {
    event.preventDefault();
    (cameFrom() ? goOver : goBeside)(to);
  };
  return <a class={styles.link} href={addressOf(to)} onClick={open}>{children}</a>;
}
