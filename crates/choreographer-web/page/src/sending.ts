import { send } from "./api";
import { hold } from "./latest";
import { problemIn } from "./status";
import type { FromPage } from "./types";

/** A second tap by accident must not reach what is shown after the first. */
const SHORTEST = 600;

/** The server reads the changes again before it sends comments on them, and git may take long. */
const PATIENCE_FOR_CHANGES = 30_000;

const sleep = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

/** Lets the daemon do something. Returns what went wrong, and `noAnswer` if nobody knows. */
export async function carryOut(request: FromPage, noAnswer: string): Promise<string | undefined> {
  const patience = request.type === "request_changes" ? PATIENCE_FOR_CHANGES : undefined;
  const release = hold();
  try {
    const [answer] = await Promise.all([send(request, { patience }), sleep(SHORTEST)]);
    return problemIn(answer)?.[1];
  } catch {
    return noAnswer;
  } finally {
    release();
  }
}
