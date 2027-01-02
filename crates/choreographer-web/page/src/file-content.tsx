// What is in the file that is open: code, a text in Markdown, a picture, or why it cannot be shown.

import type { ComponentChildren } from "preact";
import { Component } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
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
  /** What a link has led to: a line, or the first and the last of several. */
  line: number | undefined;
  lastLine: number | undefined;
  isFromReview: true | undefined;
  file: OpenFile;
  onBack: () => void;
  /** Asks the planner about this line. */
  onAsk: (line: number) => void;
};

export function FileContent({ project, path, view, line, lastLine, isFromReview, file, onBack, onAsk }: Props) {
  const { content, size, commit } = file;
  /** Nothing until the user has chosen. */
  const [chosen, choose] = useKeptState<boolean | null>(
    // Only the source has lines, whatever was chosen for the whole file.
    `source ${project} ${path}${line === undefined ? "" : `:${line}`}`,
    () => null,
    line === undefined,
  );
  const here = { project, path, view, commit, line, lastLine, isFromReview };
  if (content.type === "text" && content.lines.length > 0) {
    const { lines, drawn } = content;
    const source = <CodeLines lines={lines} first={line} last={lastLine ?? line} onAsk={onAsk} />;
    if (!drawn) return source;
    const isMarkdown = drawn.type === "markdown";
    const isSource = chosen ?? (line !== undefined || !isMarkdown);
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
        <div class={`${views.switch} ${styles.choice}`} role="group" aria-label={texts.files.how_to_show.web}>
          {isMarkdown ? button(texts.files.formatted_button.web, false) : button(texts.files.picture_button.web, false)}
          {button(texts.files.source_button.web, true)}
        </div>
        {isSource
          ? source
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
        <button class={keys.key} type="button" onClick={onBack}>{texts.files.show_all_button.web}</button>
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
      return texts.files.empty_file.web;
    case "too_large":
      return texts.files.too_large.web;
    case "binary":
      return texts.files.binary.web;
    case "link":
      return <>This is a symbolic link to <code>{content.target}</code>.</>;
    case "submodule":
      return <>This is a submodule at the commit <code>{content.commit}</code>.</>;
    case "missing":
      return texts.files.missing.web;
  }
}

/** For so many, a line that was just shown is kept in the middle. */
const FRAMES = 5;

/** Puts a line into the middle of what scrolls. `scrollIntoView` would also move the places. */
function showLine(line: Element) {
  const list = line.closest("[data-files]")!;
  const [inner, outer] = [line.getBoundingClientRect(), list.getBoundingClientRect()];
  list.scrollTop += inner.top - outer.top - (outer.height - inner.height) / 2;
  return list;
}

type LinesProps = {
  lines: CodeLine[];
  /** These are marked, and the first is in view when they appear. */
  first: number | undefined;
  last: number | undefined;
  onAsk: (line: number) => void;
};

function CodeLines({ lines, first = NaN, last = NaN, onAsk }: LinesProps) {
  // The file can be shorter than when somebody wrote about it. Then it opens at its end.
  const goal = Math.min(first, lines.length);
  const { starts, end, isComplete } = useParts(lines.length, Math.ceil(goal / PART) || 1);
  const all = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const line = all.current!.querySelector(`[data-line="${goal}"]`);
    if (!line) return;
    const list = showLine(line);
    const { scrollTop } = list;
    // The parts near it have their real height only once they were drawn, which takes some frames.
    let left = FRAMES;
    const again = () => {
      // The place from before the page has loaded itself again comes first, see `kept.ts`.
      if (left === FRAMES && list.scrollTop !== scrollTop) return;
      showLine(line);
      left -= 1;
      if (left > 0) frame = requestAnimationFrame(again);
    };
    let frame = requestAnimationFrame(again);
    return () => cancelAnimationFrame(frame);
  }, []);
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
            {...(first <= start + PART && last > start ? { first, last } : NO_LINES)}
            marked={marked !== undefined && marked > start && marked <= start + PART ? marked : undefined}
          />
        ))}
        {!isComplete && <div ref={end} class={code.end}>{texts.files.more_lines.web}</div>}
      </div>
      {marked !== undefined && (
        <button
          class={`${keys.key} ${styles.ask}`}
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

const NO_LINES = { first: 0, last: 0 };

type CodeProps = {
  lines: CodeLine[];
  start: number;
  /** The lines that a link has led to, or `NO_LINES` if none is in this part. */
  first: number;
  last: number;
  /** The number of the line that is chosen, if it is in this part. */
  marked: number | undefined;
};

class CodePart extends Component<CodeProps> {
  shouldComponentUpdate({ lines, first, last, marked }: CodeProps): boolean {
    const now = this.props;
    return lines !== now.lines || first !== now.first || last !== now.last || marked !== now.marked;
  }

  render({ lines, start, first, last, marked }: CodeProps) {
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
              data-marked={number >= first && number <= last ? "" : undefined}
            >
              <span class={`${code.at} ${files.at}`}>{number}</span>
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
