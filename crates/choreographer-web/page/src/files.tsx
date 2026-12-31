// The files of the project on its integration branch, a place of its own beside the plan: their tree
// or their columns, and above or beside them the one that is open.

import type { ComponentChildren, RefObject } from "preact";
import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { Bar } from "./bar";
import * as bars from "./bar.module.css";
import { Columns } from "./columns";
import { useCovered } from "./covered";
import { FileContent } from "./file-content";
import { nameIn } from "./file-picture";
import { FileTree, ShortName } from "./file-tree";
import * as styles from "./files.module.css";
import { FoundFiles, SearchField } from "./found-files";
import { BackIcon, ColumnsIcon, CommentIcon, TreeIcon } from "./icons";
import { useKeptScroll, useKeptState } from "./kept";
import { useKeyboard } from "./keyboard";
import * as keys from "./keys.module.css";
import { type FilesView, keepFilesView, knownFilesView } from "./known";
import { LimitsButton } from "./limits";
import { useMedia } from "./media";
import { outboxOf } from "./outbox";
import { type ListRead, useFile } from "./reading-files";
import {
  cameFrom,
  type FilesPlace,
  goAside,
  goBeside,
  goOver,
  goTo,
  goUpTo,
  mayMove,
  openings,
  type ViewName,
} from "./route";
import { wordsIn } from "./search.ts";
import { FilesShape } from "./shapes";
import * as states from "./states.module.css";
import { COLORS, nameOf, type Status } from "./status";
import { columnsOf, parentOf } from "./tree.ts";
import type { LimitWindow, Project, ProjectId } from "./types";
import * as views from "./views.module.css";

/** There is room for columns side by side. */
const WIDE = "(min-width: 640px)";
/** Not a phone that is turned. */
const LARGE = `${WIDE} and (min-height: 501px)`;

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
  list: ListRead;
  onListAgain: () => void;
};

