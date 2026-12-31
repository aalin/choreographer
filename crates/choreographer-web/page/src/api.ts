// Requests to the server. Each carries the secret of this device, so it goes only where we send it:
// a cookie would also reach every other program with a port on the same host.

import { compareVersion, hold } from "./latest";
import type { FromPage, Pair, Paired, ProjectId, ReadFileImage, ReadImage, ToPage } from "./types";

const SECRET = "secret";

/** The server does not know this device, or not any more. */
export class NotPaired extends Error {}

export function isPaired(): boolean {
  return localStorage.getItem(SECRET) !== null;
}

/** Exchanges the code from the terminal for a secret. Returns whether the code was right. */
export async function pair(code: string): Promise<boolean> {
  const body: Pair = { code };
  const release = hold();
  try {
    const response = await fetch("/api/pair", { method: "POST", body: JSON.stringify(body) });
    compareVersion(response);
    if (response.status === 401) return false;
    if (!response.ok) throw new Error(`the server answered ${response.status}`);
    const paired: Paired = await response.json();
    localStorage.setItem(SECRET, paired.secret);
    return true;
  } finally {
    release();
  }
}

/** Without a connection, a phone would wait much longer than this for an answer. */
const PATIENCE = 10_000;

type Waiting = {
  /** How long nothing may arrive. A large answer can take longer than this. */
  patience?: number;
  /** Ends it when nobody needs the answer any more. */
  signal?: AbortSignal;
};

export async function send(message: FromPage, waiting: Waiting = {}): Promise<ToPage> {
  const { patience = PATIENCE, signal } = waiting;
  const ending = new AbortController();
  const end = () => ending.abort();
  signal?.addEventListener("abort", end);
  let timer: number | undefined;
  const wait = () => {
    clearTimeout(timer);
    timer = setTimeout(end, patience);
  };
  try {
    wait();
    const init = { body: JSON.stringify(message), signal: ending.signal };
    const response = await request("/api/send", init);
    const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
    let text = "";
    for (;;) {
      wait();
      const { done, value } = await reader.read();
      if (done) return JSON.parse(text);
      text += value;
    }
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", end);
  }
}

/** For an image: this, and longer for a large one, at least so many bytes in one millisecond. */
const IMAGE_PATIENCE = 30_000;
const SLOWEST = 25;

/** Sends an image for a message that follows. */
export async function sendImage(project: ProjectId, name: string, image: Blob): Promise<ToPage> {
  const signal = AbortSignal.timeout(IMAGE_PATIENCE + image.size / SLOWEST);
  // A header has only ASCII letters. The server shows no longer names.
  const encoded = encodeURIComponent([...name].slice(0, 100).join(""));
  const headers = { "Image-Project": `${project}`, "Image-Name": encoded };
  const response = await request("/api/images/add", { body: image, headers, signal });
  return response.json();
}

/** The image is not kept any more. */
export class Gone extends Error {}

/** Reads an image of the conversation, or one that an agent opened. */
export function readImage(wanted: ReadImage): Promise<Blob> {
  return readBytes("/api/images/read", wanted);
}

/** Reads an image of the repository, as it is on the integration branch now. */
export function readFileImage(project: ProjectId, path: string): Promise<Blob> {
  const wanted: ReadFileImage = { project, path };
  return readBytes("/api/files/image", wanted);
}

async function readBytes(address: string, wanted: ReadImage | ReadFileImage): Promise<Blob> {
  const signal = AbortSignal.timeout(2 * IMAGE_PATIENCE);
  const response = await request(address, { body: JSON.stringify(wanted), signal });
  return response.blob();
}

export async function request(path: string, init: RequestInit): Promise<Response> {
  const secret = localStorage.getItem(SECRET);
  if (secret === null) throw new NotPaired();
  const headers = { ...(init.headers as Record<string, string>), Authorization: `Bearer ${secret}` };
  const response = await fetch(path, { ...init, method: "POST", headers });
  compareVersion(response);
  if (response.status === 401) {
    // Another tab may have a new secret already.
    if (localStorage.getItem(SECRET) === secret) localStorage.removeItem(SECRET);
    throw new NotPaired();
  }
  if (response.status === 410) throw new Gone();
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  return response;
}

/** Sends a request. The result makes sure that nobody hears the answer any more. */
export function ask(message: FromPage, onAnswer: (answer: ToPage | undefined) => void): () => void {
  const leaving = new AbortController();
  const { signal } = leaving;
  void send(message, { signal })
    .catch(() => undefined)
    .then((answer) => !signal.aborted && onAnswer(answer));
  return () => leaving.abort();
}
