import { applySplices } from "./applySplices";
import { createEmitter } from "./createEmitter";
import { createObservable } from "./createObservable";
import type { NativeDocument } from "./NativeDocument.nitro";
import type { SharedText } from "./SharedText";
import type { Splice } from "./Splice";
import type { TextEdit } from "./TextEdit";

/** The text `name`: its handle, and how the document hands it what a pull brought or empties it on leaving. */
export const createTextStore = (
  name: string,
  getNative: () => NativeDocument
) => {
  const text = createObservable("");
  const edits = createEmitter<TextEdit>();

  const handle: SharedText = {
    get: text.observable.get,
    subscribe: text.observable.subscribe,
    observe: edits.observable.observe,
    edit: (index, deleteCount, inserted) => {
      if (!getNative().spliceText(name, index, deleteCount, inserted)) {
        return false;
      }
      const splices = [{ index, deleteCount, text: inserted }];
      text.set(applySplices(text.observable.get(), splices));
      edits.emit({ origin: "LOCAL", splices });
      return true;
    },
  };

  /** Takes the text a pull brought, and the splices that made it, if the native side gave any. */
  const receive = (value: unknown, splices: Splice[] | undefined) => {
    const previous = text.observable.get();
    const next = typeof value === "string" ? value : "";
    if (next === previous) {
      return;
    }
    text.set(next);
    edits.emit({
      origin: "REMOTE",
      splices: splicesBetween(previous, next, splices),
    });
  };

  const reset = () => {
    receive("", undefined);
  };

  return { handle, receive, reset };
};

/** The splices that turn `previous` into `next`: the native side's, unless they don't, then one that replaces it all. */
const splicesBetween = (
  previous: string,
  next: string,
  splices: Splice[] | undefined
): Splice[] => {
  if (splices !== undefined && applySplices(previous, splices) === next) {
    return splices;
  }
  return [{ index: 0, deleteCount: previous.length, text: next }];
};
