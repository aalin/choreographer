// The connection to `worker/worker.ts`, which shows a copy of the page if the computer cannot be
// reached.

const WORKER = "/worker.js";

/** Whether this is the copy, so the computer could not be reached. */
export const isCopy = document.querySelector('script[src$="?copy"]') !== null;

/** The policy in `server.rs` allows only this name. TypeScript does not know these types yet. */
type Policies = {
  createPolicy(
    name: "worker",
    rules: { createScriptURL(address: string): string },
  ): { createScriptURL(address: string): string };
};

/** For the next time that the page is opened. */
export function startWorker() {
  // Not on the computer itself: a worker stays in the browser, and would answer for other programs
  // that use the same port later.
  const isLocal = /^(localhost|.*\.localhost|127\..*|\[::1\])$/.test(location.hostname);
  if (location.protocol !== "https:" || isLocal || !("serviceWorker" in navigator)) return;
  const { trustedTypes } = window as { trustedTypes?: Policies };
  const policy = trustedTypes?.createPolicy("worker", {
    createScriptURL(address) {
      if (address !== WORKER) throw new TypeError("This is not the address of the worker.");
      return address;
    },
  });
  // Without it, everything works as long as the computer can be reached.
  navigator.serviceWorker
    .register(policy?.createScriptURL(WORKER) ?? WORKER)
    // The browser would look for a new one only later, when the page may be closed again.
    .then((registration) => registration.update())
    .catch((error) => console.warn("The page cannot be kept for later:", error));
}
