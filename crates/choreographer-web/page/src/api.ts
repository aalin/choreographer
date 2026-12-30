// Requests to the server. Each carries the secret of this device, so it goes only where we send it:
// a cookie would also reach every other program with a port on the same host.

import type { FromPage, Pair, Paired, ToPage } from "./types";

const SECRET = "secret";

/** The server does not know this device, or not any more. */
export class NotPaired extends Error {}

export function isPaired(): boolean {
  return localStorage.getItem(SECRET) !== null;
}

/** Exchanges the code from the terminal for a secret. Returns whether the code was right. */
export async function pair(code: string): Promise<boolean> {
  const body: Pair = { code };
  const response = await fetch("/api/pair", { method: "POST", body: JSON.stringify(body) });
  if (response.status === 401) return false;
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  const paired: Paired = await response.json();
  localStorage.setItem(SECRET, paired.secret);
  return true;
}

/** Without a connection, a phone would wait much longer than this for an answer. */
const PATIENCE = 10_000;

export async function send(message: FromPage): Promise<ToPage> {
  const signal = AbortSignal.timeout(PATIENCE);
  const response = await request("/api/send", { body: JSON.stringify(message), signal });
  return response.json();
}

export async function request(path: string, init: RequestInit): Promise<Response> {
  const secret = localStorage.getItem(SECRET);
  if (secret === null) throw new NotPaired();
  const headers = { Authorization: `Bearer ${secret}` };
  const response = await fetch(path, { ...init, method: "POST", headers });
  if (response.status === 401) {
    // Another tab may have a new secret already.
    if (localStorage.getItem(SECRET) === secret) localStorage.removeItem(SECRET);
    throw new NotPaired();
  }
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  return response;
}
