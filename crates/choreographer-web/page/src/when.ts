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
