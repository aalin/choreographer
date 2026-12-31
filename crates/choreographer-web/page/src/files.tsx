// The files of the project on its integration branch, a place of its own beside the plan: their tree
// or their columns, and above or beside them the one that is open.

import type { ComponentChildren, RefObject } from "preact";
import { Component } from "preact";
import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import * as code from "./changes.module.css";
import { drawCode, indentOf, PART, useParts } from "./changes";
import { Columns } from "./columns";
import { useCovered } from "./covered";
import { FileTree, ShortName } from "./file-tree";
import * as styles from "./files.module.css";
import { FoundFiles, SearchField } from "./found-files";
import { BackIcon, ColumnsIcon, TreeIcon } from "./icons";
import { useKeptScroll, useKeptState } from "./kept";
import { useKeyboard } from "./keyboard";
import * as keys from "./keys.module.css";
import { type FilesView, keepFilesView, knownFilesView } from "./known";
import { LimitsButton } from "./limits";
import { useMedia } from "./media";
import { Notice } from "./notice";
import * as titles from "./project.module.css";
import { useFile, useFileList } from "./reading-files";
import { goBeside, goOver, goTo, goUpTo, mayMove, type Route, type ViewName } from "./route";
import { RunButton } from "./run-button";
import { wordsIn } from "./search.ts";
import { FilesShape } from "./shapes";
import * as states from "./states.module.css";
import { COLORS, nameOf, type Status } from "./status";
import { columnsOf, parentOf } from "./tree.ts";
import type { CodeLine, FileContent, LimitWindow, OpenFile, Project, ProjectId, Section } from "./types";
import * as views from "./views.module.css";

/** There is room for columns side by side. */
const WIDE = "(min-width: 640px)";
/** Not a phone that is turned. */
const LARGE = `${WIDE} and (min-height: 501px)`;

/** An open folder in the tree, or an open file. */
export type FilesPlace = Pick<Route, "folder" | "file">;

type Props = {
  id: ProjectId;
  project: Project | undefined;
  place: FilesPlace;
  /** The user is here. Otherwise nothing is read. */
  isActive: boolean;
  /** How the plan is shown. */
  view: ViewName | undefined;
  limits: LimitWindow[] | undefined;
  status: Status;
  sections: Section[] | undefined;
};

