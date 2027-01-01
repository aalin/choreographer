// How many decisions wait in each project that is open on the server. The bar and the list of
// projects both read it here, and it also says when their numbers pulse.

import { type Counts, Seen } from "./arrivals";
import type { Count } from "./places";
import { Store } from "./store";
import type { ProjectId, ToPage } from "./types";

/** Changing the place connects the page again. Only if that takes longer, the numbers are old. */
const PATIENCE = 1_000;

/** The connection of the place that the page shows, or that of the sheet with the projects above it. */
export type Source = "place" | "sheet";

class Waiting extends Store {
  private counts: Counts = new Map();
  /** Who says the numbers now. Without anybody, they may be old. */
  private readonly sources = new Set<Source>();
  /** The project that the page is connected to, or the list. */
  private place: ProjectId | null = null;
  private hasSheet = false;
  private inBar = new Seen();
  private inList = new Seen();
  private readonly pulses = new Map<ProjectId, number>();
  private timer: number | undefined;
  /** Changes when the number in the bar has to pulse. */
  pulse = 0;

  constructor() {
    super();
    document.addEventListener("visibilitychange", () => this.look());
  }

  /** The page connects to a project now, or to the list. */
  arrive(place: ProjectId | null) {
    this.place = place;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.lose("place"), PATIENCE);
    this.look();
  }

  /** The sheet with the projects opens above the place, which stays connected. */
  openSheet() {
    this.hasSheet = true;
    this.look();
  }

  closeSheet() {
    this.hasSheet = false;
    this.lose("sheet");
  }

  hear({ projects, open }: Extract<ToPage, { type: "waiting" }>, source: Source) {
    if (source === "place") clearTimeout(this.timer);
    const counts = new Map(open.map((project) => [project, 0]));
    for (const { project, count } of projects) counts.set(project, count);
    this.counts = counts;
    this.inBar.hear(counts);
    this.inList.hear(counts);
    // The bar only shows what arrives while the page is connected.
    if (!this.isCurrent) this.inBar.look(counts);
    this.sources.add(source);
    this.look();
  }

  /** The connection is gone. */
  lose(source: Source) {
    if (source === "place") clearTimeout(this.timer);
    this.sources.delete(source);
    this.changed();
  }

  /** The device is not paired any more. */
  forget() {
    this.counts = new Map();
    this.inBar = new Seen();
    this.inList = new Seen();
    this.sources.clear();
    this.lose("place");
  }

  private get isCurrent(): boolean {
    return this.sources.size > 0;
  }

  /** Nothing if it may be old. A project that is not open is missing. */
  get known(): Counts | undefined {
    return this.isCurrent ? this.counts : undefined;
  }

  in(project: ProjectId): number {
    return this.counts.get(project) ?? 0;
  }

  /** In all other projects. Nothing if nobody knows it. */
  besides(project: ProjectId): Count | undefined {
    const others = [...this.counts].filter(([one]) => one !== project);
    if (others.length === 0) return undefined;
    return { number: others.reduce((sum, [, count]) => sum + count, 0), isCurrent: this.isCurrent };
  }

  /** Changes when the number of this project in the list has to pulse. */
  pulseOf(project: ProjectId): number {
    return this.pulses.get(project) ?? 0;
  }

  private look() {
    if (this.isCurrent && document.visibilityState === "visible") {
      const isInList = this.place === null || this.hasSheet;
      // In the list, the bar has no number.
      const arrived = this.inBar.look(this.counts).filter((project) => project !== this.place);
      if (!isInList && arrived.length > 0) this.pulse += 1;
      if (isInList) {
        for (const project of this.inList.look(this.counts)) this.pulses.set(project, this.pulseOf(project) + 1);
      }
    }
    this.changed();
  }
}

export const waiting = new Waiting();
