// What waits in each project that is open on the server. The Inbox shows it, the bar and the list of
// projects have the numbers, and it also says when those pulse.

import { Aging } from "./aging";
import { type Counts, Seen } from "./arrivals";
import { Store } from "./store";
import type { ProjectId, ToPage, Waiting as WaitingIn } from "./types";

/** Changing the place connects the page again. Only if that takes longer, it is old. */
const PATIENCE = 1_000;

/** The connection of the Inbox, of a place of a project, or of the sheet with the projects. */
export type Source = "inbox" | "place" | "sheet";

class Waiting extends Store {
  /** Nothing until somebody has said it. */
  projects: WaitingIn[] | undefined;
  private counts: Counts = new Map();
  /** Who says it now. Without anybody, it may be old. */
  private readonly sources = new Set<Source>();
  /** What the page shows now, whether or not it is connected. */
  private readonly shown = new Set<Source>();
  private readonly timers = new Map<Source, ReturnType<typeof setTimeout>>();
  /** The server cannot reach what it talks about. It still says the last numbers. */
  private readonly problems = new Set<Source>();
  private readonly aging = new Aging();
  /** When the user has arrived at what is shown now, or came back to it. */
  private arrivedAt = 0;
  private inBar = new Seen();
  private inList = new Seen();
  private readonly pulses = new Map<ProjectId, number>();
  /** Changes when the number in the bar has to pulse. */
  pulse = 0;

  constructor() {
    super();
    document.addEventListener("visibilitychange", () => this.look());
    this.aging.listen(() => this.changed());
  }

  /** What this device has seen before, until the server says more. */
  remember(projects: WaitingIn[] | undefined) {
    this.projects ??= projects;
  }

  /** The page connects to this now. */
  open(source: Source) {
    this.shown.add(source);
    this.arrivedAt = Date.now();
    this.loseSoon(source);
    this.look();
  }

  close(source: Source) {
    this.shown.delete(source);
    // The next place has a moment to say the same.
    if (source === "sheet") this.end(source);
    else this.loseSoon(source);
  }

  hear({ projects }: Extract<ToPage, { type: "waiting" }>, source: Source) {
    clearTimeout(this.timers.get(source));
    this.projects = projects;
    this.counts = new Map(projects.map(({ project, needs }) => [project, needs.length]));
    this.inBar.hear(this.counts);
    this.inList.hear(this.counts);
    // The bar only shows what arrives while the page is connected.
    if (!this.isCurrent) this.inBar.look(this.counts);
    this.sources.add(source);
    this.look();
  }

  /** The connection is gone. */
  lose(source: Source) {
    this.sources.delete(source);
    if (!this.isSure) this.aging.tell("lost");
    this.end(source);
  }

  /** The page connects again, because the user came back or the network did. */
  reconnect(source: Source) {
    this.arrivedAt = Date.now();
    this.end(source);
  }

  /** Whether the server reports a problem on this connection. */
  setProblem(source: Source, hasProblem: boolean) {
    if (this.problems.has(source) === hasProblem) return;
    if (hasProblem) this.problems.add(source);
    else this.problems.delete(source);
    this.changed();
  }

  private end(source: Source) {
    clearTimeout(this.timers.get(source));
    this.sources.delete(source);
    this.problems.delete(source);
    this.changed();
  }

  private loseSoon(source: Source) {
    clearTimeout(this.timers.get(source));
    this.timers.set(source, setTimeout(() => this.end(source), PATIENCE));
  }

  /** The device is not paired any more. */
  forget() {
    this.projects = undefined;
    this.counts = new Map();
    this.inBar = new Seen();
    this.inList = new Seen();
    for (const source of [...this.sources]) this.end(source);
    // What another pairing shows begins anew.
    this.aging.tell("current");
    this.changed();
  }

  /** Whether it looks old. Use this only for that, and `isCurrent` for everything else. */
  get isOld(): boolean {
    return this.aging.isOld;
  }

  /** The connection is lost, or the daemon is, and nothing newer has come since then. */
  get isLost(): boolean {
    return this.aging.isLost;
  }

  /** Somebody says it now, and reports no problem. */
  private get isSure(): boolean {
    return [...this.sources].some((source) => !this.problems.has(source));
  }

  protected override changed() {
    const phase = this.isSure ? "current" : this.problems.size > 0 ? "lost" : this.shown.size > 0 ? "connecting" : "away";
    this.aging.tell(phase, this.arrivedAt);
    super.changed();
  }

  get isCurrent(): boolean {
    return this.sources.size > 0;
  }

  /** Nothing if it may be old. A project that is not open is missing. */
  get known(): WaitingIn[] | undefined {
    return this.isCurrent ? this.projects : undefined;
  }

  in(project: ProjectId): number {
    return this.counts.get(project) ?? 0;
  }

  /** Changes when the number of this project in the list has to pulse. */
  pulseOf(project: ProjectId): number {
    return this.pulses.get(project) ?? 0;
  }

  private look() {
    if (this.isCurrent && document.visibilityState === "visible") {
      const isInList = this.shown.has("sheet");
      const arrived = this.inBar.look(this.counts);
      // At the Inbox, the bar has no number, and what arrives is there itself.
      if (!isInList && !this.shown.has("inbox") && arrived.length > 0) this.pulse += 1;
      if (isInList) {
        for (const project of this.inList.look(this.counts)) this.pulses.set(project, this.pulseOf(project) + 1);
      }
    }
    this.changed();
  }
}

export const waiting = new Waiting();
