import { useState } from "preact/hooks";
import { pair } from "./api";
import * as keys from "./keys.module.css";
import * as styles from "./pairing.module.css";
import { COLORS } from "./status";

export function Pairing({ onPaired }: { onPaired: () => void }) {
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const submit = async (event: Event) => {
    event.preventDefault();
    setProblem("");
    try {
      if (await pair(code)) return onPaired();
      setProblem("This code is wrong or not valid any more. Press enter in the terminal for a new one.");
    } catch {
      setProblem("The server cannot be reached.");
    }
  };
  return (
    <main class={styles.page}>
      <img class={styles.logo} src="/icon-192.png" alt="" width="96" height="96" />
      <h1>Choreographer</h1>
      <form class={styles.form} onSubmit={submit}>
        <label for="code">
          Enter the code that <code>choreographer web</code> shows in the terminal.
        </label>
        <input
          class={styles.code}
          id="code"
          value={code}
          onInput={(event) => setCode(event.currentTarget.value)}
          autocomplete="off"
          autocapitalize="characters"
          spellcheck={false}
          required
        />
        <button class={keys.go} type="submit">Connect this device</button>
        <p class={`can-select ${styles.problem} ${COLORS.bad}`} role="alert">{problem}</p>
      </form>
    </main>
  );
}
