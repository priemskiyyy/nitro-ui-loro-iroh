import { moveThroughSplices } from "./moveThroughSplices";
import type { Splice } from "./Splice";

/**
 * `splice`, made to a text before `splices` were, made to the text after them instead: its ends move through them as a
 * cursor would, so what it inserts lands by the same characters, and it deletes what's left of what it deleted.
 */
export const placeThroughSplices = (
  splice: Splice,
  splices: Splice[]
): Splice => {
  const index = moveThroughSplices(splice.index, splices);
  const end = moveThroughSplices(splice.index + splice.deleteCount, splices);
  return { index, deleteCount: end - index, text: splice.text };
};
