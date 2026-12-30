// The live connection to the server: one long response, in the format of server-sent events.
// `EventSource` cannot send the secret, so this reads it with `fetch`.

import { NotPaired, request, send } from "./api";
import type { ToPage } from "./types";

export type Connection = "connecting" | "connected" | "lost" | "not_paired";

/** The server says something at least every 10 seconds, see `SIGN_OF_LIFE` in `server.rs`. */
const SILENCE = 25_000;
const LONGEST_WAIT = 5_000;

/** Stays connected until the device is not paired any more, or until the result is called. */
export function connect(
  onMessage: (message: ToPage) => void,
  onConnection: (connection: Connection) => void,
): () => void {
  let current = new AbortController();
  let isOver = false;
  let heard = 0;
  let wait = 1_000;
  let wake = () => {};

  const run = async () => {
    onConnection("connecting");
    while (!isOver) {
      current = new AbortController();
      heard = Date.now();
      try {
        const response = await request("/api/live", { signal: current.signal });
        onConnection("connected");
        wait = 1_000;
        await read(response, (message) => !isOver && onMessage(message), () => (heard = Date.now()));
      } catch (error) {
        if (isOver) return;
        if (error instanceof NotPaired) return end("not_paired");
      }
      if (isOver) return;
      onConnection("lost");
      await new Promise<void>((resolve) => {
        wake = resolve;
        setTimeout(resolve, wait);
      });
      wait = Math.min(wait * 2, LONGEST_WAIT);
    }
  };

  const again = () => {
    wait = 1_000;
    current.abort();
    wake();
  };
  const watch = () => {
    if (Date.now() - heard > SILENCE) current.abort();
  };
  // A phone that was asleep often does not notice that its connection is gone.
  const onVisible = async () => {
    if (document.visibilityState !== "visible") return;
    if (Date.now() - heard > SILENCE / 2) return again();
    try {
      const message = await send({ type: "list_projects" });
      if (!isOver) onMessage(message);
    } catch {
      again();
    }
  };
  const timer = setInterval(watch, 5_000);
  document.addEventListener("visibilitychange", onVisible);
  window.addEventListener("online", again);

  const stop = () => {
    isOver = true;
    clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisible);
    window.removeEventListener("online", again);
    current.abort();
    wake();
  };
  const end = (connection: Connection) => {
    stop();
    onConnection(connection);
  };
  void run();
  return stop;
}

async function read(
  response: Response,
  onMessage: (message: ToPage) => void,
  onHeard: () => void,
): Promise<void> {
  const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
  let rest = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    onHeard();
    const parts = (rest + value).split("\n\n");
    rest = parts.pop() ?? "";
    for (const part of parts) {
      // Everything else is only a sign of life.
      if (part.startsWith("data: ")) onMessage(JSON.parse(part.slice("data: ".length)));
    }
  }
}
