// When a swipe leads to what is beside: to another place, tab or image. This only calculates, so that
// Node can test it.

import type { Point } from "./view";

/** Pixels in one millisecond. A quicker finger changes the place, however short its way is. */
const FLICK = 0.4;
/** But not one that only trembles. */
const SHORTEST = 16;
/** A slow finger has to pull a place by this part of its width. */
const FAR = 1 / 3;
/** The back gesture of Android begins in this strip at both edges, in pixels. */
export const EDGE = 32;
/** The first and the last place give way by less than this part of their width. */
export const GIVE = 0.12;
/** The part of the finger's way that they follow at first. */
const LOOSE = 0.35;

/** Where a finger that pulls beyond an end has it. */
export const give = (over: number) => (GIVE * over) / (over + GIVE / LOOSE);
/** The other way round, so that nothing jumps when a finger takes it over there. */
export const ungive = (given: number) => (given * GIVE) / LOOSE / (GIVE - given);

export function beyondEnds(at: number, last: number, change: (over: number) => number): number {
  if (at < 0) return -change(-at);
  return at > last ? last + change(at - last) : at;
}

/** The place to go to when the finger leaves. Its way and speed are pixels to the right. */
export function goalOf(at: number, way: number, speed: number, last: number): number {
  const isFlick = Math.abs(speed) > FLICK && Math.abs(way) > SHORTEST;
  const isOnward = (isFlick ? speed : way) < 0;
  const before = Math.floor(at);
  const part = at - before;
  const needed = isFlick ? 0 : FAR;
  const goal = isOnward ? (part > needed ? before + 1 : before) : part < 1 - needed ? before : before + 1;
  return Math.min(last, Math.max(0, goal));
}

/** One finger, or the mouse, that begins to pull. */
export type Pull = {
  /** Where it was put down. */
  from: Point;
  /** Its first step. */
  way: Point;
};

/** Whether this pull is for the images beside the visible one, and not for the place of that one. */
export function isForNext({ from, way }: Pull, scale: number, count: number, width: number): boolean {
  if (count < 2 || scale > 1) return false;
  return from.x >= EDGE && from.x <= width - EDGE && Math.abs(way.x) > Math.abs(way.y);
}

/** Whether there is an image on each side. */
export type Sides = { hasBefore: boolean; hasAfter: boolean };

/** Calls `change` with the visible image and those beside it counted from 0. */
function counted({ hasBefore, hasAfter }: Sides, at: number, change: (at: number, last: number) => number): number {
  const visible = Number(hasBefore);
  return change(at + visible, visible + Number(hasAfter)) - visible;
}

/** Where the finger has the images. 0 is the visible one, 1 the next. At the ends, they give way only a little. */
export const pulledTo = (at: number, sides: Sides) => counted(sides, at, (at, last) => beyondEnds(at, last, give));
/** The other way round, see `ungive`. */
export const pulledFrom = (at: number, sides: Sides) => counted(sides, at, (at, last) => beyondEnds(at, last, ungive));

/** The image to go to when the finger leaves: -1 is the one before, 0 the visible one and 1 the next. */
export const stepOf = (at: number, way: number, speed: number, sides: Sides) =>
  counted(sides, at, (at, last) => goalOf(at, way, speed, last));
