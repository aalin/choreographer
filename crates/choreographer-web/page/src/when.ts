// Days and times as the page says them.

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

/** How long something takes until now, such as "1m 12s", in the words of the TUI. */
export function durationOf(since: number): string {
  // The clock of the phone can be behind that of the computer.
  const all = Math.max(0, Math.floor((Date.now() - since) / 1000));
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  if (hours > 0) return `${hours}h ${minutes}m`;
  return minutes > 0 ? `${minutes}m ${seconds}s` : `${seconds}s`;
}

/** Such as "Today" or "Mon 28 December". */
export function dayName(at: number): string {
  const [day, now] = [new Date(at), new Date()];
  if (dayOf(at) === now.toDateString()) return "Today";
  if (dayOf(at) === new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1).toDateString()) {
    return "Yesterday";
  }
  const year = day.getFullYear() === now.getFullYear() ? undefined : "numeric";
  const name = day.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long", year });
  return name.replace(",", "");
}
