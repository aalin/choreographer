// Starts Chrome with an empty profile and talks to it through a pipe. So it opens no port that others
// could use, and ends by itself when this program is gone.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync } from "node:fs";

const PROGRAM = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

export function checkChrome() {
  if (!existsSync(PROGRAM)) throw new Error(`Chrome is missing. It should be at ${PROGRAM}`);
}

export class Chrome {
  #next = 1;
  #waiting = new Map();
  #listeners = new Set();

  /** Everything that Chrome writes goes into `directory`. `hosts` says where addresses lead. */
  constructor(directory, hosts) {
    this.process = spawn(
      PROGRAM,
      [
        "--headless=new",
        "--remote-debugging-pipe",
        `--user-data-dir=${directory}/chrome`,
        "--no-first-run",
        "--no-default-browser-check",
        "--use-mock-keychain",
        "--disable-background-networking",
        "--disable-breakpad",
        "--disable-component-update",
        "--disable-default-apps",
        "--disable-extensions",
        "--disable-sync",
        "--mute-audio",
        `--host-resolver-rules=${hosts}`,
        "about:blank",
      ],
      // It does not remove all of its temporary files. It ignores TMPDIR.
      { env: { ...process.env, MAC_CHROMIUM_TMPDIR: directory }, stdio: ["ignore", "ignore", "pipe", "pipe", "pipe"] },
    );
    this.exited = once(this.process, "exit");
    let errors = "";
    this.process.stderr.on("data", (data) => (errors = (errors + data).slice(-2000)));
    const [, , , input, output] = this.process.stdio;
    this.input = input;
    let rest = [];
    output.on("data", (data) => {
      for (let end; (end = data.indexOf(0)) >= 0; data = data.subarray(end + 1)) {
        const message = Buffer.concat([...rest, data.subarray(0, end)]).toString();
        rest = [];
        this.#receive(JSON.parse(message));
      }
      rest.push(data);
    });
    const end = () => {
      this.hasEnded = true;
      for (const { reject } of this.#waiting.values()) reject(new Error(`Chrome has ended. ${errors}`));
      this.#waiting.clear();
    };
    this.process.on("error", end);
    this.process.on("exit", end);
    input.on("error", end);
    output.on("error", end);
  }

  #receive({ id, result, error, method, params, sessionId }) {
    if (id === undefined) {
      for (const listener of this.#listeners) listener(method, params, sessionId);
      return;
    }
    const waiting = this.#waiting.get(id);
    this.#waiting.delete(id);
    if (error) waiting?.reject(new Error(`${waiting.method}: ${error.message}`));
    else waiting?.resolve(result);
  }

  send(method, params = {}, sessionId = undefined) {
    if (this.hasEnded) return Promise.reject(new Error("Chrome has ended"));
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject, method });
      this.input.write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
    });
  }

  listen(listener) {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  /** Resolves when it is gone. */
  async close() {
    if (this.process.exitCode !== null || this.process.signalCode !== null) return;
    this.send("Browser.close").catch(() => {});
    const timer = setTimeout(() => this.process.kill("SIGKILL"), 5000);
    await this.exited;
    clearTimeout(timer);
  }
}
