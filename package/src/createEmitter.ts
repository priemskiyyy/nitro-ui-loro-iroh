import type { Observable } from "./Observable";

/** An observable of edits, and the function that tells its listeners about one. */
export const createEmitter = <TEdit>() => {
  const listeners = new Set<(edit: TEdit) => void>();

  const observable: Observable<TEdit> = {
    observe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };

  const emit = (edit: TEdit) => {
    for (const listener of [...listeners]) {
      listener(edit);
    }
  };

  return { observable, emit };
};
