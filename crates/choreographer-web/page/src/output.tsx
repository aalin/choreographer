// The output of a worker: a line for each entry, which a tap opens if it has more to show, and older
// ones as soon as the user scrolls back to them.

import { Component, type RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { useAnchored } from "./anchored";
import { roleOf, useCounting } from "./elapsed";
import { useFollowing } from "./following";
import * as headings from "./headings.module.css";
import { useKeptState } from "./kept";
import * as keys from "./keys.module.css";
import { droppedFrom, rowsOf } from "./log";
import { Markdown } from "./markdown";
import { WholeEntry } from "./opened";
import * as styles from "./output.module.css";
import { scrollerOf, SeenPictures } from "./picture";
import { type Reading, type Source, useOutput, useWhole, type Wholes } from "./reading-output";
import { addressOf, type Route } from "./route";
import { COLORS } from "./status";
import type { AssignmentId, CallState, Entry, ProjectId } from "./types";
import { stepWords } from "./when";

/** How far above the screen older entries are read. */
const AHEAD = "200px";

/** The sheet with the output, for the viewer above it. */
type Above = Route & { project: ProjectId };

type OutputProps = {
  above: Above;
  /** What scrolls. */
  panel: RefObject<HTMLDivElement | null>;
  reading: Reading;
  isRunning: boolean;
};

/** Follows the newest entry if the user is at the end. Give it another key for other work. */
export function Output({ above, panel, reading, isRunning }: OutputProps) {
  const list = useRef<HTMLUListElement>(null);
  useAnchored(list);
  const [isAtEnd, toEnd, onFold] = useFollowing(panel, list, `output ${location.hash}`);
  return (
    <section class={`${headings.part} ${styles.inTab}`}>
      <h2 class={headings.section}>{isRunning ? texts.output.newest.web : texts.output.last.web}</h2>
      <Entries
        above={above}
        list={list}
        reading={reading}
        onFold={onFold}
        isReadAhead
        nothing={isRunning
          ? texts.output.empty
          : texts.output.empty_finished}
      />
      {!isAtEnd && isRunning && (
        <div class={styles.toNewest}>
          <button class={styles.newest} type="button" onClick={toEnd}>{texts.output.to_newest_button.web}</button>
        </div>
      )}
    </section>
  );
}

/**
 * The last output of work that has ended, below something else. It is read while `canRead`. Give it
 * another key for other work.
 */
export function LastOutput({ above, work, canRead }: { above: Above; work: AssignmentId; canRead: boolean }) {
  const list = useRef<HTMLUListElement>(null);
  const reading = useOutput(above.project, work, false, canRead)!;
  useAnchored(list);
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>{texts.output.last.web}</h2>
      <Entries above={above} list={list} reading={reading} nothing={texts.output.empty_finished} />
    </section>
  );
}

type EntriesProps = {
  above: Above;
  list: RefObject<HTMLUListElement | null>;
  reading: Reading;
  /** What to say if there are none. */
  nothing: string;
  /** Older entries are read as soon as the user comes near. Otherwise only after a tap. */
  isReadAhead?: boolean;
  onFold?: (isOpening: boolean) => void;
};

function Entries({ above, list, reading, nothing, isReadAhead = false, onFold }: EntriesProps) {
  const { project, work, canRead, log, isLate, readBefore } = reading;
  const [open, setOpen] = useKeptState<string[]>(`open entries ${project} ${work}`, () => []);
  const [isAhead, setAhead] = useState(isReadAhead);
  const [wholes] = useState<Wholes>(() => new Map());
  const closed = useRef<Element>(undefined);
  // It was above its lines on the screen. Without this, the screen would show what is far below.
  useLayoutEffect(() => {
    const entry = closed.current;
    closed.current = undefined;
    const scroller = entry && scrollerOf(entry);
    if (!scroller) return;
    const isAbove = entry.getBoundingClientRect().top < scroller.getBoundingClientRect().top;
    if (isAbove) entry.scrollIntoView({ block: "start" });
  }, [open]);
  const onToggle = (button: HTMLElement, id: string) => {
    const isOpening = !open.includes(id);
    onFold?.(isOpening);
    if (!isOpening) closed.current = button.closest("[data-entry]") ?? undefined;
    setOpen(isOpening ? [...open, id] : open.filter((one) => one !== id));
  };
  const dropped = log && canRead ? droppedFrom(log) : 0;
  return (
    <>
      <ul ref={list} class={styles.output}>
        {dropped > 0 && (
          <li key="dropped" class={COLORS.quiet}>
            {dropped.toLocaleString("en")} earlier {dropped === 1 ? "entry is" : "entries are"} not shown
          </li>
        )}
        {log && rowsOf(log, open).map((row) =>
          row.type === "gap"
            ? (
              <Gap
                key={`before ${row.before}`}
                isAhead={isAhead && canRead}
                canRead={canRead}
                onAsk={() => setAhead(true)}
                read={() => readBefore(row.before)}
              />
            )
            : (
              <Drawn
                key={row.entry.id}
                above={above}
                entry={row.entry}
                isOpen={row.isOpen}
                source={{ project, work, canRead, wholes }}
                onToggle={onToggle}
              />
            ))}
        {!log?.entries.length && <li key="nothing" class={COLORS.quiet}>{log ? nothing : canRead ? texts.output.reading.web : texts.output.not_connected.web}</li>}
      </ul>
      {isLate && canRead && <p class={COLORS.quiet}>{texts.output.trying_again.web}</p>}
    </>
  );
}