export function FilesPage({ id, project, place, isActive, view, limits, status, list, onListAgain }: Props) {
  const { folder, file: path, line, lastLine, isFromReview } = place;
  const isCurrent = status[0] === "good";
  const isStopped = project?.state === "stopped";
  const canRead = isActive && isCurrent && !isStopped;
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
  /** Each link to a file or to a line of it shows it anew. */
  const opened = `${path}:${line ?? ""}-${lastLine ?? ""} ${openings}`;
  /** The file is above all else. */
  const isAbove = hasFile && !isBeside;
  useCovered({
    page,
    title,
    list: isAbove ? content : isSearching ? results : columns ? newest : tree,
    scrolls: isAbove
      ? opened
      : isSearching
        // No path begins like this.
        ? `//${inColumns ? "columns" : "tree"}`
        : columns ? `columns /${columns.at(-1)!.folder.path}` : "",
  });
  useKeptScroll(tree, `files ${id}`, undefined, true);
  useKeptScroll(results, `found ${id}`, undefined, true);

  const here = { project: id, isFiles: true, view } as const;
  const itsFolder = { ...here, folder: parentOf(path ?? "") };
  const from = cameFrom();
  /** Puts the open file, or a line of it, into the message to the planner. */
  const askAbout = (line?: number) => {
    outboxOf(id).mention(line === undefined ? path! : `${path}:${line}`);
    goAside({ project: id, isPlanner: true, view });
  };
  const old = isCurrent ? "" : states.old;
  const listProblem = list.problem && isCurrent && (
    <Problem text={`The files could not be read. ${list.problem}`} onAgain={onListAgain} />
  );
  const leftOut = !!files && files.leftOut > 0 && (
    <p class={styles.hint}>
      {files.leftOut.toLocaleString("en")} more {files.leftOut === 1 ? "file is" : "files are"} not shown.
    </p>
  );
  /** Until the server has said how the name is shown, without what is hidden. */
  const fileName = path === undefined ? "" : read.file?.name ?? path.replace(/\p{C}/gu, "\ufffd");
  const [name, above] = [nameIn(fileName), parentOf(fileName)];
  const back = { label: from ? `Back to the ${from}` : "Back to all files", onBack: () => goUpTo(itsFolder) };
  /** Nothing if there is no such file. */
  const onAsk = hasNoBranch || read.file?.content.type === "missing" ? undefined : () => askAbout();
  const note = isFromReview && <p class={COLORS.quiet}>Only merged work, without the changes under review.</p>;
  const filePart = hasFile && (
    <FilePart key={opened} name={`file ${id} ${path}`} line={line} {...{ content, isActive, isBeside }} old={isBeside ? "" : old}>
      {!isBeside && listProblem}
      {!list.problem && read.problem && isCurrent && (
        <Problem text={`This file could not be read. ${read.problem}`} onAgain={readAgain} />
      )}
      {hasNoBranch
        ? <p class={styles.hint}>The files appear here after the first merged work.</p>
        : read.file
          ? (
            <FileContent
              {...{ path, line, lastLine, isFromReview, view }}
              project={id}
              file={read.file}
              onBack={() => (from ? goBeside : goUpTo)(itsFolder)}
              onAsk={askAbout}
            />
          )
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
      <Bar
        bar={title}
        title={isAbove ? name : "Files"}
        canSelect={isAbove}
        state={isAbove && above ? <ShortName name={above} /> : project ? nameOf(project) : status[1]}
        status={status}
        back={isAbove ? back : undefined}
        own={isAbove && onAsk ? { label: "Ask the planner", Icon: CommentIcon, onPress: onAsk } : undefined}
        runs={isStopped || project?.state === "paused" ? project : undefined}
        limits={<LimitsButton windows={limits} place={{ ...here, ...place }} isCurrent={isCurrent} />}
        behind={isBeside ? "always" : "scrolls"}
      >
        {isAbove ? note : !isStopped && (
          <div class={`${styles.tools} ${canSearch ? styles.withField : ""}`}>
            <FilesSwitch view={filesView} onChoose={choose} />
            {canSearch && (
              <SearchField
                {...{ field, text }}
                onChange={setText}
                onDown={() => result()?.focus()}
                onEnter={() => result()?.click()}
              />
            )}
          </div>
        )}
      </Bar>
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
            {isBeside && hasFile && (
              <div class={styles.pane}>
                <FileTitle {...{ name, above, onAsk, ...back }}>{note}</FileTitle>
                {filePart}
              </div>
            )}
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

const VIEWS = [["tree", "Tree", TreeIcon], ["columns", "Columns", ColumnsIcon]] as const;

/** It looks like the switch of the plan. */
function FilesSwitch({ view, onChoose }: { view: FilesView; onChoose: (view: FilesView) => void }) {
  return (
    <div class={views.switch} role="group" aria-label="Views">
      {VIEWS.map(([one, name, ViewIcon]) => (
        <button key={one} class={views.link} type="button" aria-pressed={one === view} aria-label={name} title={name} onClick={() => onChoose(one)}>
          <ViewIcon /><span class={styles.word}>{name}</span>
        </button>
      ))}
    </div>
  );
}

type TitleProps = {
  name: string;
  above: string | undefined;
  /** Where the arrow leads. */
  label: string;
  onBack: () => void;
  onAsk: (() => void) | undefined;
  children: ComponentChildren;
};

/** Of the file beside the columns. Everywhere else, it is in the bar. */
function FileTitle({ name, above, label, onBack, onAsk, children }: TitleProps) {
  return (
    <div class={styles.file}>
      <button class={bars.back} type="button" aria-label={label} onClick={onBack}><BackIcon /></button>
      <div class={`can-select ${styles.names}`}>
        <h2>{name}</h2>
        {above && <p class={COLORS.quiet}><ShortName name={above} /></p>}
        {children}
      </div>
      {onAsk && <button class={styles.ask} type="button" onClick={onAsk}>Ask the planner</button>}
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
  /** It begins there, and not where the user has left the file. */
  line: number | undefined;
  content: RefObject<HTMLDivElement | null>;
  isActive: boolean;
  /** It is beside the columns, which keep the keyboard. */
  isBeside: boolean;
  old: string;
  children: ComponentChildren;
};

/** What scrolls while a file is open. */
function FilePart({ name, line, content, isActive, isBeside, old, children }: PartProps) {
  const [comes] = useState(() => isActive && mayMove());
  // Also while a link in it has led to another file.
  useKeptScroll(content, line === undefined ? name : `${name}:${line}`, undefined, line === undefined);
  // The keyboard scrolls it at once, and screen readers go on here.
  useLayoutEffect(() => {
    if (isActive && !isBeside && !document.activeElement?.closest("nav, dialog")) content.current!.focus({ preventScroll: true });
  }, []);
  return (
    <div ref={content} data-files class={`${styles.list} ${styles.content} ${comes ? styles.coming : ""} ${old}`} tabIndex={isBeside ? 0 : -1}>
      {children}
    </div>
  );
}