export function FilesPage({ id, project, place, isActive, view, limits, status, sections }: Props) {
  const { folder, file: path } = place;
  const isCurrent = status[0] === "good";
  const isStopped = project?.state === "stopped";
  const canRead = isActive && isCurrent && !isStopped;
  const [list, listAgain] = useFileList(id, sections, canRead);
  const { files, hasNoBranch } = list;
  const [read, readAgain] = useFile(id, path, files?.commit, canRead);

  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  const tree = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const results = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const hasFile = path !== undefined && !isStopped;

  const [chosen, setChosen] = useState(knownFilesView);
  const isLarge = useMedia(LARGE);
  const isWide = useMedia(WIDE);
  const filesView = chosen ?? (isLarge ? "columns" : "tree");
  /** The user has just changed it, so the other one shows what is open. */
  const hasChanged = useRef(false);
  const choose = (next: FilesView) => {
    hasChanged.current = true;
    keepFilesView(next);
    setChosen(next);
  };
  const root = files?.root;
  const columns = useMemo(
    () => (root && filesView === "columns" && !isStopped ? columnsOf(root, folder, path) : undefined),
    [root, filesView, isStopped, folder, path],
  );
  /** The columns are side by side, and the file is beside them. */
  const isBeside = !!columns && isWide;
  const newest = useRef<HTMLDivElement>(null);
  const [text, setText] = useKeptState(`search ${id}`, () => "", true);
  const canSearch = !isStopped && !hasNoBranch;
  const isSearching = canSearch && wordsIn(text).length > 0;
  /** Also before the files are there, so that the results keep their element and their place. */
  const inColumns = !!columns || (isSearching && filesView === "columns");
  useKeyboard(page);
  /** The file is above all else. */
  const isAbove = hasFile && !isBeside;
  useCovered({
    page,
    title,
    list: isAbove ? content : isSearching ? results : columns ? newest : tree,
    scrolls: isAbove
      ? path
      : isSearching
        // No path begins like this.
        ? `//${inColumns ? "columns" : "tree"}`
        : columns ? `columns /${columns.at(-1)!.folder.path}` : "",
  });
  useKeptScroll(tree, `files ${id}`, undefined, true);
  useKeptScroll(results, `found ${id}`, undefined, true);

  const here = { project: id, isFiles: true, view } as const;
  const toTree = () => goUpTo({ ...here, folder: parentOf(path ?? "") });
  const old = isCurrent ? "" : states.old;
  const listProblem = list.problem && isCurrent && (
    <Problem text={`The files could not be read. ${list.problem}`} onAgain={listAgain} />
  );
  const leftOut = !!files && files.leftOut > 0 && (
    <p class={styles.hint}>
      {files.leftOut.toLocaleString("en")} more {files.leftOut === 1 ? "file is" : "files are"} not shown.
    </p>
  );
  const fileTitle = hasFile && <FileTitle name={read.file?.name ?? withoutHidden(path)} onBack={toTree} />;
  const filePart = hasFile && (
    <FilePart key={path} name={`file ${id} ${path}`} {...{ content, isActive, isBeside }} old={isBeside ? "" : old}>
      {!isBeside && listProblem}
      {!list.problem && read.problem && isCurrent && (
        <Problem text={`This file could not be read. ${read.problem}`} onAgain={readAgain} />
      )}
      {hasNoBranch
        ? <p class={styles.hint}>The files appear here after the first merged work.</p>
        : read.file
          ? <Content file={read.file} onBack={toTree} />
          : !read.problem && !list.problem && <FilesShape />}
    </FilePart>
  );
  /** The result that the tab key stops at. */
  const result = () => results.current?.querySelector<HTMLElement>('[tabindex="0"]');
  const resultsPart = isSearching && (
    <div ref={results} class={`${styles.list} ${styles.results} ${inColumns ? "" : old}`} inert={isAbove}>
      {listProblem}
      {files && (
        <FoundFiles
          {...{ text, field, isActive }}
          files={files.all}
          leftOut={files.leftOut}
          scroller={results}
          file={path}
          // The same as in the folders that it replaces.
          onFile={(file) => (inColumns ? goBeside : goTo)({ ...here, file })}
          onClear={() => setText("")}
        />
      )}
      {!files && !list.problem && <FilesShape />}
    </div>
  );
  return (
    <main ref={page} class={`${styles.page} ${isBeside ? styles.wide : ""}`}>
      <header ref={title} class={`${titles.title} ${styles.title}`}>
        <h1>Files</h1>
        <div class={titles.limits}>
          <LimitsButton windows={limits} place={{ ...here, ...place }} isCurrent={isCurrent} />
        </div>
        <p class={`${titles.state} ${COLORS.quiet}`}>
          {project && status[0] !== "quiet" ? nameOf(project) : status[1]}
        </p>
        {project && (isStopped || project.state === "paused") && (
          <RunButton project={project} isCurrent={isCurrent} />
        )}
        <div class={titles.notice}><Notice status={status} /></div>
        {!isStopped && <div class={titles.views}><FilesSwitch view={filesView} onChoose={choose} /></div>}
        {canSearch && !isAbove && (
          <SearchField
            {...{ field, text }}
            onChange={setText}
            onDown={() => result()?.focus()}
            onEnter={() => result()?.click()}
          />
        )}
        {!isBeside && fileTitle}
      </header>
      <div class={styles.middle}>
        {inColumns ? (
          <div class={`${isBeside ? styles.beside : ""} ${old}`}>
            {columns && (
              <Columns
                {...{ columns, newest }}
                isActive={isActive && !isSearching}
                project={id}
                file={path}
                isWide={isBeside}
                isCovered={isAbove || isSearching}
                onFolder={(folder) => goBeside({ ...here, folder })}
                onFile={(file) => goBeside({ ...here, file })}
                before={listProblem}
                after={leftOut}
              />
            )}
            {resultsPart}
            {isBeside && hasFile && <div class={styles.pane}>{fileTitle}{filePart}</div>}
          </div>
        ) : (
          <div ref={tree} class={`${styles.list} ${old}`} inert={hasFile || isSearching}>
            {isStopped && <p class={styles.hint}>This project is stopped. Start it to see its files.</p>}
            {!isStopped && listProblem}
            {!isStopped && hasNoBranch && <p class={styles.hint}>The files appear here after the first merged work.</p>}
            {!isStopped && files && (
              <>
                <FileTree
                  folder={folder}
                  isActive={isActive && !isSearching}
                  project={id}
                  root={files.root}
                  scroller={tree}
                  file={path}
                  isInstead={hasChanged.current}
                  onFolder={(folder) => goOver({ ...here, folder })}
                  onFile={(file) => goTo({ ...here, file })}
                />
                {leftOut}
              </>
            )}
            {!isStopped && !files && !hasNoBranch && !list.problem && <FilesShape />}
          </div>
        )}
        {!inColumns && resultsPart}
        {!isBeside && filePart}
      </div>
    </main>
  );
}

