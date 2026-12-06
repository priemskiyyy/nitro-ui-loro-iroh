import type { Splice } from "./Splice";

/** `text` with `splices` applied in order. JavaScript strings count UTF-16 code units, as splices do. */
export const applySplices = (text: string, splices: Splice[]) =>
  splices.reduce(
    (edited, splice) =>
      edited.slice(0, splice.index) +
      splice.text +
      edited.slice(splice.index + splice.deleteCount),
    text
  );