type GapProps = {
  /** They are read when this comes into view, and not only after a tap. */
  isAhead: boolean;
  canRead: boolean;
  onAsk: () => void;
  read: () => () => void;
};

/** Where older entries are missing. It is gone as soon as they are there. */
function Gap({ isAhead, canRead, onAsk, read }: GapProps) {
  const place = useRef<HTMLLIElement>(null);
  const [isNear, setNear] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver(
      (entries) => setNear(entries.at(-1)!.isIntersecting),
      { scrollMargin: AHEAD } as IntersectionObserverInit,
    );
    observer.observe(place.current!);
    return () => observer.disconnect();
  }, []);
  // What is asked for once arrives, also if the user is somewhere else by then.
  const [isWanted, setWanted] = useState(false);
  useEffect(() => void (isAhead && isNear && setWanted(true)), [isAhead, isNear]);
  useEffect(() => (isWanted && canRead ? read() : undefined), [isWanted, canRead]);
  const ask = () => {
    onAsk();
    setWanted(true);
  };
  return (
    // A pull here waits for them, and does not close the sheet, see `sheet.tsx`.
    <li ref={place} class={styles.gap} data-reading={isWanted && isNear && canRead ? "" : undefined}>
      {isAhead || isWanted
        ? <p class={COLORS.quiet}>{texts.output.reading_earlier.web}</p>
        : <button class={keys.key} type="button" disabled={!canRead} onClick={ask}>{texts.output.show_earlier_button.web}</button>}
    </li>
  );
}

type DrawnProps = {
  above: Above;
  entry: Entry;
  isOpen: boolean;
  source: Source;
  onToggle: (button: HTMLElement, id: string) => void;
};

/** There can be a thousand, and most of them never change. */
class Drawn extends Component<DrawnProps> {
  // These are the newest props, also if nothing was drawn again.
  toggle = (event: MouseEvent) => this.props.onToggle(event.currentTarget as HTMLElement, this.props.entry.id);

  shouldComponentUpdate({ above, entry, isOpen, source }: DrawnProps): boolean {
    const last = this.props;
    return entry !== last.entry || isOpen !== last.isOpen || source.canRead !== last.source.canRead ||
      addressOf(above) !== addressOf(last.above);
  }

  render({ above, entry, isOpen, source }: DrawnProps) {
    return <Line above={above} entry={entry} isOpen={isOpen} source={source} onToggle={this.toggle} />;
  }
}

const CALLS: Record<CallState, [look: string, words: string | undefined]> = {
  running: [styles.running, undefined],
  worked: [styles.worked, undefined],
  failed: [styles.failed, "failed"],
  unfinished: [styles.unfinished, "not finished"],
};

/** How long a step took, or takes until now. On its own, because only this is drawn again each second. */
function StepTime({ since, took }: Pick<Entry, "since" | "took">) {
  const isCounting = since !== undefined;
  const text = useCounting(() => stepWords(isCounting ? Date.now() - since : took ?? 0), isCounting);
  // While it counts, it has its place from the beginning.
  if (!isCounting && !text) return null;
  return <span class={`${styles.time} ${isCounting ? styles.counting : ""}`} role={roleOf(isCounting)}>{text}</span>;
}

type LineProps = Omit<DrawnProps, "onToggle"> & { onToggle: (event: MouseEvent) => void };

function Line({ above, entry: { id, said, since, took, version }, isOpen, source, onToggle }: LineProps) {
  const whole = useWhole(source, id, isOpen, version);
  const notice = isOpen && !whole && (
    <p class={`${styles.notice} ${COLORS.quiet}`}>
      {whole === null
        ? texts.output.entry_gone.web
        : source.canRead ? texts.output.reading_entry.web : texts.output.entry_not_connected.web}
    </p>
  );
  if (said.type === "text") {
    return (
      <li class={styles.said} data-entry>
        <Markdown blocks={isOpen && whole?.type === "text" ? whole.text : said.text} />
        {notice}
        {version !== undefined && (
          <button class={`${keys.key} ${styles.more}`} type="button" aria-expanded={isOpen} onClick={onToggle}>
            {isOpen ? texts.output.fold_button.web : texts.output.unfold_button.web}
          </button>
        )}
      </li>
    );
  }
  const [look, words] = said.state ? CALLS[said.state] : ["", undefined];
  const result = [words, said.result].filter(Boolean).join(": ");
  const content = (
    <>
      <span class={styles.what}>{said.words}</span>
      {result && <span class={styles.result}>{result}</span>}
      <StepTime since={since} took={took} />
    </>
  );
  return (
    <li data-entry>
      {version === undefined
        ? <div class={`can-select ${styles.call} ${look}`}>{content}</div>
        : (
          <button class={`${styles.call} ${styles.opens} ${look}`} type="button" aria-expanded={isOpen} onClick={onToggle}>
            {content}
          </button>
        )}
      {notice}
      {isOpen && whole && <WholeEntry whole={whole} version={version} />}
      {said.images.length > 0 && (
        <div class={styles.images}>
          <SeenPictures above={above} images={said.images.map((file) => ({ key: file, file }))} by="the agent" />
        </div>
      )}
    </li>
  );
}
