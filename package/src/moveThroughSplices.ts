import type { Splice } from "./Splice";

/**
 * Where a position in a text ends up after `splices`, so a cursor stays by the character it was by. Text inserted
 * right at the position goes after it, and a position inside deleted text moves to where the deletion was.
 */
export const moveThroughSplices = (
  position: number,
  splices: Splice[]
): number =>
  splices.reduce((moved, splice) => {
    if (moved <= splice.index) {
      return moved;
    }
    if (moved >= splice.index + splice.deleteCount) {
      return moved + splice.text.length - splice.deleteCount;
    }
    return splice.index;
  }, position);
