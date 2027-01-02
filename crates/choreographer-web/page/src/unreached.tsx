import { useEffect, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as centred from "./centred.module.css";
import * as keys from "./keys.module.css";
import * as styles from "./unreached.module.css";

const WAIT = 5_000;
/**
 * Less than in `worker.ts`: whoever answers only after this could be too slow for the worker as well,
 * and this page would load itself again and again.
 */
const PATIENCE = 5_000;

/** Whether our server answers. A refusal counts too, because the user has to see it. */
async function isReached(): Promise<boolean> {
  try {
    // Any file that the worker does not answer.
    const response = await fetch("/manifest.webmanifest", {
      cache: "no-store",
      signal: AbortSignal.timeout(PATIENCE),
    });
    // The same as in `worker.ts`.
    return ![502, 504].includes(response.status);
  } catch {
    return false;
  }
}

/** What to check if the computer cannot be reached. Loads the real page as soon as it can be. */
export function Unreached() {
  const [isTrying, setIsTrying] = useState(false);
  const tryAgain = async () => {
    setIsTrying(true);
    if (await isReached()) return location.reload();
    setIsTrying(false);
  };
  useEffect(() => {
    if (isTrying) return;
    const again = () => {
      if (document.visibilityState === "visible") void tryAgain();
    };
    const timer = setInterval(again, WAIT);
    document.addEventListener("visibilitychange", again);
    window.addEventListener("online", again);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", again);
      window.removeEventListener("online", again);
    };
  }, [isTrying]);
  return (
    <main class={centred.page}>
      {/* The worker has a copy of it. */}
      <img class={centred.logo} src="/icon-192.png" alt="" width="72" height="72" />
      <h1>{texts.unreached.title.web}</h1>
      <div class={`${centred.box} ${styles.checks}`}>
        <p>{texts.unreached.check.web}</p>
        <ul>
          <li>{texts.unreached.tailscale.web}</li>
          <li>{texts.unreached.computer.web}</li>
          <li><code>choreographer web --tailscale</code> runs on it.</li>
        </ul>
      </div>
      <p class={styles.trying}>{texts.unreached.tries_again.web}</p>
      <button class={keys.go} type="button" aria-disabled={isTrying} onClick={() => isTrying || tryAgain()}>
        {isTrying ? texts.unreached.trying.web : texts.buttons.try_again}
      </button>
    </main>
  );
}
