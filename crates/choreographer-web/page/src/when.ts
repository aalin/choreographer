// Days and times as the page says them.

import texts from "../../../choreographer-texts/texts.json" with { type: "json" };

export const timeOf = (at: number) =>
  new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

export const dayOf = (at: number) => new Date(at).toDateString();

/** How long ago it was, such as "5 min ago", in the words of the TUI. */
export function ageOf(at: number): string {
  const minutes = Math.floor((Date.now() - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 120) return `${minutes} min ago`;
  return minutes < 2880 ? `${Math.floor(minutes / 60)} h ago` : `${Math.floor(minutes / 1440)} days ago`;
}

/** How long something takes until now, such as "1m 12s". */
export const durationOf = (since: number) => exactWords(Date.now() - since);

/** A duration in milliseconds with its seconds, such as "1m 12s", in the words of the TUI. */
function exactWords(duration: number): string {
  // The clock of the phone can be behind that of the computer.
  const all = Math.max(0, Math.floor(duration / 1000));
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  if (hours > 0) return `${hours}h ${minutes}m`;
  return minutes > 0 ? `${minutes}m ${seconds}s` : `${seconds}s`;
}

/** The time of a step of a worker, in milliseconds. Short ones have none, so that the long ones stand out. */
export const stepWords = (duration: number) => (duration < 2000 ? "" : exactWords(duration));

/** A duration in milliseconds, such as "40s", "12m", "3h 5m" or "2d 4h". The same as `words` in the core's `times.rs`. */
export function durationWords(duration: number): string {
  // The clock of the phone can be behind that of the computer.
  const seconds = Math.max(0, Math.floor(duration / 1000));
  const [minutes, hours, days] = [60, 3600, 86_400].map((unit) => Math.floor(seconds / unit)) as [number, number, number];
  const two = (large: string, rest: number, unit: string) => (rest === 0 ? large : `${large} ${rest}${unit}`);
  if (days > 0) return two(`${days}d`, hours % 24, "h");
  if (hours > 0) return two(`${hours}h`, minutes % 60, "m");
  return minutes > 0 ? `${minutes}m` : `${seconds}s`;
}

/** When work started or ended, such as "15 Jan 04:55", as in the TUI. */
export function startOf(at: number): string {
  const day = new Date(at);
  // British English has "Sept".
  return `${day.getDate()} ${day.toLocaleDateString("en-US", { month: "short" })} ${timeOf(at)}`;
}

/** Such as "Today" or "Mon 28 December". */
export function dayName(at: number): string {
  const [day, now] = [new Date(at), new Date()];
  if (dayOf(at) === now.toDateString()) return texts.conversation.today;
  if (dayOf(at) === new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1).toDateString()) {
    return texts.conversation.yesterday;
  }
  const year = day.getFullYear() === now.getFullYear() ? undefined : "numeric";
  const name = day.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long", year });
  return name.replace(",", "");
}
