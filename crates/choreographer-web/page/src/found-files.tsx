// The search for files by their paths: its field, and the list of what it found, in the place of the
// folders.

import type { RefObject } from "preact";
import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { ICONS, ShortName, useNearRows, WORDS } from "./file-tree";
import * as styles from "./found-files.module.css";
import { CrossIcon, SearchIcon } from "./icons";
import { marksIn, type Range, search, type Searchable, searchableOf, wordsIn } from "./search.ts";
import type { ListedFile } from "./types";

/** The height of a result, in pixels and for larger texts. */
const LOWEST = 56;
const REMS = 3.5;

type FieldProps = {
  field: RefObject<HTMLInputElement | null>;
  text: string;
  onChange: (text: string) => void;
  /** To the results. */
  onDown: () => void;
  onEnter: () => void;
};

export function SearchField({ field, text, onChange, onDown, onEnter }: FieldProps) {
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "Escape") onChange("");
    else if (event.key === "ArrowDown") onDown();
    else if (event.key === "Enter") onEnter();
    else return;
    event.preventDefault();
  };
  return (
    <div class={styles.field}>
      <SearchIcon />
      <input
        ref={field}
        class={styles.input}
        type="text"
        role="searchbox"
        aria-label={texts.files.find_button.web}
        placeholder={texts.files.find_button.web}
        value={text}
        autocomplete="off"
        autocapitalize="none"
        autocorrect="off"
        spellcheck={false}
        enterkeyhint="go"
        onInput={(event) => onChange(event.currentTarget.value)}
        onKeyDown={onKeyDown}
      />
      {text !== "" && (
        <button
          class={styles.clear}
          type="button"
          aria-label={texts.files.clear_button.web}
          // The keyboard of a phone stays as it is: open or closed.
          onMouseDown={(event) => event.preventDefault()}
          onClick={(event) => {
            onChange("");
            // From a key. The button disappears, and the focus with it.
            if (event.detail === 0) field.current?.focus();
          }}
        >
          <CrossIcon />
        </button>
      )}
    </div>
  );
}

type Props = {
  files: ListedFile[];
  leftOut: number;
  text: string;
  field: RefObject<HTMLInputElement | null>;
  /** What scrolls. */
  scroller: RefObject<HTMLElement | null>;
  /** The one that is open above or beside the results. */
  file: string | undefined;
  isActive: boolean;
  onFile: (file: string) => void;
  onClear: () => void;
};

export function FoundFiles({ files, leftOut, text, field, scroller, file, isActive, onFile, onClear }: Props) {
  const searchable = useMemo(() => searchableOf(files), [files]);
  const words = useMemo(() => wordsIn(text), [text]);
  const found = useMemo(() => search(searchable, words), [searchable, words]);
  const all = useRef<HTMLDivElement>(null);
  /** The one that the tab key stops at, and Enter in the field opens. */
  const [stop, setStop] = useState({ key: "", getsFocus: false });
  const stopAt = Math.max(0, found.findIndex(({ key }) => key === stop.key));
  const { height, near } = useNearRows(scroller, all, found, stopAt, LOWEST, REMS);

  // Other results begin at their top. The first ones can be from before, with their place.
  const lastText = useRef(text);
  useLayoutEffect(() => {
    if (lastText.current === text) return;
    lastText.current = text;
    setStop({ key: "", getsFocus: false });
    scroller.current!.scrollTop = 0;
  }, [text]);

  // Back from a file, the keyboard and screen readers go on at its row.
  const lastFile = useRef(file);
  useLayoutEffect(() => {
    const last = lastFile.current;
    lastFile.current = file;
    if (last === undefined || file !== undefined) return;
    setStop({ key: last, getsFocus: isActive && document.activeElement === document.body });
  }, [file]);
  useLayoutEffect(() => {
    if (!stop.getsFocus) return;
    const row = all.current!.querySelector<HTMLElement>('[tabindex="0"]');
    row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: "nearest" });
  }, [stop]);

  const goTo = (index: number) => {
    const next = found[index];
    if (next) setStop({ key: next.key, getsFocus: true });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "ArrowDown") goTo(stopAt + 1);
    else if (event.key === "ArrowUp" && stopAt === 0) field.current?.focus();
    else if (event.key === "ArrowUp") goTo(stopAt - 1);
    else if (event.key === "Home") goTo(0);
    else if (event.key === "End") goTo(found.length - 1);
    else if (event.key === "Escape") {
      field.current?.focus();
      onClear();
    } else return;
    event.preventDefault();
  };

  return (
    <>
      <div
        ref={all}
        class={styles.found}
        role="list"
        aria-label={texts.files.found.web}
        style={{ height: `${found.length * height}px` }}
        onKeyDown={onKeyDown}
      >
        {near.map(({ row, at }) => (
          <div key={row.key} role="listitem" aria-posinset={at + 1} aria-setsize={found.length}>
            <Result
              file={row}
              marks={marksIn(row, words)}
              top={at * height}
              height={height}
              isStop={at === stopAt}
              isOpen={row.path === file}
              onFocus={() => row.key !== stop.key && setStop({ key: row.key, getsFocus: false })}
              onPress={() => onFile(row.path)}
            />
          </div>
        ))}
      </div>
      <div role="status">
        {found.length === 0 && <p class={styles.hint}>{texts.files.nothing_found.web}</p>}
        {leftOut > 0 && (
          <p class={styles.hint}>
            The list of files is incomplete: {leftOut.toLocaleString("en")} more{" "}
            {leftOut === 1 ? "file was" : "files were"} not searched.
          </p>
        )}
      </div>
    </>
  );
}

type ResultProps = {
  file: Searchable;
  marks: Range[];
  top: number;
  height: number;
  isStop: boolean;
  isOpen: boolean;
  onFocus: () => void;
  onPress: () => void;
};

function Result(props: ResultProps) {
  const { file: { shown, nameAt, kind }, marks, top, height, isStop, isOpen, onFocus, onPress } = props;
  const KindIcon = ICONS[kind];
  const [name, folder] = [shown.slice(nameAt), shown.slice(0, Math.max(0, nameAt - 1))];
  return (
    <button
      class={styles.row}
      type="button"
      tabIndex={isStop ? 0 : -1}
      aria-current={isOpen ? "true" : undefined}
      aria-label={`${name}${WORDS[kind] ?? ""}${folder && `, in ${folder}`}`}
      style={{ top: `${top}px`, height: `${height}px` }}
      onFocus={onFocus}
      onClick={onPress}
    >
      <KindIcon />
      <span class={styles.names}>
        <ShortName name={name} marks={marks} from={nameAt} />
        {folder && <span class={styles.folder}><ShortName name={folder} marks={marks} /></span>}
      </span>
    </button>
  );
}