/** Until the server has said how the name is shown. */
const withoutHidden = (path: string) => path.replace(/\p{C}/gu, "\ufffd");

const VIEWS = [["tree", "Tree", TreeIcon], ["columns", "Columns", ColumnsIcon]] as const;

/** It looks like the switch of the plan. */
function FilesSwitch({ view, onChoose }: { view: FilesView; onChoose: (view: FilesView) => void }) {
  return (
    <div class={views.switch} role="group" aria-label="Views">
      {VIEWS.map(([one, name, ViewIcon]) => (
        <button key={one} class={views.link} type="button" aria-pressed={one === view} onClick={() => onChoose(one)}>
          <ViewIcon />{name}
        </button>
      ))}
    </div>
  );
}

function FileTitle({ name, onBack }: { name: string; onBack: () => void }) {
  const folder = parentOf(name);
  return (
    <div class={styles.file}>
      <button class={styles.back} type="button" aria-label="Back to all files" onClick={onBack}><BackIcon /></button>
      <div class={`can-select ${styles.names}`}>
        <h2>{name.slice(folder ? folder.length + 1 : 0)}</h2>
        {folder && <p class={COLORS.quiet}><ShortName name={folder} /></p>}
      </div>
    </div>
  );
}

function Problem({ text, onAgain }: { text: string; onAgain: () => void }) {
  return (
    <div class={styles.problem}>
      <p class={`can-select ${COLORS.bad}`} role="alert">{text}</p>
      <button class={keys.key} type="button" onClick={onAgain}>Try again</button>
    </div>
  );
}

type PartProps = {
  /** Under which its place is kept. */
  name: string;
  content: RefObject<HTMLDivElement | null>;
  isActive: boolean;
  /** It is beside the columns, which keep the keyboard. */
  isBeside: boolean;
  old: string;
  children: ComponentChildren;
};

/** What scrolls while a file is open. */
function FilePart({ name, content, isActive, isBeside, old, children }: PartProps) {
  const [comes] = useState(() => isActive && mayMove());
  useKeptScroll(content, name);
  // The keyboard scrolls it at once, and screen readers go on here.
  useLayoutEffect(() => {
    if (isActive && !isBeside && !document.activeElement?.closest("nav, dialog")) content.current!.focus({ preventScroll: true });
  }, []);
  return (
    <div ref={content} class={`${styles.list} ${styles.content} ${comes ? styles.coming : ""} ${old}`} tabIndex={isBeside ? 0 : -1}>
      {children}
    </div>
  );
}

const KB = 1_000;

/** Such as "12.3 kB". */
function sizeOf(bytes: number): string {
  if (bytes < KB) return `${bytes} ${bytes === 1 ? "byte" : "bytes"}`;
  const [size, unit] = bytes < KB * KB ? [bytes / KB, "kB"] : [bytes / KB / KB, "MB"];
  return `${size.toLocaleString("en", { maximumFractionDigits: 1 })} ${unit}`;
}

function Content({ file: { content, size }, onBack }: { file: OpenFile; onBack: () => void }) {
  if (content.type === "text" && content.lines.length > 0) return <CodeLines lines={content.lines} />;
  return (
    <div class={styles.about}>
      <p>{sentenceOf(content)}</p>
      {size !== null && content.type !== "text" && <p class={COLORS.quiet}>{sizeOf(size)}</p>}
      {content.type === "missing" && (
        <button class={keys.key} type="button" onClick={onBack}>Show all files</button>
      )}
    </div>
  );
}

function sentenceOf(content: FileContent): ComponentChildren {
  switch (content.type) {
    case "text":
      return "This file is empty.";
    case "image":
      return "Images cannot be shown yet.";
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

function CodeLines({ lines }: { lines: CodeLine[] }) {
  const { starts, end, isComplete } = useParts(lines.length);
  return (
    <div class={`${code.lines} ${styles.lines}`} style={{ "--digits": Math.max(2, `${lines.length}`.length) }}>
      {starts.map((start) => <CodePart key={start} lines={lines} start={start} />)}
      {!isComplete && <div ref={end} class={code.end}>More lines follow...</div>}
    </div>
  );
}

type CodeProps = { lines: CodeLine[]; start: number };

class CodePart extends Component<CodeProps> {
  shouldComponentUpdate({ lines }: CodeProps): boolean {
    return lines !== this.props.lines;
  }

  render({ lines, start }: CodeProps) {
    return (
      <div class={code.part}>
        {lines.slice(start, start + PART).map(({ text, looks }, index) => {
          const number = start + index + 1;
          return (
            <div key={number} class={styles.line} data-line={number}>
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
