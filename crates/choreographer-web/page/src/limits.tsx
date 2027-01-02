// What is left of the subscription's limits: the button in the header,
// and the sheet that it opens. The graphs in the sheet are in `usage.tsx`.

import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import * as headings from "./headings.module.css";
import * as keys from "./keys.module.css";
import * as styles from "./limits.module.css";
import { PageLink } from "./links";
import type { Route } from "./route";
import { type Frame, Sheet } from "./sheet";
import * as states from "./states.module.css";
import { COLORS, type Kind } from "./status";
import type { LimitWindow } from "./types";

const MINUTE = 60_000;

/** Is drawn again as soon as a window resets, and each minute for the age of the report. */
function useNow(windows: LimitWindow[]): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const look = () => setNow(Date.now());
    const resets = windows.flatMap(({ resets_at }) => (resets_at !== null && resets_at > now ? [resets_at] : []));
    const wait = Math.min(MINUTE, ...resets.map((at) => at - Date.now()));
    const timer = setTimeout(look, Math.max(0, wait));
    // A phone that was asleep is late.
    document.addEventListener("visibilitychange", look);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, [now, windows]);
  return now;
}

const hasReset = ({ resets_at }: LimitWindow, now: number) => resets_at !== null && resets_at <= now;

/** The old number means nothing after a reset. */
const kindOf = (window: LimitWindow, now: number): Kind => (hasReset(window, now) ? "good" : window.level);

/** Such as "5-hour limit" for "5h". */
const fullName = (name: string) => `${name.replace(/h$/, "-hour").replace(/d$/, "-day")} limit`;

/** At most four signs, which is what the button has room for. */
function shortWords(window: LimitWindow, now: number): string {
  if (hasReset(window, now)) return "new";
  if (window.is_reached) return "full";
  return window.left === null ? "–" : `${window.left}%`;
}

function spoken(window: LimitWindow, now: number): string {
  const name = fullName(window.name);
  if (hasReset(window, now)) return `the ${name} was reset`;
  if (window.is_reached) return `the ${name} is reached`;
  return window.left === null ? `the ${name} is in use` : `${window.left}% left of the ${name}`;
}

type ButtonProps = {
  /** Nothing if nobody has ever said it, or if the project is stopped. */
  windows: LimitWindow[] | undefined;
  /** Where it is, without a sheet. */
  place: Route;
  /** Otherwise they are only what was known last. */
  isCurrent: boolean;
};

const NONE: LimitWindow[] = [];

/** Opens the sheet. For the header, where it is always as wide. */
export function LimitsButton({ windows = NONE, place, isCurrent }: ButtonProps) {
  const now = useNow(windows);
  const label = windows.length > 0 ? `Usage: ${windows.map((one) => spoken(one, now)).join(", ")}` : "Usage";
  return (
    <PageLink class={`${keys.small} ${styles.button} ${isCurrent || windows.length === 0 ? "" : states.old}`} to={{ ...place, usage: true }} label={label}>
      {windows.length === 0 && "Usage"}
      {windows.map((one) => (
        <span key={one.name} class={styles.short}>
          {one.name} <span class={COLORS[kindOf(one, now)]}>{shortWords(one, now)}</span>
        </span>
      ))}
    </PageLink>
  );
}

type SheetProps = {
  frame: Frame;
  windows: LimitWindow[] | undefined;
  isCurrent: boolean;
  isStopped: boolean;
  /** What is below the limits, unless the project is stopped. */
  children: ComponentChildren;
};

export function UsageSheet({ frame, windows, isCurrent, isStopped, children }: SheetProps) {
  return (
    <Sheet frame={frame} icon="usage" name="Usage" isPlaceKept>
      {windows && !isStopped
        ? <Limits {...{ windows, isCurrent }} />
        : (
          <p class={COLORS.quiet}>
            {isStopped ? "The project is stopped. Start it to see the limits." : "The limits are not here yet."}
          </p>
        )}
      {!isStopped && children}
    </Sheet>
  );
}

function Limits({ windows, isCurrent }: { windows: LimitWindow[]; isCurrent: boolean }) {
  const now = useNow(windows);
  if (windows.length === 0) {
    return <p>No limits are known: only Claude reports them, with a subscription and while agents work.</p>;
  }
  // The two can come from different reports.
  const reported = Math.min(...windows.map(({ reported_at }) => reported_at));
  return (
    <section class={isCurrent ? "" : states.old}>
      {windows.map((one) => <Limit key={one.name} window={one} now={now} />)}
      <p class={styles.report}>
        Reported {ageOf(now - reported)}. This is the last report from Claude, which comes while agents work. Your
        other programs use the same limits, so less can be left by now.
      </p>
    </section>
  );
}

function Limit({ window, now }: { window: LimitWindow; now: number }) {
  const isNew = hasReset(window, now);
  const color = COLORS[kindOf(window, now)];
  const left = isNew ? 100 : window.is_reached ? 0 : window.left;
  return (
    <div class={styles.limit}>
      <h2 class={headings.item}>{fullName(window.name)}</h2>
      <p class={`${styles.left} ${color}`}>{isNew ? "was reset" : window.words}</p>
      {left !== null && (
        <div class={`${styles.bar} ${color}`} aria-hidden="true">
          <div style={{ width: `${left}%` }} />
        </div>
      )}
      {window.resets_at !== null && (
        <p class={styles.reset}>
          {isNew
            ? `It was reset ${timeOf(window.resets_at, now)}. The next report says what is left.`
            : `Resets ${timeOf(window.resets_at, now)}`}
        </p>
      )}
    </div>
  );
}

/** Such as "at 16:00" or "on Thu 31 December at 14:00", where the phone is. */
function timeOf(at: number, now: number): string {
  const day = new Date(at);
  const time = day.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  if (day.toDateString() === new Date(now).toDateString()) return `at ${time}`;
  const date = day.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long" });
  return `on ${date.replace(",", "")} at ${time}`;
}

function ageOf(age: number): string {
  const minutes = Math.floor(age / MINUTE);
  if (minutes < 1) return "just now";
  if (minutes < 120) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return hours < 48 ? `${hours} h ago` : `${Math.floor(hours / 24)} days ago`;
}
