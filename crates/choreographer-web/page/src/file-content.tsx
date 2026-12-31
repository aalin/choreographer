// What is in the file that is open: code, a text in Markdown, a picture, or why it cannot be shown.

import type { ComponentChildren } from "preact";
import { Component } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import * as code from "./changes.module.css";
import { drawCode, indentOf, PART, useParts, usePresses } from "./changes";
import * as styles from "./file-content.module.css";
import { type FilePlace, FilePicture, nameIn } from "./file-picture";
import * as files from "./files.module.css";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { Markdown } from "./markdown";
import type { ViewName } from "./route";
import { COLORS } from "./status";
import type { CodeLine, FileContent as Content, OpenFile, ProjectId } from "./types";
import * as views from "./views.module.css";

const KB = 1_000;

/** Such as "12.3 kB". */
function sizeOf(bytes: number): string {
  if (bytes < KB) return `${bytes} ${bytes === 1 ? "byte" : "bytes"}`;
  const [size, unit] = bytes < KB * KB ? [bytes / KB, "kB"] : [bytes / KB / KB, "MB"];
  return `${size.toLocaleString("en", { maximumFractionDigits: 1 })} ${unit}`;
}

type Props = {
  project: ProjectId;
  path: string;
  /** How the plan is shown. */
  view: ViewName | undefined;
  file: OpenFile;
  onBack: () => void;
  /** Asks the planner about this line. */
  onAsk: (line: number) => void;
};

export function FileContent({ project, path, view, file, onBack, onAsk }: Props) {
  const { content, size, commit } = file;
  /** Nothing until the user has chosen. */
  const [chosen, choose] = useKeptState<boolean | null>(`source ${project} ${path}`, () => null, true);
  const here = { project, path, view, commit };
  if (content.type === "text" && content.lines.length > 0) {
    const { lines, drawn } = content;
    if (!drawn) return <CodeLines {...{ lines, onAsk }} />;
    const isMarkdown = drawn.type === "markdown";
    const isSource = chosen ?? !isMarkdown;
    const button = (name: string, isForSource: boolean) => (
      <button
        class={views.link}
        type="button"
        aria-pressed={isSource === isForSource}
        onClick={() => choose(isForSource)}
      >
        {name}
      </button>
    );
    return (
      <>
        <div class={`${views.switch} ${styles.choice}`} role="group" aria-label="How to show this file">
          {isMarkdown ? button("Formatted", false) : button("Picture", false)}
          {button("Source", true)}
        </div>
        {isSource
          ? <CodeLines {...{ lines, onAsk }} />
          : drawn.type === "markdown"
            ? <div class={styles.document}><Markdown blocks={drawn.blocks} file={here} /></div>
            : <WholePicture here={here} size={size} />}
      </>
    );
  }
  if (content.type === "image") return <WholePicture here={here} size={size} />;
  return (
    <div class={files.about}>
      <p>{sentenceOf(content)}</p>
      {size !== null && content.type !== "text" && <p class={COLORS.quiet}>{sizeOf(size)}</p>}
      {content.type === "missing" && (
        <button class={keys.key} type="button" onClick={onBack}>Show all files</button>
      )}
    </div>
  );
}

function WholePicture({ here, size }: { here: FilePlace; size: number | null }) {
  return (
    <div class={styles.picture}>
      <FilePicture here={here} path={here.path} name={nameIn(here.path)} />
      {size !== null && <p class={COLORS.quiet}>{sizeOf(size)}</p>}
    </div>
  );
}

function sentenceOf(content: Exclude<Content, { type: "image" }>): ComponentChildren {
  switch (content.type) {
    case "text":
      return "This file is empty.";
    case "too_large":
      return "This file is too large to show.";
    case "binary":
      return "This file is neither text nor an image.";
    case "link":
      return <>This is a symbolic link to <code>{content.target}</code>.</>;
    case "submodule":
      return <>This is a submodule at the commit <code>{content.commit}</code>.</>;
    case "missing":
      return "This file is not on the branch choreographer/integration, or not any more.";
  }
}

type LinesProps = { lines: CodeLine[]; onAsk: (line: number) => void };

function CodeLines({ lines, onAsk }: LinesProps) {
  const { starts, end, isComplete } = useParts(lines.length);
  const all = useRef<HTMLDivElement>(null);
  const [chosen, choose] = useState<{ number: number; text: string }>();
  // After a merge, another line can have this number.
  const marked = chosen && lines[chosen.number - 1]?.text === chosen.text ? chosen.number : undefined;
  const presses = usePresses((target) => {
    const line = target instanceof Element ? target.closest<HTMLElement>("[data-line]") : null;
    const number = Number(line?.dataset.line);
    choose(line && number !== marked ? { number, text: lines[number - 1]!.text } : undefined);
  });
  useLayoutEffect(() => {
    if (marked === undefined) return;
    // Not behind the button.
    all.current!.querySelector(`[data-line="${marked}"]`)?.scrollIntoView({ block: "nearest" });
  }, [marked]);
  useEffect(() => {
    if (marked === undefined) return;
    const leave = ({ target }: MouseEvent) => {
      if (!all.current!.contains(target as Node)) choose(undefined);
    };
    document.addEventListener("click", leave);
    return () => document.removeEventListener("click", leave);
  }, [marked]);
  return (
    <div ref={all}>
      <div
        class={`${code.lines} ${files.lines}`}
        style={{ "--digits": Math.max(2, `${lines.length}`.length) }}
        data-file
        {...presses}
      >
        {starts.map((start) => (
          <CodePart
            key={start}
            {...{ lines, start }}
            marked={marked !== undefined && marked > start && marked <= start + PART ? marked : undefined}
          />
        ))}
        {!isComplete && <div ref={end} class={code.end}>More lines follow...</div>}
      </div>
      {marked !== undefined && (
        <button
          class={styles.ask}
          type="button"
          onClick={() => {
            choose(undefined);
            onAsk(marked);
          }}
        >
          Ask the planner about line {marked}
        </button>
      )}
    </div>
  );
}

type CodeProps = {
  lines: CodeLine[];
  start: number;
  /** The number of the line that is chosen, if it is in this part. */
  marked: number | undefined;
};

class CodePart extends Component<CodeProps> {
  shouldComponentUpdate({ lines, marked }: CodeProps): boolean {
    return lines !== this.props.lines || marked !== this.props.marked;
  }

  render({ lines, start, marked }: CodeProps) {
    return (
      <div class={code.part}>
        {lines.slice(start, start + PART).map(({ text, looks }, index) => {
          const number = start + index + 1;
          return (
            <div
              key={number}
              class={files.line}
              role="button"
              // The tab key stops here until another line had the focus.
              tabIndex={number === 1 ? 0 : -1}
              aria-pressed={number === marked}
              data-line={number}
            >
              <span class={code.at}>{number}</span>
              {/* Without the break, an empty line would be missing in a copy. */}
              <span class={`can-select ${code.code}`} style={indentOf(text)}>
                {text === "" ? <br /> : looks ? drawCode(text, looks) : text}
              </span>
            </div>
          );
        })}
      </div>
    );
  }
}
