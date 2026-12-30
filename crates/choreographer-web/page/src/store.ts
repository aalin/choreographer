// Something that changes on its own, and only what shows it is drawn again.

import { useLayoutEffect, useReducer } from "preact/hooks";

export class Store {
  private readonly listeners = new Set<() => void>();

  listen(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }

  protected changed() {
    for (const listener of this.listeners) listener();
  }
}

/** Draws the component again when something in the store has changed. */
export function useStore(store: Store) {
  const [, draw] = useReducer((count: number, _: void) => count + 1, 0);
  useLayoutEffect(() => store.listen(() => draw()), [store]);
}
