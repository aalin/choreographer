import { send } from "./api";
import { problemIn } from "./status";
import type { FromPage } from "./types";

/** A second tap by accident must not reach what is shown after the first. */
const SHORTEST = 600;

const sleep = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

/** Lets the daemon do something. Returns what went wrong, and `noAnswer` if nobody knows. */
export async function carryOut(request: FromPage, noAnswer: string): Promise<string | undefined> {
  try {
    const [answer] = await Promise.all([send(request), sleep(SHORTEST)]);
    return problemIn(answer)?.[1];
  } catch {
    return noAnswer;
  }
}
